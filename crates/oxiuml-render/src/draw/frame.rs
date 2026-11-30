//! Sequence frames with a UMLet-style open title tab.

use oxiuml_diagram::{
    Element,
    measure::TextMeasure,
    panel::{FontSize, HorizontalAlign, Line},
};

use crate::{DisplayList, Paint, PathSegment, Point, RenderMeasure, Shape};

use super::{
    Theme,
    common::{
        TextPlacement, absolute_point, bounds, component_bounds, diagram_font, font_size,
        horizontal_alignment, horizontal_anchor, line_height, push_separator, push_text, stroke,
        text_x,
    },
};

pub(super) fn draw(element: &Element, theme: &Theme, measure: RenderMeasure<'_>) -> DisplayList {
    let parts = draw_parts(element, theme, measure);
    let mut output = DisplayList::new();
    append(&mut output, &parts.outline);
    append(&mut output, &parts.title);
    append(&mut output, &parts.body);
    output
}

pub(super) struct FrameParts {
    pub(super) outline: DisplayList,
    pub(super) title: DisplayList,
    pub(super) body: DisplayList,
}

pub(super) fn draw_parts(
    element: &Element,
    theme: &Theme,
    measure: RenderMeasure<'_>,
) -> FrameParts {
    let panel = &element.panel;
    let size = font_size(panel);
    let ink_height = line_height(measure, size);
    let title_end = panel
        .lines
        .iter()
        .position(|line| matches!(line, Line::Separator(_)))
        .unwrap_or(panel.lines.len());
    let title = &panel.lines[..title_end];
    let title_height = title_height(title, ink_height);
    let tab_right = max_title_width(title, measure, size) + 0.6 * title_height;
    let mut outline = DisplayList::new();
    draw_outline(element, theme, title_height, tab_right, &mut outline);
    let text = FrameText {
        measure,
        size,
        ink_height,
    };
    let mut title_shapes = DisplayList::new();
    draw_title(element, theme, text, title, &mut title_shapes);
    let mut body = DisplayList::new();
    draw_body(element, theme, text, title_end, title_height, &mut body);
    FrameParts {
        outline,
        title: title_shapes,
        body,
    }
}

fn append(output: &mut DisplayList, part: &DisplayList) {
    for shape in part.shapes() {
        output.push(shape.clone());
    }
}

#[derive(Clone, Copy)]
struct FrameText<'a> {
    measure: RenderMeasure<'a>,
    size: FontSize,
    ink_height: f64,
}

fn title_height(title: &[Line], ink_height: f64) -> f64 {
    title.iter().fold(10.0, |height, line| {
        if matches!(line, Line::Text { .. }) {
            height + ink_height
        } else {
            height
        }
    })
}

fn max_title_width(title: &[Line], measure: RenderMeasure<'_>, size: FontSize) -> f64 {
    title
        .iter()
        .filter_map(|line| match line {
            Line::Text { text, format } => {
                Some(measure.visible_advance(text, diagram_font(size, format.bold, format.italic)))
            }
            Line::Separator(_) => None,
        })
        .fold(0.0_f64, f64::max)
}

fn draw_outline(
    element: &Element,
    theme: &Theme,
    title_height: f64,
    tab_right: f64,
    output: &mut DisplayList,
) {
    let rect = component_bounds(element);
    let outline = vec![
        PathSegment::MoveTo(absolute_point(element, tab_right, 0.0)),
        PathSegment::LineTo(Point::new(rect.x + rect.width, rect.y)),
        PathSegment::LineTo(Point::new(rect.x + rect.width, rect.y + rect.height)),
        PathSegment::LineTo(Point::new(rect.x, rect.y + rect.height)),
        PathSegment::LineTo(Point::new(rect.x, rect.y)),
        PathSegment::LineTo(absolute_point(element, tab_right, 0.0)),
        PathSegment::LineTo(absolute_point(
            element,
            tab_right,
            title_height - 0.4 * title_height,
        )),
        PathSegment::LineTo(absolute_point(
            element,
            tab_right - 0.4 * title_height,
            title_height,
        )),
        PathSegment::LineTo(absolute_point(element, 0.0, title_height)),
    ];
    output.push(Shape::Path {
        segments: outline,
        closed: false,
        paint: Paint {
            stroke: Some(stroke(theme, &element.panel, element.panel.line)),
            fill: None,
        },
    });
}

fn draw_title(
    element: &Element,
    theme: &Theme,
    text: FrameText<'_>,
    title: &[Line],
    output: &mut DisplayList,
) {
    let panel = &element.panel;
    let rect = bounds(element);
    let mut baseline = rect.y + 5.0 + text.ink_height;
    let alignment = horizontal_alignment(panel, HorizontalAlign::Left);
    for line in title {
        if let Line::Text {
            text: value,
            format,
        } = line
        {
            let font = diagram_font(text.size, format.bold, format.italic);
            let width = text.measure.visible_advance(value, font);
            let x = text_x(horizontal_anchor(rect, alignment), width, alignment);
            push_text(
                output,
                panel,
                theme,
                TextPlacement {
                    text: value,
                    x,
                    baseline,
                    bold: format.bold,
                    italic: format.italic,
                    underline: format.underline,
                    width,
                },
            );
            baseline += text.ink_height;
        }
    }
}

fn draw_body(
    element: &Element,
    theme: &Theme,
    text: FrameText<'_>,
    title_end: usize,
    title_height: f64,
    output: &mut DisplayList,
) {
    let panel = &element.panel;
    if title_end >= panel.lines.len() {
        return;
    }
    let rect = bounds(element);
    let mut baseline = rect.y + title_height + 5.0 + text.ink_height;
    for line in &panel.lines[title_end + 1..] {
        match line {
            Line::Separator(style) => {
                push_separator(output, element, theme, baseline, text.ink_height, *style);
                baseline += 5.0;
            }
            Line::Text {
                text: value,
                format,
            } => {
                let font = diagram_font(text.size, format.bold, format.italic);
                let width = text.measure.visible_advance(value, font);
                let align = horizontal_alignment(panel, HorizontalAlign::Left);
                let x = text_x(horizontal_anchor(rect, align), width, align);
                push_text(
                    output,
                    panel,
                    theme,
                    TextPlacement {
                        text: value,
                        x,
                        baseline,
                        bold: format.bold,
                        italic: format.italic,
                        underline: format.underline,
                        width,
                    },
                );
                baseline += text.ink_height + 3.0;
            }
        }
    }
}
