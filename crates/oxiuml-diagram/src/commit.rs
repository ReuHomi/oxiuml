//! Translate a completed canvas transaction to ordered Mermaid source changes.

use std::collections::BTreeMap;

use oxiuml_sync::{
    Anchor, Change, ColorChange, DirectivePoint, DirectiveSize, Directives, RelationId, Route,
    Side, StatementTarget, StyleChange, Target,
};
use oxiuml_syntax::{Diagram, NodeName};

use crate::{
    ElementKey, Layout,
    apply::{Canvas, CanvasEdit, EditAspect, absolute_points, differences, layout_name},
    geom::{Doc, Point, Rect, Vector},
    interact::{Commit, Effect},
};

mod pin;
mod styles;

pub use pin::{pin_boxes, pin_canvas};

/// A planned writeback for one completed gesture or canvas command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommitResult {
    /// Apply these as one `oxiuml_sync::write` batch. Their order is styles,
    /// routes, positions (style edits include font and size).
    pub changes: Vec<Change>,
    /// Unsupported aspects to track in canvas-only history.
    pub canvas_only: Vec<CanvasEdit>,
    accepted: Vec<CanvasEdit>,
    unwritten_anchors: Vec<Effect>,
}

impl CommitResult {
    /// Update the baseline after the host successfully applies `changes` to
    /// the source (including an empty batch). Also restore endpoints of
    /// unwritten class relations that drifted off their original endpoint box.
    pub fn accept(&self, canvas: &mut Canvas) {
        for effect in &self.unwritten_anchors {
            canvas.edit(effect);
        }
        for edit in &self.accepted {
            canvas.accept(&edit.key, edit.aspect);
        }
    }
}

/// Derive source edits after the final drag sample and bend cleanup. `before`
/// is the snapshot at transaction start (not the previous mouse sample).
#[must_use]
pub fn commit(
    before: &Canvas,
    after: &Canvas,
    diagram: &Diagram,
    directives: &Directives,
    gesture: &Commit,
) -> CommitResult {
    let mut result = CommitResult::default();
    let mut pending = Vec::new();
    for after in after.displayed().elements() {
        let Some(before) = before.displayed().get(&after.key) else {
            continue;
        };
        let changed = differences(before, Some(after));
        styles::append_with_diagram(after, Some(diagram), directives, &changed, &mut result);
        pending.extend(changed);
    }
    for old in before.displayed().elements() {
        if after.displayed().get(&old.key).is_none() {
            pending.extend(differences(old, None));
        }
    }
    if let Diagram::Class(model) = diagram {
        let auto = crate::layout::automatic_routes(model, after.displayed());
        routes(
            before.displayed(),
            after.displayed(),
            &auto,
            directives,
            gesture,
            &mut result,
        );
    }
    let old = crate::apply::box_positions(before.displayed());
    for (name, point) in moved(&old, after.displayed()) {
        let key = match diagram {
            Diagram::Class(_) => ElementKey::Class(name.clone()),
            Diagram::Sequence(_) => ElementKey::Participant(name.clone()),
        };
        result
            .changes
            .push(Change::Moved(name, directive_point(point)));
        result.accepted.push(CanvasEdit {
            key,
            aspect: EditAspect::Position,
        });
    }
    // Related geometry which the layout regenerates for a box edit is not an
    // independent edit. Explicitly selected/manual changes still need history.
    let moved_box = result
        .accepted
        .iter()
        .any(|e| matches!(e.aspect, EditAspect::Position | EditAspect::Size));
    for edit in pending {
        if moved_box
            && implied_move(&edit, before.displayed(), after.displayed(), gesture)
            && !result.accepted.contains(&edit)
        {
            result.accepted.push(edit);
        } else if !result.accepted.contains(&edit) {
            result.canvas_only.push(edit);
        }
    }
    result
}

fn implied_move(edit: &CanvasEdit, before: &Layout, after: &Layout, gesture: &Commit) -> bool {
    match &edit.key {
        ElementKey::Lifeline(name) if edit.aspect == EditAspect::Position => same_shift(
            before,
            after,
            &edit.key,
            &ElementKey::Participant(name.clone()),
        ),
        ElementKey::Activation(_) if edit.aspect == EditAspect::Position => before
            .get(&edit.key)
            .and_then(|e| e.panel.group.as_ref())
            .is_some_and(|group| {
                after.elements().iter().any(|e| {
                    matches!(e.key, ElementKey::Participant(_))
                        && e.panel.group.as_ref() == Some(group)
                        && same_shift(before, after, &edit.key, &e.key)
                })
            }),
        ElementKey::Message(_) | ElementKey::UnpinnedRelation(_) => {
            edit.aspect == EditAspect::Path && !gesture.direct_routes.contains(&edit.key)
        }
        _ => false,
    }
}

fn same_shift(before: &Layout, after: &Layout, first: &ElementKey, next: &ElementKey) -> bool {
    let shift = |key| Some(after.get(key)?.bounds.origin - before.get(key)?.bounds.origin);
    shift(first) == shift(next)
}

/// Return changed known box names in the order of the current layout.
#[must_use]
pub fn moved(
    before: &BTreeMap<NodeName, Point<Doc>>,
    after: &Layout,
) -> Vec<(NodeName, Point<Doc>)> {
    after
        .elements()
        .iter()
        .filter_map(|e| {
            let name = layout_name(&e.key)?;
            (*before.get(name)? != e.bounds.origin).then(|| (name.clone(), e.bounds.origin))
        })
        .collect()
}

fn directive_point(point: Point<Doc>) -> DirectivePoint {
    DirectivePoint {
        x: point.x,
        y: point.y,
    }
}

/// Whether the source can store the specified edit aspect for an element.
#[must_use]
pub fn persistable(key: &ElementKey, aspect: EditAspect) -> bool {
    use EditAspect::{Fill, Font, Stroke};

    match aspect {
        Fill => {
            style_target(key).is_some()
                && !matches!(key, ElementKey::Message(_) | ElementKey::Divider(_))
        }
        Font => matches!(
            style_target(key),
            Some(Target::Class(_) | Target::Participant(_) | Target::Relation(_))
        ),
        Stroke => style_target(key).is_some(),
        _ => true,
    }
}

/// Return the supported source target, independent of the properties it accepts.
#[must_use]
pub fn style_target(key: &ElementKey) -> Option<Target> {
    Some(match key {
        ElementKey::Class(name) if layout_name(key).is_some() => Target::Class(name.clone()),
        ElementKey::Participant(name) if layout_name(key).is_some() => {
            Target::Participant(name.clone())
        }
        ElementKey::Lifeline(name) if !name.as_str().chars().any(char::is_whitespace) => {
            Target::Lifeline(name.clone())
        }
        ElementKey::Relation(id) => Target::Relation(id.clone()),
        ElementKey::Message(i) => Target::Statement(StatementTarget::Message(i.0)),
        ElementKey::Activation(i) => Target::Statement(StatementTarget::Activation(i.0)),
        ElementKey::Frame(i) => Target::Statement(StatementTarget::Frame(i.0)),
        ElementKey::Divider(i) => Target::Statement(StatementTarget::Divider(i.0)),
        ElementKey::Note(i) => Target::Statement(StatementTarget::Note(i.0)),
        _ => return None,
    })
}

/// Convert an original `UMLet` local screen coordinate to an absolute document
/// position. Rust canvas boxes already store this position and need no conversion.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // Match Java Math.round, saturating if out of range.
pub fn to_layout_point(
    local: Point<crate::geom::Screen>,
    grid: i32,
    origin: Point<Doc>,
) -> Option<Point<Doc>> {
    if grid <= 0 {
        return None;
    }
    let coord = |value: f32| (f64::from(value) * 10.0 / f64::from(grid) + 0.5).floor() as i32;
    Some(origin + Vector::new(coord(local.x), coord(local.y)))
}

fn routes(
    before: &Layout,
    after: &Layout,
    auto: &Layout,
    directives: &Directives,
    gesture: &Commit,
    output: &mut CommitResult,
) {
    for element in after.elements() {
        let ElementKey::Relation(id) = &element.key else {
            continue;
        };
        let (Some(was), Some(now)) = (route(before, before, id), route(after, after, id)) else {
            continue;
        };
        let saved = directives.route.contains_key(id);
        let direct = gesture.direct_routes.contains(&element.key);
        let mut written = false;
        if now != was && (saved || direct || now.bends != was.bends) {
            if route(auto, after, id).as_ref() == Some(&now) {
                if saved {
                    output.changes.push(Change::RouteReset(id.clone()));
                    written = true;
                }
            } else {
                output
                    .changes
                    .push(Change::Rerouted(id.clone(), now.clone()));
                written = true;
            }
        }
        let (Some(from), Some(to)) = (box_bounds(after, &id.from), box_bounds(after, &id.to))
        else {
            continue;
        };
        if !written {
            let mut points = absolute_points(element);
            let endpoints = points.next().zip(points.last());
            if let Some((first, last)) = endpoints {
                for (index, actual, expected) in [
                    (0, first, anchor_point(from, now.from)),
                    (element.points.len() - 1, last, anchor_point(to, now.to)),
                ] {
                    let delta = expected - round_point(actual);
                    if delta.x.unsigned_abs() > 1 || delta.y.unsigned_abs() > 1 {
                        output.unwritten_anchors.push(Effect::MoveRelationPoint {
                            key: element.key.clone(),
                            index,
                            delta,
                        });
                    }
                }
            }
        }
        output.accepted.push(CanvasEdit {
            key: element.key.clone(),
            aspect: EditAspect::Path,
        });
    }
}

fn box_bounds(layout: &Layout, name: &NodeName) -> Option<Rect<Doc>> {
    layout
        .get(&ElementKey::Class(name.clone()))
        .map(|e| e.bounds)
}

/// Describe a class route relative to the specified current endpoint boxes.
#[must_use]
pub fn route(relations: &Layout, boxes: &Layout, id: &RelationId) -> Option<Route> {
    let relation = relations.get(&ElementKey::Relation(id.clone()))?;
    let points: Vec<_> = absolute_points(relation).map(round_point).collect();
    if points.len() < 2 {
        return None;
    }
    let last = points.len() - 1;
    Some(Route {
        from: nearest_anchor(box_bounds(boxes, &id.from)?, points[0]),
        bends: points[1..last]
            .iter()
            .copied()
            .map(directive_point)
            .collect(),
        to: nearest_anchor(box_bounds(boxes, &id.to)?, points[last]),
    })
}

/// Clamp a released endpoint to its nearest side on the original endpoint box.
/// Equal distances use top, bottom, left, right in that order.
#[must_use]
pub fn nearest_anchor(bounds: Rect<Doc>, at: Point<Doc>) -> Anchor {
    let w = bounds.size.width.max(0);
    let h = bounds.size.height.max(0);
    let offset = at - bounds.origin;
    let along_x = offset.x.clamp(0, w);
    let along_y = offset.y.clamp(0, h);
    let candidates = [
        (Side::Top, along_x),
        (Side::Bottom, along_x),
        (Side::Left, along_y),
        (Side::Right, along_y),
    ];
    candidates
        .into_iter()
        .map(|(side, offset)| Anchor { side, offset })
        .min_by_key(|anchor| {
            let anchored = anchor_point(bounds, *anchor);
            let dx = i128::from(anchored.x) - i128::from(at.x);
            let dy = i128::from(anchored.y) - i128::from(at.y);
            dx * dx + dy * dy
        })
        .unwrap_or(Anchor {
            side: Side::Top,
            offset: 0,
        })
}

fn anchor_point(bounds: Rect<Doc>, anchor: Anchor) -> Point<Doc> {
    let w = bounds.size.width.max(0);
    let h = bounds.size.height.max(0);
    let x = anchor.offset.clamp(0, w);
    let y = anchor.offset.clamp(0, h);
    bounds.origin
        + match anchor.side {
            Side::Top => Vector::new(x, 0),
            Side::Bottom => Vector::new(x, h),
            Side::Left => Vector::new(0, y),
            Side::Right => Vector::new(w, y),
        }
}

#[allow(clippy::cast_possible_truncation)] // Java Math.round, saturating if out of range.
fn round_point(p: crate::geom::RelPoint) -> Point<Doc> {
    Point::new((p.x + 0.5).floor() as i32, (p.y + 0.5).floor() as i32)
}

/// Reset the selected saved class routes to their automatic routing.
#[must_use]
pub fn reset_routes(keys: &[ElementKey], directives: &Directives) -> Vec<Change> {
    keys.iter()
        .filter_map(|key| match key {
            ElementKey::Relation(id) if directives.route.contains_key(id) => {
                Some(Change::RouteReset(id.clone()))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistable_matches_element_and_aspect_support() {
        let name = NodeName::from("A");
        let relation = RelationId {
            from: name.clone(),
            to: NodeName::from("B"),
            from_end: oxiuml_syntax::RelationEnd::None,
            to_end: oxiuml_syntax::RelationEnd::None,
            line: oxiuml_syntax::RelationLine::Solid,
            ordinal: 0,
        };
        let keys = [
            (ElementKey::Class(name.clone()), true, true, true),
            (ElementKey::Participant(name.clone()), true, true, true),
            (ElementKey::Relation(relation), true, true, true),
            (ElementKey::UnpinnedRelation(0), false, false, false),
            (
                ElementKey::Message(crate::StatementId(0)),
                false,
                true,
                false,
            ),
            (ElementKey::Frame(crate::StatementId(0)), true, true, false),
            (ElementKey::Note(crate::StatementId(0)), true, true, false),
            (
                ElementKey::Activation(crate::StatementId(0)),
                true,
                true,
                false,
            ),
            (ElementKey::Lifeline(name), true, true, false),
            (
                ElementKey::Divider(crate::StatementId(0)),
                false,
                true,
                false,
            ),
        ];
        for (key, fill, stroke, font) in keys {
            assert_eq!(persistable(&key, EditAspect::Fill), fill, "{key:?} fill");
            assert_eq!(
                persistable(&key, EditAspect::Stroke),
                stroke,
                "{key:?} stroke"
            );
            assert_eq!(persistable(&key, EditAspect::Font), font, "{key:?} font");
        }
    }
}
