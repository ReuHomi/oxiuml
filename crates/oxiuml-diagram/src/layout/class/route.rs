use std::collections::BTreeMap;

use oxiuml_sync::{Anchor, Directives, Side, Target, relation_ids};
use oxiuml_syntax::{NodeName, Relation, RelationEnd};

use crate::{
    ElementKey, Layout,
    geom::{Doc, Grid, Point, Rect, RelPoint},
};

use super::{
    super::{
        Skipped,
        common::{bottom, font, integer, relation, right, style},
    },
    text::relation_panel,
};

pub(super) const LOLLIPOP_DISTANCE: i32 = 40;
pub(super) const LOLLIPOP_FIRST: i32 = 20;
pub(super) const LOLLIPOP_STEP: i32 = 30;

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

pub(super) fn convert(
    relations: &[Relation],
    boxes: &BTreeMap<&NodeName, Rect<Doc>>,
    directives: &Directives,
    previous: Option<&Layout>,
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
                            .chain(route.bends.iter().copied().map(Point::from))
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
            if let Some(old) = previous.and_then(|p| p.get(&key)) {
                panel.font_size = old.panel.font_size;
                panel.fg = old.panel.fg;
            }
            panel.font_size = font(directives, &target).or(panel.font_size);
            style(&mut panel, directives, &target);
        }
        let (bounds, local) = geometry(&points);
        result.insert(relation(key, bounds, panel, local));
    }
}

fn anchor(r: Rect<Doc>, anchor: Anchor) -> Point<Doc> {
    let x = r
        .origin
        .x
        .saturating_add(anchor.offset.max(0).min(r.size.width));
    let y = r
        .origin
        .y
        .saturating_add(anchor.offset.max(0).min(r.size.height));
    match anchor.side {
        Side::Top => Point::new(x, r.origin.y),
        Side::Bottom => Point::new(x, bottom(r)),
        Side::Left => Point::new(r.origin.x, y),
        Side::Right => Point::new(right(r), y),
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

pub(super) fn straight(
    a: Rect<Doc>,
    b: Rect<Doc>,
    k: i32,
    n: i32,
    reversed: bool,
) -> Vec<Point<Doc>> {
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

fn exit(r: Rect<Doc>, x: f64, y: f64, dx: f64, dy: f64) -> Point<Doc> {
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
    Point::new(
        integer((x + t * dx + 0.5).floor()),
        integer((y + t * dy + 0.5).floor()),
    )
}

pub(super) fn self_loop(r: Rect<Doc>, k: i32) -> Vec<Point<Doc>> {
    let (right, top) = (right(r), r.origin.y);
    let reach = k.saturating_mul(20).saturating_add(30);
    let (left, above, outside, below) = (
        right.saturating_sub(20),
        top.saturating_sub(reach),
        right.saturating_add(reach),
        top.saturating_add(20),
    );
    vec![
        Point::new(left, top),
        Point::new(left, above),
        Point::new(outside, above),
        Point::new(outside, below),
        Point::new(right, below),
    ]
}

pub(super) fn lollipop(r: Rect<Doc>, k: i32, at_start: bool) -> Vec<Point<Doc>> {
    let x = right(r);
    let y = r
        .origin
        .y
        .saturating_add(LOLLIPOP_FIRST.saturating_add(k.saturating_mul(LOLLIPOP_STEP)));
    let attached = Point::new(x, y);
    let free = Point::new(x.saturating_add(LOLLIPOP_DISTANCE), y);
    if at_start {
        vec![free, attached]
    } else {
        vec![attached, free]
    }
}

pub(super) fn geometry(points: &[Point<Doc>]) -> (Rect<Doc>, Vec<RelPoint>) {
    let grid = Grid::DOCUMENT;
    let extent = |values: &[i32]| {
        let min = values.iter().copied().min().unwrap_or(0);
        let max = values.iter().copied().max().unwrap_or(0);
        let start = grid.floor(min.saturating_sub(10));
        (
            start,
            grid.ceil(max.saturating_add(10)).saturating_sub(start),
        )
    };
    let (x, width) = extent(&points.iter().map(|p| p.x).collect::<Vec<_>>());
    let (y, height) = extent(&points.iter().map(|p| p.y).collect::<Vec<_>>());
    let local = points
        .iter()
        .map(|p| RelPoint::new(f64::from(p.x) - f64::from(x), f64::from(p.y) - f64::from(y)))
        .collect();
    (Rect::new(x, y, width, height), local)
}
