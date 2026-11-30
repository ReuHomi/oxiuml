//! Dependency-free SVG export for renderer-neutral display lists.

use std::fmt::Write as _;

use crate::{ContentRect, DisplayList, Paint, PathSegment, Point, Rect, Rgba, Shape};

const EXPORT_PADDING: f64 = 20.0;

/// Export a display list as a self-contained SVG document.
///
/// The page has a white background and 20 document-pixel padding on each side.
/// `scale` scales both the page and all vector geometry. The SVG uses explicit
/// platform font stacks matching [`crate::Fonts`] discovery order.
#[must_use]
pub fn export_svg(list: &DisplayList, content: ContentRect, scale: f64) -> String {
    let scale = valid_scale(scale);
    let width = dimension(content.width, scale);
    let height = dimension(content.height, scale);
    let transform = SvgTransform { content, scale };
    let mut output = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}px\" height=\"{}px\" viewBox=\"0 0 {} {}\">\n",
        number(width),
        number(height),
        number(width),
        number(height),
    );
    let _ = writeln!(
        output,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#ffffff\" />",
        number(width),
        number(height),
    );
    for shape in list.shapes() {
        write_shape(&mut output, shape, transform);
    }
    output.push_str("</svg>\n");
    output
}

#[derive(Clone, Copy)]
struct SvgTransform {
    content: ContentRect,
    scale: f64,
}

impl SvgTransform {
    fn x(self, x: f64) -> f64 {
        (x - self.content.x + EXPORT_PADDING) * self.scale
    }

    fn y(self, y: f64) -> f64 {
        (y - self.content.y + EXPORT_PADDING) * self.scale
    }

    fn rect(self, rect: Rect) -> Rect {
        Rect::new(
            self.x(rect.x),
            self.y(rect.y),
            rect.width * self.scale,
            rect.height * self.scale,
        )
    }
}

fn write_shape(output: &mut String, shape: &Shape, transform: SvgTransform) {
    match shape {
        Shape::Path {
            segments,
            closed,
            paint,
        } => {
            let data = path_data(segments, *closed, transform);
            let _ = writeln!(
                output,
                "<path d=\"{data}\"{} />",
                paint_attributes(paint, transform.scale),
            );
        }
        Shape::Rect { rect, paint } => {
            let rect = transform.rect(*rect);
            let _ = writeln!(
                output,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{} />",
                number(rect.x),
                number(rect.y),
                number(rect.width),
                number(rect.height),
                paint_attributes(paint, transform.scale),
            );
        }
        Shape::Ellipse { rect, paint } => {
            let rect = transform.rect(*rect);
            let _ = writeln!(
                output,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{} />",
                number(rect.x + rect.width / 2.0),
                number(rect.y + rect.height / 2.0),
                number((rect.width / 2.0).abs()),
                number((rect.height / 2.0).abs()),
                paint_attributes(paint, transform.scale),
            );
        }
        Shape::Arc {
            rect,
            start_angle,
            sweep_angle,
            paint,
        } => {
            let data = arc_data(*rect, *start_angle, *sweep_angle, transform);
            let _ = writeln!(
                output,
                "<path d=\"{data}\"{} />",
                paint_attributes(paint, transform.scale),
            );
        }
        Shape::TextRun {
            pos,
            text,
            font,
            color,
        } => write_text(output, *pos, text, *font, *color, transform),
    }
}

fn path_data(segments: &[PathSegment], closed: bool, transform: SvgTransform) -> String {
    let mut data = String::new();
    for segment in segments {
        match *segment {
            PathSegment::MoveTo(point) => write_point(&mut data, 'M', point, transform),
            PathSegment::LineTo(point) => write_point(&mut data, 'L', point, transform),
            PathSegment::QuadTo { control, to } => {
                let _ = write!(
                    data,
                    " Q {} {} {} {}",
                    number(transform.x(control.x)),
                    number(transform.y(control.y)),
                    number(transform.x(to.x)),
                    number(transform.y(to.y)),
                );
            }
            PathSegment::CubicTo {
                control1,
                control2,
                to,
            } => {
                let _ = write!(
                    data,
                    " C {} {} {} {} {} {}",
                    number(transform.x(control1.x)),
                    number(transform.y(control1.y)),
                    number(transform.x(control2.x)),
                    number(transform.y(control2.y)),
                    number(transform.x(to.x)),
                    number(transform.y(to.y)),
                );
            }
        }
    }
    if closed {
        data.push_str(" Z");
    }
    data.trim_start().to_owned()
}

fn write_point(data: &mut String, command: char, point: Point, transform: SvgTransform) {
    let _ = write!(
        data,
        " {command} {} {}",
        number(transform.x(point.x)),
        number(transform.y(point.y)),
    );
}

fn arc_data(rect: Rect, start: f64, sweep: f64, transform: SvgTransform) -> String {
    if !start.is_finite() || !sweep.is_finite() || sweep == 0.0 {
        return String::new();
    }
    let bounds = transform.rect(rect);
    let cx = bounds.x + bounds.width / 2.0;
    let cy = bounds.y + bounds.height / 2.0;
    let rx = (bounds.width / 2.0).abs();
    let ry = (bounds.height / 2.0).abs();
    let count = (sweep.abs() / 180.0).ceil().max(1.0);
    if !count.is_finite() || count > 4096.0 {
        return String::new();
    }
    let step = sweep / count;
    let point_at = |degrees: f64| {
        let angle = degrees.to_radians();
        Point::new(cx + rx * angle.cos(), cy + ry * angle.sin())
    };
    let mut data = String::new();
    let first = point_at(start);
    let _ = write!(data, "M {} {}", number(first.x), number(first.y));
    let mut index = 1.0;
    while index <= count {
        let end = point_at(start + step * index);
        let sweep_flag = u8::from(step > 0.0);
        let _ = write!(
            data,
            " A {} {} 0 0 {sweep_flag} {} {}",
            number(rx),
            number(ry),
            number(end.x),
            number(end.y),
        );
        index += 1.0;
    }
    data
}

fn paint_attributes(paint: &Paint, scale: f64) -> String {
    let mut attributes = String::new();
    if let Some(fill) = paint.fill {
        write_color(&mut attributes, "fill", fill);
    } else {
        attributes.push_str(" fill=\"none\"");
    }
    if let Some(stroke) = paint.stroke.as_ref().filter(|stroke| stroke.width > 0.0) {
        write_color(&mut attributes, "stroke", stroke.color);
        let _ = write!(
            attributes,
            " stroke-width=\"{}\" stroke-linecap=\"{}\" stroke-linejoin=\"{}\" stroke-miterlimit=\"{}\"",
            number(stroke.width * scale),
            match stroke.cap {
                crate::LineCap::Butt => "butt",
                crate::LineCap::Square => "square",
                crate::LineCap::Round => "round",
            },
            match stroke.join {
                crate::LineJoin::Miter => "miter",
                crate::LineJoin::Bevel => "bevel",
                crate::LineJoin::Round => "round",
            },
            number(stroke.miter),
        );
        if let Some(dash) = stroke.dash.as_ref()
            && !dash.intervals.is_empty()
        {
            attributes.push_str(" stroke-dasharray=\"");
            for (index, interval) in dash.intervals.iter().enumerate() {
                if index > 0 {
                    attributes.push(' ');
                }
                attributes.push_str(&number(interval * scale));
            }
            let _ = write!(
                attributes,
                "\" stroke-dashoffset=\"{}\"",
                number(dash.phase * scale),
            );
        }
    } else {
        attributes.push_str(" stroke=\"none\"");
    }
    attributes
}

fn write_color(attributes: &mut String, name: &str, color: Rgba) {
    let _ = write!(
        attributes,
        " {name}=\"#{:02x}{:02x}{:02x}\"",
        color.r, color.g, color.b
    );
    if color.a != 255 {
        let _ = write!(
            attributes,
            " {name}-opacity=\"{}\"",
            number(f64::from(color.a) / 255.0),
        );
    }
}

fn write_text(
    output: &mut String,
    pos: Point,
    text: &str,
    font: crate::FontSpec,
    color: Rgba,
    transform: SvgTransform,
) {
    let _ = write!(
        output,
        "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\" font-weight=\"{}\" font-style=\"{}\"",
        number(transform.x(pos.x)),
        number(transform.y(pos.y)),
        escape_attribute(font_families()),
        number(font.size * transform.scale),
        if font.bold { "bold" } else { "normal" },
        if font.italic { "italic" } else { "normal" },
    );
    write_color(output, "fill", color);
    output.push_str(" xml:space=\"preserve\">");
    escape_text_into(output, text);
    output.push_str("</text>\n");
}

#[cfg(target_os = "windows")]
const fn font_families() -> &'static str {
    "Arial, 'Malgun Gothic', 'Segoe UI Symbol', sans-serif"
}

#[cfg(target_os = "macos")]
const fn font_families() -> &'static str {
    "Arial, Helvetica, 'Apple SD Gothic Neo', sans-serif"
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const fn font_families() -> &'static str {
    "Arial, 'Liberation Sans', 'DejaVu Sans', 'Noto Sans', 'Noto Sans CJK', sans-serif"
}

fn escape_attribute(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    escape_text_into(&mut escaped, value);
    escaped
}

fn escape_text_into(output: &mut String, value: &str) {
    for character in value.chars() {
        output.push_str(match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&apos;",
            _ => {
                output.push(character);
                continue;
            }
        });
    }
}

fn dimension(content_dimension: f64, scale: f64) -> f64 {
    (finite_or_zero(content_dimension).max(0.0) + 2.0 * EXPORT_PADDING) * scale
}

fn valid_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn number(value: f64) -> String {
    let value = finite_or_zero(value);
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
