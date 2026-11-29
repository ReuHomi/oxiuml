//! Sequence frames with a UMLet-style open title tab.

use oxiuml_diagram::{
    Element,
    measure::TextMeasure,
    panel::{HorizontalAlign, Line},
};

use crate::{DisplayList, Paint, PathSegment, Point, RenderMeasure, Shape};

use super::{
    Theme,
    common::{
        absolute_point, bounds, diagram_font, font_size, horizontal_alignment, horizontal_anchor,
        line_height, push_separator, push_text, stroke, text_x,
    },
};

pub(super) fn draw(element: &Element, theme: &Theme, measure: &RenderMeasure<'_>) -> DisplayList {
    let panel = &element.panel;
    let size = font_size(panel);
    let ink_height = line_height(measure, size);
    let title_end = panel
        .lines
        .iter()
        .position(|line| matches!(line, Line::Separator(_)))
        .unwrap_or(panel.lines.len());
    let title = &panel.lines[..title_end];
    let title_height = title.iter().fold(10.0, |height, line| {
        if matches!(line, Line::Text { .. }) {
            height + ink_height
        } else {
            height
        }
    });
    let corner = title_height * 0.4;
    let max_width = title
        .iter()
        .filter_map(|line| match line {
            Line::Text { text, format } => {
                Some(measure.visible_advance(text, diagram_font(size, format.bold, format.italic)))
            }
            Line::Separator(_) => None,
        })
        .fold(0.0_f64, f64::max);
    let tab_right = max_width + 1.5 * corner;
    let rect = bounds(element);
    let mut output = DisplayList::new();

    let outline = vec![
        PathSegment::MoveTo(absolute_point(element, tab_right, 0.0)),
        PathSegment::LineTo(Point::new(rect.x + rect.width, rect.y)),
        PathSegment::LineTo(Point::new(rect.x + rect.width, rect.y + rect.height)),
        PathSegment::LineTo(Point::new(rect.x, rect.y + rect.height)),
        PathSegment::LineTo(Point::new(rect.x, rect.y)),
        PathSegment::LineTo(absolute_point(element, tab_right, 0.0)),
        PathSegment::LineTo(absolute_point(element, tab_right, title_height - corner)),
        PathSegment::LineTo(absolute_point(element, tab_right - corner, title_height)),
        PathSegment::LineTo(absolute_point(element, 0.0, title_height)),
    ];
    output.push(Shape::Path {
        segments: outline,
        closed: false,
        paint: Paint {
            stroke: Some(stroke(theme, panel, panel.line)),
            fill: None,
        },
    });

    let mut baseline = rect.y + 5.0 + ink_height;
    let alignment = horizontal_alignment(panel, HorizontalAlign::Left);
    for line in title {
        if let Line::Text { text, format } = line {
            let font = diagram_font(size, format.bold, format.italic);
            let width = measure.visible_advance(text, font);
            let x = text_x(horizontal_anchor(rect, alignment), width, alignment);
            push_text(
                &mut output,
                panel,
                theme,
                text,
                x,
                baseline,
                format.bold,
                format.italic,
                format.underline,
                width,
            );
            baseline += ink_height;
        }
    }

    if title_end < panel.lines.len() {
        baseline = rect.y + title_height + 5.0 + ink_height;
        for line in &panel.lines[title_end + 1..] {
            match line {
                Line::Separator(style) => {
                    push_separator(&mut output, element, theme, baseline, ink_height, *style);
                    baseline += 5.0;
                }
                Line::Text { text, format } => {
                    let font = diagram_font(size, format.bold, format.italic);
                    let width = measure.visible_advance(text, font);
                    let default_align = HorizontalAlign::Left;
                    let align = horizontal_alignment(panel, default_align);
                    let x = text_x(horizontal_anchor(rect, align), width, align);
                    push_text(
                        &mut output,
                        panel,
                        theme,
                        text,
                        x,
                        baseline,
                        format.bold,
                        format.italic,
                        format.underline,
                        width,
                    );
                    baseline += ink_height + 3.0;
                }
            }
        }
    }
    output
}
