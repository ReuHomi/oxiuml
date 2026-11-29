use super::{Cursor, ResizeDirection, Scene};
use crate::{
    Element, ElementKey, ElementKind,
    geom::{Point, Rect, RelPoint, Screen, View},
};

/// Exact selectable portion of the top hit element.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HitPart {
    /// Ordinary element body or a sequence message line.
    Body,
    /// An element's resize band.
    Resize(ResizeDirection),
    /// The whole-relation drag box.
    RelationCenter,
    /// A point on a manually editable relation.
    RelationPoint(usize),
    /// A segment identified by its starting point index.
    RelationSegment(usize),
}

impl HitPart {
    pub(super) fn cursor(self) -> Cursor {
        match self {
            Self::Body | Self::RelationPoint(_) => Cursor::Hand,
            Self::Resize(direction) => Cursor::Resize(direction),
            Self::RelationCenter => Cursor::Move,
            Self::RelationSegment(_) => Cursor::Cross,
        }
    }
}

/// Frontmost selectable geometry at a pointer position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit<'a> {
    /// Element under the pointer.
    pub element: &'a Element,
    /// Which part received the hit.
    pub part: HitPart,
}

/// Hit-test by layer, then selected relation, then smallest bounds. Later
/// insertion wins exact ties. Relation bounds alone never receive a hit.
#[must_use]
pub fn hit_test<'a>(scene: &Scene<'a>, view: &View, pos: Point<Screen>) -> Option<Hit<'a>> {
    let area = |e: &Element| i64::from(e.bounds.size.width) * i64::from(e.bounds.size.height);
    let picked = scene
        .elements
        .iter()
        .filter_map(|element| {
            Some(Hit {
                element,
                part: hit(element, *view, pos)?,
            })
        })
        .max_by_key(|hit| (hit.element.panel.layer, -area(hit.element)))?;
    if picked.element.kind == ElementKind::Relation
        && let [key] = scene.selection.keys.as_slice()
        && let Some(element) = scene.get(key)
        && element.kind == ElementKind::Relation
        && element.panel.layer == picked.element.panel.layer
        && let Some(part) = hit(element, *view, pos)
    {
        return Some(Hit { element, part });
    }
    Some(picked)
}

fn hit(element: &Element, view: View, pos: Point<Screen>) -> Option<HitPart> {
    use ResizeDirection::{E, N, Ne, Nw, S, Se, Sw, W};
    let rect = screen_bounds(element, view);
    let offset = pos - rect.origin;
    if element.kind == ElementKind::Relation {
        let z = f64::from(view.grid.zoom_factor());
        let p = RelPoint::new(
            (f64::from(offset.x) / z).trunc(),
            (f64::from(offset.y) / z).trunc(),
        );
        return relation_hit(element, p);
    }
    if !(offset.x >= 0.0
        && offset.x < rect.size.width
        && offset.y >= 0.0
        && offset.y < rect.size.height)
    {
        return None;
    }
    // Only such an element style can suppress the ordinary resize bands.
    if element.panel.resize != crate::panel::ResizeMode::Manual {
        return Some(HitPart::Body);
    }
    let edge = |value, extent| {
        if value <= 5.0 {
            -1
        } else {
            i32::from(value >= extent - 5.0)
        }
    };
    let direction = match (
        edge(offset.x, rect.size.width),
        edge(offset.y, rect.size.height),
    ) {
        (-1, -1) => Nw,
        (0, -1) => N,
        (1, -1) => Ne,
        (1, 0) => E,
        (1, 1) => Se,
        (0, 1) => S,
        (-1, 1) => Sw,
        (-1, 0) => W,
        _ => return Some(HitPart::Body),
    };
    Some(HitPart::Resize(direction))
}

pub(super) fn screen_bounds(element: &Element, view: View) -> Rect<Screen> {
    let origin = view.to_screen(element.bounds.origin);
    let extent = view.to_screen(Point::new(
        element.bounds.size.width,
        element.bounds.size.height,
    )) - view.origin;
    Rect::new(origin.x, origin.y, extent.x, extent.y)
}

fn relation_hit(element: &Element, p: RelPoint) -> Option<HitPart> {
    let editable = !matches!(element.key, ElementKey::Message(_));
    let inside = |at: RelPoint, radius: f64| {
        let x = (at.x - radius).trunc();
        let y = (at.y - radius).trunc();
        p.x >= x && p.x < x + radius * 2.0 && p.y >= y && p.y < y + radius * 2.0
    };
    if center(&element.points).is_some_and(|at| inside(at, 6.0)) {
        Some(HitPart::RelationCenter)
    } else if let Some(index) = element.points.iter().position(|&at| inside(at, 10.0)) {
        Some(if editable {
            HitPart::RelationPoint(index)
        } else {
            HitPart::Body
        })
    } else {
        element
            .points
            .windows(2)
            .position(|segment| distance(segment[0], segment[1], p) < 5.0)
            .map(|index| {
                if editable {
                    HitPart::RelationSegment(index)
                } else {
                    HitPart::Body
                }
            })
    }
}

pub(crate) fn center(points: &[RelPoint]) -> Option<RelPoint> {
    let first = *points.first()?;
    let lengths = || points.windows(2).map(|pair| length(pair[0], pair[1]));
    let mut remaining = lengths().sum::<f64>() / 2.0;
    if remaining == 0.0 {
        return Some(first);
    }
    for (pair, span) in points.windows(2).zip(lengths()) {
        if remaining < span {
            let ratio = remaining / span;
            return Some(RelPoint::new(
                pair[0].x + (pair[1].x - pair[0].x) * ratio,
                pair[0].y + (pair[1].y - pair[0].y) * ratio,
            ));
        }
        remaining -= span;
    }
    points.last().copied()
}

pub(crate) fn length(a: RelPoint, b: RelPoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub(crate) fn distance(start: RelPoint, end: RelPoint, point: RelPoint) -> f64 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let norm = dx * dx + dy * dy;
    if norm == 0.0 {
        return length(start, point);
    }
    let u = (((point.x - start.x) * dx + (point.y - start.y) * dy) / norm).clamp(0.0, 1.0);
    length(RelPoint::new(start.x + u * dx, start.y + u * dy), point)
}

pub(super) fn straightened(points: &[RelPoint]) -> Vec<usize> {
    let mut removed = Vec::new();
    let mut left = 0;
    for (i, window) in points.windows(3).enumerate() {
        // A removed point does not become the new left neighbor.
        if distance(points[left], window[2], window[1]) < 5.0 {
            removed.push(i + 1 - removed.len());
        } else {
            left = i + 1;
        }
    }
    removed
}
