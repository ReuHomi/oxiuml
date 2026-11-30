use oxiuml_syntax::{NodeName, Placement};

use crate::{
    Element, ElementKey, ElementKind, Layout, StatementId,
    geom::{Rect, Size},
    measure::{FontSpec, TextMeasure},
    panel::{Color, Line, Panel},
};

use super::super::common::{capped, ceil, count, element};
use super::{Boxes, text::sequence_panel};

const SIDE_MARGIN: i32 = 30;
pub(super) const WHITE: Color = Color::Rgb {
    r: 255,
    g: 255,
    b: 255,
};

pub(super) struct Note<'a> {
    pub(super) placement: Placement,
    pub(super) participants: &'a [NodeName],
    pub(super) width: i32,
    pub(super) height: i32,
    lines: Vec<Line>,
}

fn note_lines(text: &str) -> Vec<&str> {
    let mut remaining = text;
    let mut pieces = Vec::new();
    loop {
        let found = remaining
            .match_indices(['<', '\n'])
            .find_map(|(i, marker)| {
                if marker == "\n" {
                    return Some((
                        if remaining[..i].ends_with('\r') {
                            i - 1
                        } else {
                            i
                        },
                        i + 1,
                    ));
                }
                ["<br>", "<br/>", "<br />"].into_iter().find_map(|br| {
                    let end = i + br.len();
                    remaining
                        .get(i..end)
                        .filter(|s| s.eq_ignore_ascii_case(br))
                        .map(|_| (i, end))
                })
            });
        let Some((start, end)) = found else {
            pieces.push(remaining);
            break;
        };
        pieces.push(&remaining[..start]);
        remaining = &remaining[end..];
    }
    pieces
}

impl<'a> Note<'a> {
    pub(super) fn measure(
        id: StatementId,
        placement: Placement,
        participants: &'a [NodeName],
        label: &str,
        measure: &impl TextMeasure,
        output: &mut Layout,
    ) -> Self {
        let font = FontSpec::default();
        let lines = note_lines(label);
        let max = lines
            .iter()
            .map(|line| measure.layout_advance(line, font))
            .fold(0.0, f64::max);
        let width = ceil(max + 30.0, 10).max(80);
        let height = ceil(
            count(lines.len()) * measure.layout_line_height(font) + 20.0,
            10,
        )
        .max(40);
        let Size { width, height } =
            capped(Size::new(width, height), &ElementKey::Note(id), output);
        Self {
            placement,
            participants,
            width,
            height,
            lines: lines.into_iter().map(Line::plain).collect(),
        }
    }

    pub(super) fn draw(self, id: StatementId, top: i32, bodies: &Boxes<'_>) -> Option<Element> {
        let mut centers = self.participants.iter().map(|p| {
            bodies
                .get(p)
                .map(|r| r.origin.x.saturating_add(r.size.width / 2))
        });
        let center = centers.next()??;
        let (x, width) = match self.placement {
            Placement::LeftOf => (
                center
                    .saturating_sub(SIDE_MARGIN)
                    .saturating_sub(self.width),
                self.width,
            ),
            Placement::RightOf => (center.saturating_add(SIDE_MARGIN), self.width),
            Placement::Over if self.participants.len() == 1 => {
                let w = ceil(f64::from(self.width), 20);
                (center.saturating_sub(w / 2), w)
            }
            Placement::Over => {
                let (mut left, mut right) = (center, center);
                for other in centers {
                    let other = other?;
                    left = left.min(other);
                    right = right.max(other);
                }
                let span = right.saturating_sub(left).saturating_add(2 * SIDE_MARGIN);
                let w = span.max(self.width);
                (
                    left.saturating_sub(SIDE_MARGIN)
                        .saturating_sub((w - span) / 20 * 10),
                    w,
                )
            }
        };
        let kind = ElementKind::Note;
        let panel = Panel {
            lines: self.lines,
            bg: Some(WHITE),
            layer: 1,
            ..sequence_panel(kind)
        };
        Some(element(
            ElementKey::Note(id),
            kind,
            Rect::new(x, top, width, self.height),
            panel,
        ))
    }
}
