use std::collections::BTreeMap;

use oxiuml_sync::{Directives, Target};
use oxiuml_syntax::{NodeName, Placement, SequenceDiagram, Statement};

use crate::{
    ElementKey, Layout, StatementId,
    geom::{Doc, Point, Rect, Size},
    measure::{FontSpec, TextMeasure},
    panel::Panel,
};

use super::super::{
    LayoutWarning,
    common::{capped, ceil, count, font, narrow, style, text_width},
};
use super::{
    Boxes,
    notes::Note,
    text::{header_width, participant_panel},
};

pub(super) const ORIGIN: i32 = 20;
const INSERT_GAP: i64 = 40;

type HeaderData<'a> = (Boxes<'a>, Vec<Panel>, Vec<Option<Note<'a>>>);

pub(super) fn headers<'a>(
    model: &'a SequenceDiagram,
    directives: &Directives,
    previous: Option<&Layout>,
    measure: &impl TextMeasure,
    output: &mut Layout,
) -> HeaderData<'a> {
    let indices: BTreeMap<_, _> = model
        .participants
        .iter()
        .enumerate()
        .map(|(i, p)| (&p.name, i))
        .collect();
    let mut panels = Vec::new();
    let mut widths = Vec::new();
    let mut height = 0;
    let mut fixed = Vec::new();
    for p in &model.participants {
        let name = &p.name;
        let key = ElementKey::Participant(name.clone());
        let target = Target::Participant(name.clone());
        let mut panel = participant_panel(p);
        panel.font_size = font(directives, &target);
        let font = FontSpec {
            size: panel.font_size.unwrap_or_default(),
            ..FontSpec::default()
        };
        style(&mut panel, directives, &target);
        let mut w = ceil(header_width(&panel, font, measure) + 20.0, 20).max(80);
        let mut h = ceil(
            count(panel.lines.len()) * measure.layout_line_height(font) + 10.0,
            10,
        )
        .max(30);
        if let Some(manual) = directives.size.get(name) {
            w = w.max(ceil(f64::from(manual.width), 20));
            h = h.max(ceil(f64::from(manual.height), 10));
        }
        let size = capped(Size::new(w, h), &key, output);
        widths.push(size.width);
        height = height.max(size.height);
        panels.push(panel);
        fixed.push(directives.layout.get(name).map(|&p| {
            previous
                .and_then(|old| {
                    (old.fixed.get(name) == Some(&p))
                        .then(|| old.get(&key))
                        .flatten()
                })
                .map_or_else(|| Point::from(p), |e| e.bounds.origin)
        }));
    }
    let notes: Vec<_> = model
        .statements
        .iter()
        .enumerate()
        .map(|(i, statement)| {
            if let Statement::Note {
                placement,
                participants,
                text,
                ..
            } = statement
                && !participants.is_empty()
                && participants.iter().all(|p| indices.contains_key(p))
            {
                Some(Note::measure(
                    StatementId(i),
                    *placement,
                    participants,
                    text,
                    measure,
                    output,
                ))
            } else {
                None
            }
        })
        .collect();
    let spacing = spacing(model, &indices, &widths, &notes, &fixed, measure, output);
    let origins = position(&widths, fixed, spacing);
    let boxes = model
        .participants
        .iter()
        .zip(origins)
        .zip(widths)
        .map(|((p, origin), w)| {
            (
                &p.name,
                Rect {
                    origin,
                    size: Size::new(w, height),
                },
            )
        })
        .collect();
    (boxes, panels, notes)
}

fn spacing(
    model: &SequenceDiagram,
    indices: &BTreeMap<&NodeName, usize>,
    widths: &[i32],
    notes: &[Option<Note<'_>>],
    fixed: &[Option<Point<Doc>>],
    measure: &impl TextMeasure,
    output: &mut Layout,
) -> (i32, Vec<i32>) {
    let mut gaps: Vec<_> = widths
        .windows(2)
        .map(|w| (i32::midpoint(w[0], w[1]) + 20).max(160))
        .collect();
    let mut first = ORIGIN + widths.first().copied().unwrap_or(0) / 2;
    for (i, statement) in model.statements.iter().enumerate() {
        let reserve = if let Some(note) = &notes[i] {
            let k = indices[&note.participants[0]];
            match note.placement {
                Placement::LeftOf if k == 0 => {
                    first = first.max(note.width + 50);
                    None
                }
                Placement::LeftOf => Some((k - 1, k, note.width + 60, true)),
                Placement::RightOf if k < gaps.len() => Some((k, k + 1, note.width + 60, true)),
                Placement::RightOf | Placement::Over => None,
            }
        } else if let Statement::Message {
            from,
            to: Some(to),
            text,
            ..
        } = statement
        {
            indices.get(from).zip(indices.get(to)).and_then(|(&a, &b)| {
                let w = text_width(text, measure);
                if a == b {
                    (a < gaps.len()).then_some((a, a + 1, ceil(w + 60.0, 10), true))
                } else {
                    Some((a.min(b), a.max(b), ceil(w + 40.0, 10), false))
                }
            })
        } else {
            None
        };
        if let Some((lo, hi, required, directional)) = reserve {
            let current = gaps[lo..hi].iter().copied().fold(0i32, i32::saturating_add);
            if required > current {
                gaps[hi - 1] = gaps[hi - 1].saturating_add(required - current);
            }
            if let (Some(left), Some(right)) = (fixed[lo], fixed[hi]) {
                let dx = i64::from(right.x) + i64::from(widths[hi] / 2)
                    - i64::from(left.x)
                    - i64::from(widths[lo] / 2);
                if (if directional { dx } else { dx.abs() }) < i64::from(required) {
                    output
                        .warnings
                        .push(LayoutWarning::InsufficientFixedGap(StatementId(i)));
                }
            }
        }
    }
    (first, gaps)
}

fn position(
    widths: &[i32],
    mut placed: Vec<Option<Point<Doc>>>,
    (first, gaps): (i32, Vec<i32>),
) -> Vec<Point<Doc>> {
    let clear = placed.iter().any(Option::is_some);
    let mut last_center = 0i64;
    let mut output = Vec::new();
    for (i, &w) in widths.iter().enumerate() {
        let half = i64::from(w / 2);
        let point = if let Some(p) = placed[i] {
            p
        } else {
            let center = if i == 0 {
                i64::from(first)
            } else {
                last_center + i64::from(gaps[i - 1])
            };
            let mut x = center - half;
            if clear {
                for _ in 0..=placed.len() {
                    let moved = placed
                        .iter()
                        .zip(widths)
                        .filter_map(|(p, &old_width)| {
                            let left = i64::from(p.as_ref()?.x);
                            let after = left + i64::from(old_width) + INSERT_GAP;
                            (x < after && left < x + i64::from(w) + INSERT_GAP).then_some(after)
                        })
                        .max();
                    if let Some(moved) = moved {
                        x = moved;
                    } else {
                        break;
                    }
                }
            }
            let p = Point::new(narrow(x), ORIGIN);
            placed[i] = Some(p);
            p
        };
        output.push(point);
        last_center = i64::from(point.x) + half;
    }
    output
}
