//! The document-space normalization pass from `UMLet`'s relation point handler.

use crate::{
    Element,
    geom::{Doc, Rect, RelPoint, checked_doc_integer},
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
    if let Some((bounds, points)) = normalized_geometry(element, metrics) {
        element.bounds = bounds;
        element.points = points;
    }
}

pub(crate) fn can_normalize(element: &Element, metrics: &LabelMetrics) -> bool {
    normalized_geometry(element, metrics).is_some()
}

fn normalized_geometry(
    element: &Element,
    metrics: &LabelMetrics,
) -> Option<(Rect<Doc>, Vec<RelPoint>)> {
    let nonnegative = 0.0..=f64::from(i32::MAX);
    if !nonnegative.contains(&metrics.height)
        || !metrics
            .middle
            .iter()
            .chain(&metrics.start)
            .chain(&metrics.end)
            .all(|width| nonnegative.contains(width))
        || !element.points.iter().all(|p| {
            checked_doc_integer(p.x + f64::from(element.bounds.origin.x)).is_some()
                && checked_doc_integer(p.y + f64::from(element.bounds.origin.y)).is_some()
        })
    {
        return None;
    }
    let mut points = element.points.clone();
    let union = point_union(&points)?;
    let mut bounds = rebase(element.bounds, &mut points, union)?;
    if let Some(text) = text_union(&points, metrics)
        && let Some(union) = point_union(&points)
    {
        bounds = rebase(bounds, &mut points, merge(union, text))?;
    }
    Some((bounds, points))
}

#[derive(Clone, Copy)]
struct WideRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn point_union(points: &[RelPoint]) -> Option<WideRect> {
    points
        .iter()
        .map(|p| rectangle(p.x - 10.0, p.y - 10.0, 20.0, 20.0))
        .reduce(merge)
}

fn rebase(bounds: Rect<Doc>, points: &mut [RelPoint], union: WideRect) -> Option<Rect<Doc>> {
    let dx = grid_floor(union.x);
    let dy = grid_floor(union.y);
    let x = f64::from(bounds.origin.x) + dx;
    let y = f64::from(bounds.origin.y) + dy;
    let width = grid_ceil(union.width) + 10.0;
    let height = grid_ceil(union.height) + 10.0;
    checked_doc_integer(x + width)?;
    checked_doc_integer(y + height)?;
    let bounds = Rect::new(
        checked_doc_integer(x)?,
        checked_doc_integer(y)?,
        checked_doc_integer(width)?,
        checked_doc_integer(height)?,
    );
    for point in points {
        point.x -= dx;
        point.y -= dy;
    }
    Some(bounds)
}

fn merge(a: WideRect, b: WideRect) -> WideRect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    WideRect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

fn rectangle(x: f64, y: f64, w: f64, h: f64) -> WideRect {
    // Java Math.round, keeping intermediate geometry wide.
    let round = |value: f64| (value + 0.5).floor();
    WideRect {
        x: round(x),
        y: round(y),
        width: round(w),
        height: round(h),
    }
}

fn grid_floor(value: f64) -> f64 {
    (value / 10.0).floor() * 10.0
}

fn grid_ceil(value: f64) -> f64 {
    (value / 10.0).ceil() * 10.0
}

fn aligned(r: WideRect) -> WideRect {
    let (x, y) = (grid_floor(r.x), grid_floor(r.y));
    WideRect {
        x,
        y,
        width: grid_ceil(r.x + r.width) - x,
        height: grid_ceil(r.y + r.height) - y,
    }
}

fn text_union(points: &[RelPoint], labels: &LabelMetrics) -> Option<WideRect> {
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

fn end_text(at: RelPoint, inner: RelPoint, labels: &[f64], t: f64) -> Option<WideRect> {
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
