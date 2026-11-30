//! UMLet-compatible element drawing into renderer-neutral display lists.

mod arrows;
mod class;
mod common;
mod frame;
mod generic;
mod note;
mod relation;

use oxiuml_diagram::{Element, ElementKind};

use crate::DisplayList;

pub use common::Theme;

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

/// Draw one UML element in document coordinates.
///
/// Shape and text positions are absolute document coordinates. The returned
/// list keeps each element's internal paint order (fill, stroke, marks, text).
/// Use [`draw_layout`] when element layer ordering also matters.
#[must_use]
pub fn draw(element: &Element, theme: &Theme, measure: &crate::RenderMeasure<'_>) -> DisplayList {
    match element.kind {
        ElementKind::Class => class::draw(element, theme, *measure),
        ElementKind::Generic => generic::draw(element, theme, *measure),
        ElementKind::Frame => frame::draw(element, theme, *measure),
        ElementKind::Note => note::draw(element, theme, *measure),
        ElementKind::Relation => relation::draw(element, theme, *measure),
    }
}

/// Draw elements in `UMLet` layer order, preserving first-in-front order within a layer.
#[must_use]
pub fn draw_layout(
    elements: &[Element],
    theme: &Theme,
    measure: &crate::RenderMeasure<'_>,
) -> DisplayList {
    let mut order: Vec<_> = elements.iter().enumerate().collect();
    order.sort_by(|(left_index, left), (right_index, right)| {
        left.panel
            .layer
            .cmp(&right.panel.layer)
            .then_with(|| right_index.cmp(left_index))
    });
    let mut output = DisplayList::new();
    let mut deferred_titles = Vec::new();
    let mut titles_drawn = false;
    for (_, element) in order {
        if !titles_drawn && element.panel.layer > 0 {
            for title in &deferred_titles {
                append(&mut output, title);
            }
            titles_drawn = true;
        }
        if element.kind == ElementKind::Frame && element.panel.layer < 0 {
            let parts = frame::draw_parts(element, theme, *measure);
            append(&mut output, &parts.outline);
            append(&mut output, &parts.body);
            deferred_titles.push(parts.title);
        } else {
            append(&mut output, &draw(element, theme, measure));
        }
    }
    if !titles_drawn {
        for title in &deferred_titles {
            append(&mut output, title);
        }
    }
    output
}

fn append(output: &mut DisplayList, shapes: &DisplayList) {
    for shape in shapes.shapes() {
        output.push(shape.clone());
    }
}
