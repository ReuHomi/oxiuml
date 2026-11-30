//! Font outline conversion and antialiased text rasterization.

use ab_glyph::{Font, OutlineCurve};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use crate::{FontSpec, Fonts, Metrics, Point, Rgba};

use super::{RasterTransform, f32_from_f64};

pub(super) fn draw_text(
    pixmap: &mut Pixmap,
    pos: Point,
    text: &str,
    spec: FontSpec,
    color_value: Rgba,
    transform: RasterTransform,
    fonts: &Fonts,
) {
    let size = f32_from_f64(spec.size.max(0.0)) * transform.scale;
    if !size.is_finite() || size == 0.0 || !pos.x.is_finite() || !pos.y.is_finite() {
        return;
    }
    let baseline = transform.text_point(pos);
    let metrics = Metrics::new(fonts);
    let line_step = (f32_from_f64(metrics.line_height(spec)) * transform.scale).max(size);
    let mut baseline_y = baseline.y;
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        let mut pen_x = baseline.x;
        for character in line.chars() {
            let selected = fonts.for_char(character, spec.bold, spec.italic);
            let face = selected.font;
            let Some(units_per_em) = face.units_per_em() else {
                continue;
            };
            let factor = size / units_per_em;
            let glyph_id = face.glyph_id(character);
            if let Some(outline) = face.outline(glyph_id)
                && let Some(path) = outline_path(
                    &outline.curves,
                    pen_x,
                    baseline_y,
                    factor,
                    selected.synthetic_oblique,
                )
            {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgba8(
                    color_value.r,
                    color_value.g,
                    color_value.b,
                    color_value.a,
                ));
                pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            pen_x += face.h_advance_unscaled(glyph_id) * factor;
        }
        baseline_y += line_step;
    }
}

fn outline_path(
    curves: &[OutlineCurve],
    origin_x: f32,
    baseline_y: f32,
    scale: f32,
    oblique: bool,
) -> Option<Path> {
    let shear = if oblique { 0.212_556_56 } else { 0.0 };
    let map = |point: ab_glyph::Point| {
        tiny_skia::Point::from_xy(
            origin_x + (point.x + shear * point.y) * scale,
            baseline_y - point.y * scale,
        )
    };
    let mut builder = PathBuilder::new();
    let mut last = None;
    for curve in curves {
        let (start, end) = match curve {
            OutlineCurve::Line(from, to)
            | OutlineCurve::Quad(from, _, to)
            | OutlineCurve::Cubic(from, _, _, to) => (*from, *to),
        };
        if last.is_none_or(|previous: ab_glyph::Point| {
            (previous.x - start.x).abs() > 0.01 || (previous.y - start.y).abs() > 0.01
        }) {
            let start = map(start);
            builder.move_to(start.x, start.y);
        }
        match curve {
            OutlineCurve::Line(_, to) => {
                let to = map(*to);
                builder.line_to(to.x, to.y);
            }
            OutlineCurve::Quad(_, control, to) => {
                let control = map(*control);
                let to = map(*to);
                builder.quad_to(control.x, control.y, to.x, to.y);
            }
            OutlineCurve::Cubic(_, control1, control2, to) => {
                let control1 = map(*control1);
                let control2 = map(*control2);
                let to = map(*to);
                builder.cubic_to(control1.x, control1.y, control2.x, control2.y, to.x, to.y);
            }
        }
        last = Some(end);
    }
    builder.finish()
}
