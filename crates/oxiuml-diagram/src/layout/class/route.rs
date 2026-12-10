use std::collections::BTreeMap;

use oxiuml_sync::{Anchor, Directives, Side, Target, relation_ids};
use oxiuml_syntax::{NodeName, Relation, RelationEnd};

use crate::{
    ElementKey, Layout, LayoutWarning, TextMeasure,
    geom::{Doc, Rect, RelPoint, checked_doc_integer},
    relation_bounds::{LabelMetrics, can_normalize},
};

use super::{
    super::{
        Skipped,
        common::{font, relation, style},
    },
    text::relation_panel,
};

pub(super) const LOLLIPOP_DISTANCE: i32 = 40;
pub(super) const LOLLIPOP_FIRST: i32 = 20;
pub(super) const LOLLIPOP_STEP: i32 = 30;

type RoutePoint = [f64; 2];

pub(super) fn lollipop_box(r: &Relation) -> Option<(&NodeName, &NodeName, bool)> {
    match (
        r.from_end == RelationEnd::Lollipop,
        r.to_end == RelationEnd::Lollipop,
    ) {
        (true, false) => Some((&r.to, &r.from, true)),
        (false, true) => Some((&r.from, &r.to, false)),
        _ => None,
    }
}

fn pair(r: &Relation) -> (&NodeName, &NodeName, bool) {
    let reversed = r
        .from
        .as_str()
        .encode_utf16()
        .cmp(r.to.as_str().encode_utf16())
        .is_gt();
    if reversed {
        (&r.to, &r.from, true)
    } else {
        (&r.from, &r.to, false)
    }
}

fn take_next<K: Ord>(seen: &mut BTreeMap<K, i32>, key: K) -> i32 {
    let k = seen.entry(key).or_default();
    let old = *k;
    *k = k.saturating_add(1);
    old
}

pub(in crate::layout) fn convert(
    relations: &[Relation],
    boxes: &BTreeMap<&NodeName, Rect<Doc>>,
    directives: &Directives,
    measure: &impl TextMeasure,
    result: &mut Layout,
) {
    let ids = relation_ids(relations);
    let mut totals = BTreeMap::new();
    for r in relations {
        if r.from != r.to
            && r.from_end != RelationEnd::Lollipop
            && r.to_end != RelationEnd::Lollipop
            && boxes.contains_key(&r.from)
            && boxes.contains_key(&r.to)
        {
            let (lo, hi, _) = pair(r);
            take_next(&mut totals, (lo, hi));
        }
    }
    let (mut seen, mut loops, mut circles) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for r in relations {
        let id = ids.get(&r.index);
        let points = if let Some((name, _, at_start)) = lollipop_box(r) {
            boxes
                .get(name)
                .map(|&rect| lollipop(rect, take_next(&mut circles, name), at_start))
        } else if r.from_end == RelationEnd::Lollipop {
            None
        } else if let (Some(&from), Some(&to)) = (boxes.get(&r.from), boxes.get(&r.to)) {
            let auto = if r.from == r.to {
                self_loop(from, take_next(&mut loops, &r.from))
            } else {
                let (lo, hi, reversed) = pair(r);
                let k = take_next(&mut seen, (lo, hi));
                straight(
                    from,
                    to,
                    k,
                    totals.get(&(lo, hi)).copied().unwrap_or(1),
                    reversed,
                )
            };
            Some(
                id.and_then(|id| directives.route.get(id))
                    .map_or(auto, |route| {
                        std::iter::once(anchor(from, route.from))
                            .chain(route.bends.iter().map(|p| [f64::from(p.x), f64::from(p.y)]))
                            .chain(std::iter::once(anchor(to, route.to)))
                            .collect()
                    }),
            )
        } else {
            None
        };
        let Some(points) = points else {
            result.skipped.push(Skipped::Relation {
                index: r.index,
                span: r.range,
            });
            continue;
        };
        let key = id
            .cloned()
            .map_or(ElementKey::UnpinnedRelation(r.index), ElementKey::Relation);
        let mut panel = relation_panel(r);
        if let Some(id) = id {
            let target = Target::Relation(id.clone());
            // Relation styles now have source directives; removed directives restore defaults.
            panel.font_size = font(directives, &target);
            style(&mut panel, directives, &target);
        }
        let drawable = geometry(&points).and_then(|(bounds, local)| {
            let labels = LabelMetrics::measure(&panel, measure);
            let element = relation(key.clone(), bounds, panel, local);
            can_normalize(&element, &labels).then_some((element, labels))
        });
        if let Some((element, labels)) = drawable {
            result.relation_labels.insert(key, labels);
            result.insert(element);
        } else {
            result.skipped.push(Skipped::Relation {
                index: r.index,
                span: r.range,
            });
            result.warnings.push(LayoutWarning::GeometryOutOfRange(key));
        }
    }
}

fn anchor(r: Rect<Doc>, anchor: Anchor) -> RoutePoint {
    let (left, top) = (f64::from(r.origin.x), f64::from(r.origin.y));
    let x = left + f64::from(anchor.offset.max(0).min(r.size.width));
    let y = top + f64::from(anchor.offset.max(0).min(r.size.height));
    match anchor.side {
        Side::Top => [x, top],
        Side::Bottom => [x, top + f64::from(r.size.height)],
        Side::Left => [left, y],
        Side::Right => [left + f64::from(r.size.width), y],
    }
}

fn center(r: Rect<Doc>) -> (f64, f64) {
    (
        f64::from(r.origin.x) + f64::from(r.size.width) / 2.0,
        f64::from(r.origin.y) + f64::from(r.size.height) / 2.0,
    )
}

fn half_extent(r: Rect<Doc>, nx: f64, ny: f64) -> f64 {
    nx.abs() * f64::from(r.size.width) / 2.0 + ny.abs() * f64::from(r.size.height) / 2.0
}

fn straight(a: Rect<Doc>, b: Rect<Doc>, k: i32, n: i32, reversed: bool) -> Vec<RoutePoint> {
    let (mut ax, mut ay) = center(a);
    let (mut bx, mut by) = center(b);
    let (mut dx, dy) = (bx - ax, by - ay);
    let len = dx.hypot(dy);
    let coincident = len == 0.0;
    let sign = if reversed { -1.0 } else { 1.0 };
    if coincident {
        dx = sign;
    }
    if n > 1 {
        let len = if coincident { 1.0 } else { len };
        let (nx, ny) = (-dy / len, dx / len);
        let limit = half_extent(a, nx, ny).min(half_extent(b, nx, ny)) - 2.0;
        let offset = ((f64::from(k) - f64::from(n - 1) / 2.0) * 20.0 * sign)
            .min(limit)
            .max(-limit);
        ax += nx * offset;
        ay += ny * offset;
        bx += nx * offset;
        by += ny * offset;
    }
    let (dx, dy) = if coincident {
        (dx, dy)
    } else {
        (bx - ax, by - ay)
    };
    vec![exit(a, ax, ay, dx, dy), exit(b, bx, by, -dx, -dy)]
}

fn exit(r: Rect<Doc>, x: f64, y: f64, dx: f64, dy: f64) -> RoutePoint {
    let t_x = if dx > 0.0 {
        (f64::from(r.origin.x) + f64::from(r.size.width) - x) / dx
    } else if dx < 0.0 {
        (f64::from(r.origin.x) - x) / dx
    } else {
        f64::INFINITY
    };
    let t_y = if dy > 0.0 {
        (f64::from(r.origin.y) + f64::from(r.size.height) - y) / dy
    } else if dy < 0.0 {
        (f64::from(r.origin.y) - y) / dy
    } else {
        f64::INFINITY
    };
    let t = t_x.min(t_y);
    let t = if t.is_infinite() { 0.0 } else { t };
    // Java Math.round uses ties toward positive infinity, even for negative coordinates.
    [(x + t * dx + 0.5).floor(), (y + t * dy + 0.5).floor()]
}

fn self_loop(r: Rect<Doc>, k: i32) -> Vec<RoutePoint> {
    let right = f64::from(r.origin.x) + f64::from(r.size.width);
    let top = f64::from(r.origin.y);
    let reach = f64::from(k) * 20.0 + 30.0;
    let (left, above, outside, below) = (right - 20.0, top - reach, right + reach, top + 20.0);
    vec![
        [left, top],
        [left, above],
        [outside, above],
        [outside, below],
        [right, below],
    ]
}

fn lollipop(r: Rect<Doc>, k: i32, at_start: bool) -> Vec<RoutePoint> {
    let x = f64::from(r.origin.x) + f64::from(r.size.width);
    let y =
        f64::from(r.origin.y) + f64::from(LOLLIPOP_FIRST) + f64::from(k) * f64::from(LOLLIPOP_STEP);
    let attached = [x, y];
    let free = [x + f64::from(LOLLIPOP_DISTANCE), y];
    if at_start {
        vec![free, attached]
    } else {
        vec![attached, free]
    }
}

fn geometry(points: &[RoutePoint]) -> Option<(Rect<Doc>, Vec<RelPoint>)> {
    if !points.iter().flatten().all(|value| value.is_finite()) {
        return None;
    }
    let extent = |axis: usize| {
        let first = points.first()?[axis];
        let (min, max) = points.iter().fold((first, first), |(min, max), point| {
            (min.min(point[axis]), max.max(point[axis]))
        });
        let start = ((min - 10.0) / 10.0).floor() * 10.0;
        let end = ((max + 10.0) / 10.0).ceil() * 10.0;
        checked_doc_integer(end)?;
        Some((
            checked_doc_integer(start)?,
            checked_doc_integer(end - start)?,
        ))
    };
    let (x, width) = extent(0)?;
    let (y, height) = extent(1)?;
    let local = points
        .iter()
        .map(|p| RelPoint::new(p[0] - f64::from(x), p[1] - f64::from(y)))
        .collect();
    Some((Rect::new(x, y, width, height), local))
}
