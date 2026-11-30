//! Document-space attachment geometry, based on `Stickables` and `StickingPolygon`.

use std::collections::BTreeMap;

use super::{
    Effect, Scene,
    hit::{distance, length},
};
use crate::{
    Element, ElementKey, ElementKind,
    geom::{Doc, Grid, Rect, RelPoint, Vector},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attachment {
    node: ElementKey,
    relation: ElementKey,
    index: usize,
}

type Edge = [RelPoint; 2];

#[cfg(test)]
mod tests;

fn border(rect: Rect<Doc>) -> [Edge; 4] {
    let x = f64::from(rect.origin.x);
    let y = f64::from(rect.origin.y);
    let right = x + f64::from(rect.size.width);
    let bottom = y + f64::from(rect.size.height);
    let nw = RelPoint::new(x, y);
    let ne = RelPoint::new(right, y);
    let se = RelPoint::new(right, bottom);
    let sw = RelPoint::new(x, bottom);
    [[nw, ne], [ne, se], [se, sw], [sw, nw]]
}

#[allow(clippy::cast_possible_truncation)] // Java truncates the local relation point before adding the origin.
fn absolute(relation: &Element, index: usize) -> Option<RelPoint> {
    let p = relation.points.get(index)?;
    Some(RelPoint::new(
        f64::from(relation.bounds.origin.x.saturating_add(p.x as i32)),
        f64::from(relation.bounds.origin.y.saturating_add(p.y as i32)),
    ))
}

pub(super) fn capture(
    scene: &Scene<'_>,
    nodes: &[ElementKey],
    excluded: &[ElementKey],
) -> Vec<Attachment> {
    let mut attachments = Vec::new();
    for key in nodes {
        let Some(node) = scene
            .get(key)
            .filter(|node| node.kind != ElementKind::Relation)
        else {
            continue;
        };
        let edges = border(node.bounds);
        for relation in scene.elements.iter().filter(|e| {
            e.kind == ElementKind::Relation && e.points.len() >= 2 && !excluded.contains(&e.key)
        }) {
            for index in [0, relation.points.len() - 1] {
                if absolute(relation, index)
                    .is_some_and(|p| edges.iter().any(|&[a, b]| distance(a, b, p) < 9.0))
                {
                    attachments.push(Attachment {
                        node: key.clone(),
                        relation: relation.key.clone(),
                        index,
                    });
                }
            }
        }
    }
    attachments
}

pub(super) fn translate(
    scene: &Scene<'_>,
    keys: &[ElementKey],
    attachments: &[Attachment],
    delta: Vector<Doc>,
    shift: bool,
    grid: Grid,
) -> Vec<Effect> {
    let mut effects = vec![Effect::MoveElements {
        keys: keys.to_vec(),
        delta,
    }];
    if !shift {
        let changes = keys.iter().filter_map(|key| {
            let element = scene.get(key)?;
            let mut bounds = element.bounds;
            bounds.origin = bounds.origin + delta;
            Some((key, element.bounds, bounds))
        });
        effects.extend(follow(scene, attachments, changes, grid));
    }
    effects
}

pub(super) fn follow<'a>(
    scene: &Scene<'_>,
    attachments: &[Attachment],
    changes: impl IntoIterator<Item = (&'a ElementKey, Rect<Doc>, Rect<Doc>)>,
    grid: Grid,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    // Reflect previous changes in this sample, as Java executes each node move in order.
    let mut moved = BTreeMap::new();
    for (key, old, new) in changes {
        let changes = border(old)
            .into_iter()
            .zip(border(new))
            .filter(|(old, new)| old != new);
        for attachment in attachments
            .iter()
            .filter(|attachment| &attachment.node == key)
        {
            let lookup = (&attachment.relation, attachment.index);
            let Some(point) = moved
                .get(&lookup)
                .copied()
                .or_else(|| absolute(scene.get(&attachment.relation)?, attachment.index))
            else {
                continue;
            };
            let nearest = changes
                .clone()
                .filter_map(|(old, new)| {
                    let d = distance(old[0], old[1], point);
                    (d < f64::from(grid.get())).then_some((d, old, new))
                })
                .min_by(|first, next| first.0.total_cmp(&next.0));
            if let Some((_, old, new)) = nearest {
                let delta = edge_delta(point, old, new);
                if delta != Vector::new(0, 0) {
                    moved.insert(
                        lookup,
                        RelPoint::new(point.x + f64::from(delta.x), point.y + f64::from(delta.y)),
                    );
                    effects.push(Effect::MoveRelationPoint {
                        key: attachment.relation.clone(),
                        index: attachment.index,
                        delta,
                    });
                }
            }
        }
    }
    effects
}

// This also covers non-axis-aligned polygon edges from UMLet's original tests.
#[allow(clippy::cast_possible_truncation, clippy::float_cmp)] // Exact integer comparisons and Java narrowing.
fn edge_delta(point: RelPoint, [a, b]: Edge, [c, d]: Edge) -> Vector<Doc> {
    let horizontal = (c.x - d.x).abs() > (c.y - d.y).abs();
    let dx = (c.x as i32).saturating_sub(a.x as i32);
    let dy = (c.y as i32).saturating_sub(a.y as i32);
    if length(a, b) == length(c, d) {
        return Vector::new(dx, dy);
    }
    let shifted = if horizontal {
        RelPoint::new(point.x, point.y + f64::from(dy))
    } else {
        RelPoint::new(point.x + f64::from(dx), point.y)
    };
    let other = if distance(c, d, shifted) > 1.0 {
        let near = if length(c, shifted) < length(d, shifted) {
            c
        } else {
            d
        };
        if horizontal {
            near.x - point.x
        } else {
            near.y - point.y
        }
    } else {
        0.0
    } as i32;
    if horizontal {
        Vector::new(other, dy)
    } else {
        Vector::new(dx, other)
    }
}
