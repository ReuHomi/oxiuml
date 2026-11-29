//! Class boxes, compartments, and formatted panel text.

use oxiuml_diagram::{
    Element,
    measure::TextMeasure,
    panel::{HorizontalAlign, Line},
};

use crate::{DisplayList, RenderMeasure};

use super::{
    Theme,
    common::{
        TextPlacement, diagram_font, element_paint, font_size, horizontal_alignment,
        horizontal_anchor, initial_baseline, line_height, panel_block_height, push_separator,
        push_text, text_x,
    },
};

pub(super) fn draw(element: &Element, theme: &Theme, measure: RenderMeasure<'_>) -> DisplayList {
    let panel = &element.panel;
    let size = font_size(panel);
    let ink_height = line_height(measure, size);
    let block_height = panel_block_height(panel, ink_height);
    let mut baseline = initial_baseline(element, panel, ink_height, block_height);
    let mut output = DisplayList::new();
    output.push(crate::Shape::Rect {
        rect: super::common::component_bounds(element),
        paint: element_paint(theme, panel),
    });

    let rect = super::common::bounds(element);
    let mut after_separator = false;
    for line in &panel.lines {
        match line {
            Line::Separator(style) => {
                push_separator(&mut output, element, theme, baseline, ink_height, *style);
                baseline += 5.0;
                after_separator = true;
            }
            Line::Text { text, format } => {
                let default_alignment = if after_separator {
                    HorizontalAlign::Left
                } else {
                    HorizontalAlign::Center
                };
                let alignment = horizontal_alignment(panel, default_alignment);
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
