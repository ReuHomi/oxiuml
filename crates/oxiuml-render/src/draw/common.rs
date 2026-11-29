//! Shared panel styling, measurement, and primitive-shape helpers.

use oxiuml_diagram::{
    Element,
    geom::Rect as DiagramRect,
    measure::{FontSpec as DiagramFontSpec, TextMeasure},
    panel::{Color, FontSize, HorizontalAlign, Line, LineStyle, Panel, VerticalAlign},
};

use crate::{
    DashPattern, DisplayList, FontSpec, LineCap, LineJoin, Paint, PathSegment, Point, Rgba, Shape,
    Stroke,
};

/// Theme colors used by element drawing and future canvas consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Default opaque line and text color.
    pub foreground: Rgba,
    /// Default transparent element fill.
    pub background: Rgba,
    /// Active canvas color.
    pub active_canvas: Rgba,
    /// Inactive canvas color.
    pub inactive_canvas: Rgba,
    /// Grid line color.
    pub grid: Rgba,
    dark: bool,
}

impl Theme {
    /// The light `UMLet` theme used by PNG and JPG reference exports.
    pub const fn light() -> Self {
        Self {
            foreground: Rgba::rgb(0, 0, 0),
            background: Rgba::with_alpha(255, 255, 255, 0),
            active_canvas: Rgba::rgb(255, 255, 255),
            inactive_canvas: Rgba::rgb(235, 235, 235),
            grid: Rgba::rgb(235, 235, 235),
            dark: false,
        }
    }

    /// The flat Darcula palette, available for later screen rendering.
    pub const fn dark() -> Self {
        Self {
            foreground: Rgba::rgb(255, 255, 255),
            background: Rgba::with_alpha(0, 0, 0, 0),
            active_canvas: Rgba::rgb(40, 40, 40),
            inactive_canvas: Rgba::rgb(40, 40, 40),
            grid: Rgba::rgb(70, 70, 70),
            dark: true,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

pub(super) const TEXT_INSET: f64 = 5.0;

pub(super) fn bounds(element: &Element) -> crate::Rect {
    let DiagramRect { origin, size } = element.bounds;
    crate::Rect::new(
        f64::from(origin.x),
        f64::from(origin.y),
        f64::from(size.width),
        f64::from(size.height),
    )
}

/// Return the element rectangle after the `Java2D` right/bottom clamp.
pub(super) fn component_bounds(element: &Element) -> crate::Rect {
    let rect = bounds(element);
    crate::Rect::new(
        rect.x,
        rect.y,
        (rect.width - 1.5).max(0.0),
        (rect.height - 1.5).max(0.0),
    )
}

pub(super) fn stroke(theme: &Theme, panel: &Panel, style: LineStyle) -> Stroke {
    let (dash, cap, miter) = match style {
        LineStyle::Solid => (None, LineCap::Square, 10.0),
        LineStyle::Dashed => (Some(DashPattern::dotted()), LineCap::Butt, 5.0),
        LineStyle::Dotted => (Some(DashPattern::fine_dotted()), LineCap::Butt, 5.0),
    };
    Stroke {
        color: foreground(theme, panel),
        width: 1.0,
        dash,
        cap,
        join: LineJoin::Miter,
        miter,
    }
}

pub(super) fn element_paint(theme: &Theme, panel: &Panel) -> Paint {
    Paint {
        stroke: Some(stroke(theme, panel, panel.line)),
        fill: Some(background(theme, panel)),
    }
}

pub(super) fn foreground(theme: &Theme, panel: &Panel) -> Rgba {
    panel
        .fg
        .map_or(theme.foreground, |color| resolve_color(theme, color, 255))
}

pub(super) fn background(theme: &Theme, panel: &Panel) -> Rgba {
    panel
        .bg
        .map_or(theme.background, |color| resolve_color(theme, color, 125))
}

fn resolve_color(theme: &Theme, color: Color, alpha: u8) -> Rgba {
    let [r, g, b] = match color {
        Color::Named(named) => {
            if theme.dark {
                named.dark_rgb()
            } else {
                named.light_rgb()
            }
        }
        Color::Rgb { r, g, b } => [r, g, b],
        Color::Transparent => [theme.background.r, theme.background.g, theme.background.b],
    };
    Rgba::with_alpha(r, g, b, alpha)
}

pub(super) fn font_size(panel: &Panel) -> FontSize {
    panel.font_size.unwrap_or(FontSize::DEFAULT)
}

pub(super) fn diagram_font(font_size: FontSize, bold: bool, italic: bool) -> DiagramFontSpec {
    DiagramFontSpec {
        size: font_size,
        bold,
        italic,
    }
}

pub(super) fn text_font(font: DiagramFontSpec) -> FontSpec {
    FontSpec {
        size: font.size.get(),
        bold: font.bold,
        italic: font.italic,
    }
}

pub(super) fn line_height(measure: crate::RenderMeasure<'_>, size: FontSize) -> f64 {
    measure.render_ink_height(diagram_font(size, false, false))
}

#[derive(Clone, Copy)]
pub(super) struct TextPlacement<'a> {
    pub(super) text: &'a str,
    pub(super) x: f64,
    pub(super) baseline: f64,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) width: f64,
}

pub(super) fn push_text(
    list: &mut DisplayList,
    panel: &Panel,
    theme: &Theme,
    placement: TextPlacement<'_>,
) {
    let TextPlacement {
        text,
        x,
        baseline,
        bold,
        italic,
        underline,
        width,
    } = placement;
    let font = diagram_font(font_size(panel), bold, italic);
    list.push(Shape::TextRun {
        pos: Point::new(x, baseline),
        text: text.to_owned(),
        font: text_font(font),
        color: foreground(theme, panel),
    });
    if underline && width > 0.0 {
        list.push(Shape::Path {
            segments: vec![
                PathSegment::MoveTo(Point::new(x, baseline + 1.0)),
                PathSegment::LineTo(Point::new(x + width, baseline + 1.0)),
            ],
            closed: false,
            paint: Paint {
                stroke: Some(stroke(theme, panel, LineStyle::Solid)),
                fill: None,
            },
        });
    }
}

pub(super) fn push_separator(
    list: &mut DisplayList,
    element: &Element,
    theme: &Theme,
    baseline: f64,
    ink_height: f64,
    style: LineStyle,
) {
    let rect = bounds(element);
    let y = baseline - ink_height + 2.5;
    list.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(rect.x + 0.5, y)),
            PathSegment::LineTo(Point::new(rect.x + rect.width - 1.5, y)),
        ],
        closed: false,
        paint: Paint {
            stroke: Some(stroke(theme, &element.panel, style)),
            fill: None,
        },
    });
}

pub(super) fn text_x(anchor: f64, visible_width: f64, alignment: HorizontalAlign) -> f64 {
    match alignment {
        HorizontalAlign::Left => anchor.trunc(),
        HorizontalAlign::Center => (anchor - visible_width / 2.0).trunc(),
        HorizontalAlign::Right => (anchor - visible_width).trunc(),
    }
}

pub(super) fn horizontal_anchor(rect: crate::Rect, alignment: HorizontalAlign) -> f64 {
    match alignment {
        HorizontalAlign::Left => rect.x + TEXT_INSET,
        HorizontalAlign::Center => rect.x + rect.width / 2.0,
        HorizontalAlign::Right => rect.x + rect.width - TEXT_INSET,
    }
}

pub(super) fn horizontal_alignment(panel: &Panel, default: HorizontalAlign) -> HorizontalAlign {
    panel.halign.unwrap_or(default)
}

pub(super) fn initial_baseline(
    element: &Element,
    panel: &Panel,
    ink_height: f64,
    block_height: f64,
) -> f64 {
    let rect = bounds(element);
    let top = rect.y + TEXT_INSET;
    match panel.valign.unwrap_or(VerticalAlign::Top) {
        VerticalAlign::Top => top + ink_height,
        VerticalAlign::Center => {
            (top + ink_height + (rect.height - block_height) / 2.0 + TEXT_INSET / 2.0)
                .max(rect.y + ink_height)
        }
        VerticalAlign::Bottom => {
            (rect.y + ink_height + rect.height - block_height - ink_height / 4.0)
                .max(rect.y + TEXT_INSET)
        }
    }
}

/// Calculate the total panel cursor contribution, including separator gaps.
pub(super) fn panel_block_height(panel: &Panel, ink_height: f64) -> f64 {
    let mut height = 0.0;
    for line in &panel.lines {
        height += match line {
            Line::Text { .. } => ink_height + 3.0,
            Line::Separator(_) => 5.0,
        };
    }
    height
}

/// Convert a diagram relation point to an absolute display-list point.
pub(super) fn absolute_point(element: &Element, x: f64, y: f64) -> Point {
    let origin = element.bounds.origin;
    Point::new(f64::from(origin.x) + x, f64::from(origin.y) + y)
}

/// Convert a segment into a painted open path.
pub(super) fn push_segment(list: &mut DisplayList, start: Point, end: Point, stroke: Stroke) {
    list.push(Shape::Path {
        segments: vec![PathSegment::MoveTo(start), PathSegment::LineTo(end)],
        closed: false,
        paint: Paint {
            stroke: Some(stroke),
            fill: None,
        },
    });
}
