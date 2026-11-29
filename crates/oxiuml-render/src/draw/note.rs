//! Folded-corner note drawing and left-aligned panel text.

use oxiuml_diagram::{
    Element,
    measure::TextMeasure,
    panel::{HorizontalAlign, Line},
};

use crate::{DisplayList, Paint, PathSegment, Point, RenderMeasure, Shape};

use super::{
    Theme,
    common::{
        TextPlacement, bounds, component_bounds, diagram_font, element_paint, font_size,
        horizontal_alignment, horizontal_anchor, initial_baseline, line_height, panel_block_height,
        push_text, stroke, text_x,
    },
};

const FOLD_SIZE: f64 = 12.0;

pub(super) fn draw(element: &Element, theme: &Theme, measure: RenderMeasure<'_>) -> DisplayList {
    let panel = &element.panel;
    let rect = bounds(element);
    let size = font_size(panel);
    let ink_height = line_height(measure, size);
    let mut baseline = initial_baseline(
        element,
        panel,
        ink_height,
        panel_block_height(panel, ink_height),
    );
    let mut output = DisplayList::new();
    let clipped = component_bounds(element);
    let right = clipped.x + clipped.width;
    let bottom = clipped.y + clipped.height;
    let fold = rect.x + rect.width - FOLD_SIZE;
    output.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(rect.x, rect.y)),
            PathSegment::LineTo(Point::new(fold, rect.y)),
            PathSegment::LineTo(Point::new(right, rect.y + FOLD_SIZE)),
            PathSegment::LineTo(Point::new(right, bottom)),
            PathSegment::LineTo(Point::new(rect.x, bottom)),
        ],
        closed: true,
        paint: element_paint(theme, panel),
    });
    output.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(fold, rect.y)),
            PathSegment::LineTo(Point::new(fold, rect.y + FOLD_SIZE)),
            PathSegment::LineTo(Point::new(right, rect.y + FOLD_SIZE)),
        ],
        closed: false,
        paint: Paint {
            stroke: Some(stroke(theme, panel, panel.line)),
            fill: None,
        },
    });

    let alignment = horizontal_alignment(panel, HorizontalAlign::Left);
    for line in &panel.lines {
        match line {
            Line::Separator(style) => {
                super::common::push_separator(
                    &mut output,
                    element,
                    theme,
                    baseline,
                    ink_height,
                    *style,
                );
                baseline += 5.0;
            }
            Line::Text { text, format } => {
                let font = diagram_font(size, format.bold, format.italic);
                let width = measure.visible_advance(text, font);
                let x = text_x(horizontal_anchor(rect, alignment), width, alignment);
                push_text(
                    &mut output,
                    panel,
                    theme,
                    TextPlacement {
                        text,
                        x,
                        baseline,
                        bold: format.bold,
                        italic: format.italic,
                        underline: format.underline,
                        width,
                    },
                );
                baseline += ink_height + 3.0;
            }
        }
    }
    output
}
