use std::collections::BTreeMap;

use oxiuml_syntax::{Block, NodeName, Statement};

use crate::{
    Element, ElementKey, ElementKind, Layout, StatementId,
    geom::{Doc, Rect, RelPoint},
    measure::TextMeasure,
    panel::{Line, LineStyle, Panel},
};

use super::super::{
    SkipReason, Skipped,
    common::{bottom, ceil, element, relation, right, text_width},
};
use super::{
    Boxes,
    notes::{Note, WHITE},
    place::ORIGIN,
    text::{block_label, block_name, group, lines, message_panel, sequence_panel},
};

const BODY: i32 = 20;
const ROW: i32 = 40;
const HALF: i32 = 20;
const SHORT: i32 = 10;

#[derive(Clone, Copy)]
struct Activation<'a> {
    id: StatementId,
    bounds: Rect<Doc>,
    who: &'a NodeName,
}
struct Divider {
    id: StatementId,
    y: i32,
    label: String,
}
struct Frame {
    id: StatementId,
    top: i32,
    name: &'static str,
    label: String,
    dividers: Vec<Divider>,
    extent: Option<(i32, i32)>,
}

impl Frame {
    fn include(&mut self, r: Rect<Doc>) {
        let (left, right) = (r.origin.x, right(r));
        self.extent = Some(
            self.extent
                .map_or((left, right), |(l, r)| (l.min(left), r.max(right))),
        );
    }
}

struct Drawing<'a, 'h> {
    headers: &'h Boxes<'a>,
    bodies: Boxes<'a>,
    elements: Vec<Option<Element>>,
    active: BTreeMap<&'a NodeName, Vec<Activation<'a>>>,
    blocks: Vec<Frame>,
    y: i32,
    last_message_y: Option<i32>,
    activation_bottom: Option<i32>,
}

pub(super) fn draw<'a>(
    statements: &'a [Statement],
    notes: Vec<Option<Note<'a>>>,
    headers: &Boxes<'a>,
    measure: &impl TextMeasure,
    output: &mut Layout,
) -> (Boxes<'a>, Vec<Option<Element>>) {
    let y = headers
        .values()
        .copied()
        .map(bottom)
        .max()
        .unwrap_or(0)
        .saturating_add(HALF);
    let bodies = headers
        .iter()
        .map(|(&name, &r)| {
            (
                name,
                Rect::new(
                    r.origin.x.saturating_add((r.size.width - BODY) / 2),
                    bottom(r),
                    BODY,
                    0,
                ),
            )
        })
        .collect();
    let mut d = Drawing {
        headers,
        bodies,
        elements: vec![None; statements.len()],
        active: BTreeMap::new(),
        blocks: Vec::new(),
        y,
        last_message_y: None,
        activation_bottom: None,
    };
    for (i, (s, note)) in statements.iter().zip(notes).enumerate() {
        let id = StatementId(i);
        if let Err(reason) = d.statement(id, s, note, measure) {
            output.skipped.push(Skipped::Statement {
                id,
                span: s.span(),
                reason,
            });
        }
    }
    while let Some(block) = d.blocks.pop() {
        d.finish_block(block, d.y.saturating_add(SHORT), measure);
    }
    for activation in std::mem::take(&mut d.active).into_values().flatten() {
        d.finish_activation(activation, d.y);
    }
    let end = d.y.saturating_add(HALF).max(
        d.activation_bottom
            .map_or(i32::MIN, |b| b.saturating_add(SHORT)),
    );
    for body in d.bodies.values_mut() {
        body.size.height = end.saturating_sub(body.origin.y);
    }
    (d.bodies, d.elements)
}

impl<'a> Drawing<'a, '_> {
    fn include(&mut self, r: Rect<Doc>) {
        if let Some(frame) = self.blocks.last_mut() {
            frame.include(r);
        }
    }

    fn include_header(&mut self, name: &NodeName) {
        if let Some(&r) = self.headers.get(name) {
            self.include(r);
        }
    }

    #[allow(clippy::too_many_lines)] // Keep the complete statement dispatch in one match.
    fn statement(
        &mut self,
        id: StatementId,
        s: &'a Statement,
        note: Option<Note<'a>>,
        measure: &impl TextMeasure,
    ) -> Result<(), SkipReason> {
        let near = self.y.saturating_add(SHORT);
        match s {
            Statement::Message {
                from,
                to,
                line_type,
                text,
                ..
            } => {
                let to = to.as_ref().ok_or(SkipReason::MissingDestination)?;
                let (&a, &b) = self
                    .bodies
                    .get(from)
                    .zip(self.bodies.get(to))
                    .ok_or(SkipReason::UnknownParticipant)?;
                let y = self.y.saturating_add(HALF);
                self.last_message_y = Some(y);
                let spec = message(id, a, b, from == to, y, message_panel(*line_type, text));
                self.include_header(from);
                self.include_header(to);
                self.include(spec.bounds);
                self.elements[id.0] = Some(spec);
                self.y = self.y.saturating_add(ROW);
            }
            Statement::Activate { participant, .. } => {
                let body = self
                    .bodies
                    .get(participant)
                    .ok_or(SkipReason::UnknownParticipant)?;
                let stack = self.active.entry(participant).or_default();
                let depth = i32::try_from(stack.len()).unwrap_or(i32::MAX);
                let bounds = Rect::new(
                    body.origin.x.saturating_add(depth.saturating_mul(SHORT)),
                    self.last_message_y.unwrap_or(near),
                    BODY,
                    0,
                );
                stack.push(Activation {
                    id,
                    bounds,
                    who: participant,
                });
                self.include_header(participant);
                self.include(bounds);
            }
            Statement::Deactivate { participant, .. } => {
                self.include_header(participant);
                let a = self
                    .active
                    .get_mut(participant)
                    .and_then(Vec::pop)
                    .ok_or(SkipReason::UnmatchedStatement)?;
                let end = self.last_message_y.unwrap_or(a.bounds.origin.y);
                self.finish_activation(a, end);
            }
            Statement::BlockStart { block, text, .. } => {
                if *block == Block::Rect {
                    return Err(SkipReason::UnsupportedBlock);
                }
                let name = block_name(*block);
                self.blocks.push(Frame {
                    id,
                    top: near,
                    name,
                    label: block_label(name, text),
                    dividers: Vec::new(),
                    extent: None,
                });
                self.y = self.y.saturating_add(ROW);
            }
            Statement::BlockDivider { block, text, .. } => {
                self.check_block(*block)?;
                if let Some(frame) = self.blocks.last_mut() {
                    frame.dividers.push(Divider {
                        id,
                        y: near,
                        label: block_label("", text),
                    });
                }
                self.y = self.y.saturating_add(ROW);
            }
            Statement::BlockEnd { block, .. } => {
                self.check_block(*block)?;
                if let Some(frame) = self.blocks.pop() {
                    self.finish_block(frame, near, measure);
                }
                self.y = self.y.saturating_add(HALF);
            }
            Statement::Note { participants, .. } => {
                let note = note.ok_or(SkipReason::UnknownParticipant)?;
                let height = note.height;
                let spec = note
                    .draw(id, near, &self.bodies)
                    .ok_or(SkipReason::UnknownParticipant)?;
                for name in participants {
                    self.include_header(name);
                }
                self.include(spec.bounds);
                self.elements[id.0] = Some(spec);
                self.y = self.y.saturating_add(height).saturating_add(HALF);
            }
        }
        Ok(())
    }

    fn check_block(&self, block: Block) -> Result<(), SkipReason> {
        if block == Block::Rect {
            Err(SkipReason::UnsupportedBlock)
        } else if self
            .blocks
            .last()
            .is_some_and(|f| f.name == block_name(block))
        {
            Ok(())
        } else {
            Err(SkipReason::UnmatchedStatement)
        }
    }

    fn finish_activation(&mut self, a: Activation<'_>, end: i32) {
        let mut bounds = a.bounds;
        bounds.size.height = HALF.max(end.saturating_sub(bounds.origin.y));
        self.activation_bottom = Some(
            self.activation_bottom
                .map_or(bottom(bounds), |old| old.max(bottom(bounds))),
        );
        let kind = ElementKind::Generic;
        let panel = Panel {
            bg: Some(WHITE),
            layer: 1,
            group: group(a.who),
            ..sequence_panel(kind)
        };
        self.elements[a.id.0] = Some(element(ElementKey::Activation(a.id), kind, bounds, panel));
    }

    fn finish_block(&mut self, mut block: Frame, end: i32, measure: &impl TextMeasure) {
        if block.extent.is_none() {
            for &r in self.headers.values() {
                block.include(r);
            }
        }
        let (left, right) = block.extent.unwrap_or((ORIGIN, ORIGIN));
        let w = right
            .saturating_sub(left)
            .saturating_add(20)
            .max(ceil(text_width(&block.label, measure) + 40.0, 10));
        let bounds = Rect::new(
            left.saturating_sub(10),
            block.top,
            w,
            end.saturating_sub(block.top),
        );
        let kind = ElementKind::Frame;
        let panel = Panel {
            lines: lines(&block.label).map(Line::plain).collect(),
            layer: -1,
            ..sequence_panel(kind)
        };
        self.elements[block.id.0] = Some(element(ElementKey::Frame(block.id), kind, bounds, panel));
        self.include(bounds);
        for divider in block.dividers {
            let bounds = Rect::new(
                bounds.origin.x.saturating_sub(10),
                divider.y.saturating_sub(20),
                w.saturating_add(20),
                30,
            );
            let mut panel = sequence_panel(ElementKind::Relation);
            panel.line = LineStyle::Dashed;
            if !divider.label.is_empty() {
                panel.lines.extend(lines(&divider.label).map(Line::plain));
            }
            self.elements[divider.id.0] = Some(relation(
                ElementKey::Divider(divider.id),
                bounds,
                panel,
                [
                    RelPoint::new(10.0, 20.0),
                    RelPoint::new(f64::from(w) + 10.0, 20.0),
                ],
            ));
        }
    }
}

fn message(
    id: StatementId,
    from: Rect<Doc>,
    to: Rect<Doc>,
    self_loop: bool,
    y: i32,
    panel: Panel,
) -> Element {
    let key = ElementKey::Message(id);
    let top = y.saturating_sub(20);
    if self_loop {
        let x = right(from).saturating_sub(10);
        return relation(
            key,
            Rect::new(x, top, 60, 50),
            panel,
            [
                RelPoint::new(10.0, 20.0),
                RelPoint::new(50.0, 20.0),
                RelPoint::new(50.0, 40.0),
                RelPoint::new(10.0, 40.0),
            ],
        );
    }
    let (sx, ex) = if from.origin.x <= to.origin.x {
        (right(from), to.origin.x)
    } else {
        (from.origin.x, right(to))
    };
    let x = sx.min(ex).saturating_sub(10);
    let w = sx.max(ex).saturating_sub(sx.min(ex)).saturating_add(20);
    relation(
        key,
        Rect::new(x, top, w, 30),
        panel,
        [
            RelPoint::new(f64::from(sx) - f64::from(x), 20.0),
            RelPoint::new(f64::from(ex) - f64::from(x), 20.0),
        ],
    )
}
