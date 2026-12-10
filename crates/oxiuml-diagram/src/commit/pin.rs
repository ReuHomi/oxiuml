use oxiuml_sync::{Change, Directives};
use oxiuml_syntax::Diagram;

use crate::{
    ElementKey, Layout, TextMeasure,
    apply::{absolute_points, differences},
    layout,
};

use super::{CommitResult, anchor_point, box_bounds, directive_point, round_point, route, styles};

/// Record every class and participant box position, for saving or CLI layout.
#[must_use]
pub fn pin_boxes(layout: &Layout) -> Vec<Change> {
    crate::apply::box_positions(layout)
        .into_iter()
        .map(|(name, point)| Change::Moved(name, directive_point(point)))
        .collect()
}

/// Plan the directives needed to reproduce the displayed canvas after reopening.
/// The optional last generated layout supplies positions for temporarily deleted boxes.
#[must_use]
pub fn pin_canvas(
    displayed: &Layout,
    generated: &Layout,
    model: &Diagram,
    directives: &Directives,
    measure: &impl TextMeasure,
) -> Vec<Change> {
    let mut input = directives.clone();
    for (name, point) in crate::apply::box_positions(generated)
        .into_iter()
        .chain(crate::apply::box_positions(displayed))
    {
        input.layout.insert(name, directive_point(point));
    }
    let fresh = layout(model, &input, None, measure);
    let mut result = CommitResult::default();
    for element in displayed.elements() {
        if let Some(reopened) = fresh.get(&element.key) {
            styles::append(
                element,
                model,
                directives,
                &differences(reopened, Some(element)),
                &mut result,
            );
        }
    }
    let mut changes = result.changes;
    if let Diagram::Class(model) = model {
        let automatic = crate::layout::automatic_routes(model, displayed);
        for element in displayed.elements() {
            let ElementKey::Relation(id) = &element.key else {
                continue;
            };
            let Some(current) = route(displayed, displayed, id) else {
                continue;
            };
            let auto = route(&automatic, displayed, id);
            let saved = directives.route.get(id);
            if saved.or(auto.as_ref()) == Some(&current) {
                continue;
            }
            // A route directive cannot keep detached endpoints. Leave those
            // unsaved instead of silently snapping them or clearing dirty state.
            let mut points = absolute_points(element).map(round_point);
            let Some((first, last)) = points.next().zip(points.last()) else {
                continue;
            };
            let Some((from, to)) =
                box_bounds(displayed, &id.from).zip(box_bounds(displayed, &id.to))
            else {
                continue;
            };
            if first != anchor_point(from, current.from) || last != anchor_point(to, current.to) {
                continue;
            }
            if auto.as_ref() == Some(&current) {
                changes.push(Change::RouteReset(id.clone()));
            } else {
                changes.push(Change::Rerouted(id.clone(), current));
            }
        }
    }
    changes.extend(input.layout.into_iter().filter_map(|(name, point)| {
        (directives.layout.get(&name) != Some(&point)).then_some(Change::Moved(name, point))
    }));
    changes
}
