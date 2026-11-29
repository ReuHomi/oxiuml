//! The document-space normalization pass from `UMLet`'s relation point handler.

use crate::{
    Element,
    geom::{Doc, Grid, Point, Rect, RelPoint, Vector},
    interact::hit::{center, distance, length},
    measure::{FontSpec, TextMeasure},
    panel::{Line, Panel},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LabelMetrics {
    height: f64,
    middle: Vec<f64>,
    start: Vec<f64>,
    end: Vec<f64>,
}

impl LabelMetrics {
    pub(crate) fn measure(panel: &Panel, measure: &impl TextMeasure) -> Self {
        let font = FontSpec {
            size: panel.font_size.unwrap_or_default(),
            ..FontSpec::default()
        };
        let end = |text: Option<&str>| {
            text.filter(|s| !s.is_empty())
                .into_iter()
                .flat_map(str::lines)
                .map(|line| measure.visible_advance(line, font))
                .collect()
        };
        Self {
            height: measure.render_ink_height(font),
            middle: panel
                .lines
                .iter()
                .filter_map(|line| match line {
                    Line::Text { text, .. } => {
                        Some(measure.visible_advance(&label_arrows(text), font))
                    }
                    Line::Separator(_) => None,
                })
                .collect(),
            start: end(panel.m1.as_deref()),
            end: end(panel.m2.as_deref()),
        }
    }
}

fn label_arrows(text: &str) -> String {
    let mut text = text
        .strip_prefix("< ")
        .map_or_else(|| text.to_owned(), |s| format!("◄ {s}"));
    for (suffix, arrow) in [(" >", " ►"), (" ^", " ▲"), (" v", " ▼")] {
        if let Some(prefix) = text.strip_suffix(suffix) {
            text = format!("{prefix}{arrow}");
            break;
        }
    }
    text
}

pub(crate) fn normalize(element: &mut Element, metrics: &LabelMetrics) {
    let Some(points) = point_union(&element.points) else {
        return;
    };
    rebase(element, points);
    if let Some(text) = text_union(&element.points, metrics)
        && let Some(points) = point_union(&element.points)
    {
        rebase(element, merge(points, text));
    }
}

fn point_union(points: &[RelPoint]) -> Option<Rect<Doc>> {
    points
        .iter()
        .map(|p| rectangle(p.x - 10.0, p.y - 10.0, 20.0, 20.0))
        .reduce(merge)
}

fn rebase(element: &mut Element, union: Rect<Doc>) {
    let grid = Grid::DOCUMENT;
    let dx = grid.floor(union.origin.x);
    let dy = grid.floor(union.origin.y);
    let origin = element.bounds.origin + Vector::new(dx, dy);
    element.bounds = Rect::new(
        origin.x,
        origin.y,
        grid.ceil(union.size.width).saturating_add(10),
        grid.ceil(union.size.height).saturating_add(10),
    );
    for point in &mut element.points {
        point.x -= f64::from(dx);
        point.y -= f64::from(dy);
    }
}

fn merge(a: Rect<Doc>, b: Rect<Doc>) -> Rect<Doc> {
    let x = a.origin.x.min(b.origin.x);
    let y = a.origin.y.min(b.origin.y);
    let right = end(a).x.max(end(b).x);
    let bottom = end(a).y.max(end(b).y);
    Rect::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
}

fn end(r: Rect<Doc>) -> Point<Doc> {
    r.origin + Vector::new(r.size.width, r.size.height)
}

#[allow(clippy::cast_possible_truncation)] // Java Math.round, but saturate past the model limits.
fn rectangle(x: f64, y: f64, w: f64, h: f64) -> Rect<Doc> {
    let round = |value: f64| (value + 0.5).floor() as i32;
    Rect::new(round(x), round(y), round(w), round(h))
}

fn aligned(r: Rect<Doc>) -> Rect<Doc> {
    let grid = Grid::DOCUMENT;
    let (x, y) = (grid.floor(r.origin.x), grid.floor(r.origin.y));
    let max = end(r);
    Rect::new(
        x,
        y,
        grid.ceil(max.x).saturating_sub(x),
        grid.ceil(max.y).saturating_sub(y),
    )
}

fn text_union(points: &[RelPoint], labels: &LabelMetrics) -> Option<Rect<Doc>> {
    let (Some(first), Some(last)) = (points.first_chunk::<2>(), points.last_chunk::<2>()) else {
        return None;
    };
    let t = labels.height;
    let line = t + 3.0;
    let at = center(points)?;
    let middle_dir = points.windows(2).find(|s| distance(s[0], s[1], at) < 5.0);
    let horizontal = middle_dir.is_none_or(|s| direction(s[0], s[1]).abs() == 1);
    let middle = labels
        .middle
        .iter()
        .scan(0.0, |i, &w| {
            let (x, baseline) = if horizontal {
                (at.x - w / 2.0, at.y + *i * line - 4.0)
            } else {
                (
                    at.x + 4.0,
                    at.y + *i * line - count(&labels.middle) * line / 2.0 + line,
                )
            };
            *i += 1.0;
            Some(rectangle(x, baseline - t, w, t))
        })
        .reduce(merge);
    [
        middle,
        end_text(first[0], first[1], &labels.start, t),
        end_text(last[1], last[0], &labels.end, t),
    ]
    .into_iter()
    .flatten()
    .map(aligned)
    .reduce(merge)
}

#[allow(clippy::cast_precision_loss)] // More than 2^53 labels cannot fit in memory.
fn count(widths: &[f64]) -> f64 {
    widths.len() as f64
}

// Direction towards the applicable endpoint: +1 right, -1 left, +2 down, -2 up.
fn direction(inner: RelPoint, end: RelPoint) -> i32 {
    let dx = end.x - inner.x;
    let dy = end.y - inner.y;
    let angle = dy.atan2(dx).to_degrees().rem_euclid(360.0);
    if !(45.0..=315.0).contains(&angle) {
        1
    } else if angle < 135.0 {
        2
    } else if angle < 225.0 {
        -1
    } else {
        -2
    }
}

fn end_text(at: RelPoint, inner: RelPoint, labels: &[f64], t: f64) -> Option<Rect<Doc>> {
    let span = length(at, inner);
    let q = if span == 0.0 {
        at
    } else {
        RelPoint::new(
            at.x + (inner.x - at.x) * 15.0 / span,
            at.y + (inner.y - at.y) * 15.0 / span,
        )
    };
    labels
        .iter()
        .scan(1.0, |i, &w| {
            let x = if direction(inner, at) == 1 {
                q.x - w - 5.0
            } else {
                q.x + 4.0
            };
            let baseline = if direction(inner, at) == 2 {
                q.y + (*i - count(labels)) * t - 1.0
            } else {
                q.y + *i * t + 1.0
            };
            *i += 1.0;
            Some(rectangle(x, baseline - t, w, t))
        })
        .reduce(merge)
}
