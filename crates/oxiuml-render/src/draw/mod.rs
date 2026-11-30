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
    for (_, element) in order {
        for shape in draw(element, theme, measure).shapes() {
            output.push(shape.clone());
        }
    }
    output
}
