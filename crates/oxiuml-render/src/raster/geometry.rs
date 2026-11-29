//! Vector geometry conversion and painting for raster output.

use tiny_skia::{
    Color, FillRule, LineCap as SkiaLineCap, LineJoin as SkiaLineJoin, Paint as SkiaPaint, Path,
    PathBuilder, Pixmap, Stroke as SkiaStroke, StrokeDash, Transform,
};

use crate::{
    DashPattern, Fonts, LineCap, LineJoin, Paint, PathSegment, Point, RasterError, Rgba, Shape,
    Stroke,
};

use super::{RasterTransform, f32_from_f64};

use super::text;

pub(super) fn draw_shape(
    pixmap: &mut Pixmap,
    shape: &Shape,
    transform: RasterTransform,
    fonts: &Fonts,
) -> Result<(), RasterError> {
    match shape {
        Shape::Path {
            segments,
            closed,
            paint,
        } => {
            let Some(path) = build_path(segments, *closed, transform) else {
                return Ok(());
            };
            paint_path(
                pixmap,
                &path,
                paint,
                transform.scale,
                Some((segments, *closed, transform)),
            )?;
        }
        Shape::Rect { rect, paint } => {
            if let Some(rect) = transform.shape_rect(*rect) {
                let mut builder = PathBuilder::new();
                builder.push_rect(rect);
                if let Some(path) = builder.finish() {
                    paint_path(pixmap, &path, paint, transform.scale, None)?;
                }
            }
        }
        Shape::Ellipse { rect, paint } => {
            if let Some(rect) = transform.shape_rect(*rect) {
                let mut builder = PathBuilder::new();
                builder.push_oval(rect);
                if let Some(path) = builder.finish() {
                    paint_path(pixmap, &path, paint, transform.scale, None)?;
                }
            }
        }
        Shape::Arc {
            rect,
            start_angle,
            sweep_angle,
            paint,
        } => {
            if let Some(path) = build_arc(*rect, *start_angle, *sweep_angle, transform) {
                paint_path(pixmap, &path, paint, transform.scale, None)?;
            }
        }
        Shape::TextRun {
            pos,
            text: value,
            font,
            color: text_color,
        } => {
            text::draw_text(pixmap, *pos, value, *font, *text_color, transform, fonts);
        }
    }
    Ok(())
}

fn paint_path(
    pixmap: &mut Pixmap,
    path: &Path,
    paint: &Paint,
    scale: f32,
    segmented: Option<(&[PathSegment], bool, RasterTransform)>,
) -> Result<(), RasterError> {
    if let Some(fill) = paint.fill {
        let mut fill_paint = SkiaPaint::default();
        fill_paint.set_color(color(fill));
        pixmap.fill_path(
            path,
            &fill_paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some(stroke) = paint.stroke.as_ref().filter(|stroke| stroke.width > 0.0) {
        let mut stroke_paint = SkiaPaint::default();
        stroke_paint.set_color(color(stroke.color));
        let skia_stroke = make_stroke(stroke, scale)?;
        if let Some((segments, closed, transform)) = segmented.filter(|_| stroke.dash.is_some()) {
            for path in segment_paths(segments, closed, transform) {
                pixmap.stroke_path(
                    &path,
                    &stroke_paint,
                    &skia_stroke,
                    Transform::identity(),
                    None,
                );
            }
        } else {
            pixmap.stroke_path(
                path,
                &stroke_paint,
                &skia_stroke,
                Transform::identity(),
                None,
            );
        }
    }
    Ok(())
}

fn make_stroke(stroke: &Stroke, scale: f32) -> Result<SkiaStroke, RasterError> {
    if !stroke.width.is_finite() || !stroke.miter.is_finite() || !scale.is_finite() {
        return Err(RasterError::InvalidBounds);
    }
    let dash = stroke
        .dash
        .as_ref()
        .map(|dash| make_dash(dash, scale))
        .transpose()?;
    Ok(SkiaStroke {
        width: (f32_from_f64(stroke.width) * scale).max(0.0),
        miter_limit: f32_from_f64(stroke.miter).max(1.0),
        line_cap: match stroke.cap {
            LineCap::Butt => SkiaLineCap::Butt,
            LineCap::Square => SkiaLineCap::Square,
            LineCap::Round => SkiaLineCap::Round,
        },
        line_join: match stroke.join {
            LineJoin::Miter => SkiaLineJoin::Miter,
            LineJoin::Bevel => SkiaLineJoin::Bevel,
            LineJoin::Round => SkiaLineJoin::Round,
        },
        dash,
    })
}

fn make_dash(dash: &DashPattern, scale: f32) -> Result<StrokeDash, RasterError> {
    if !dash.phase.is_finite()
        || dash.intervals.len() < 2
        || dash
            .intervals
            .iter()
            .any(|length| !length.is_finite() || *length <= 0.0)
    {
        return Err(RasterError::InvalidDashPattern);
    }
    let mut intervals: Vec<f32> = dash
        .intervals
        .iter()
        .map(|length| f32_from_f64(*length) * scale)
        .collect();
    if intervals.iter().any(|length| !length.is_finite()) {
        return Err(RasterError::InvalidDashPattern);
    }
    if !intervals.len().is_multiple_of(2) {
        intervals.extend_from_within(..);
    }
    StrokeDash::new(intervals, f32_from_f64(dash.phase) * scale)
        .ok_or(RasterError::InvalidDashPattern)
}

fn segment_paths(segments: &[PathSegment], closed: bool, transform: RasterTransform) -> Vec<Path> {
    let mut paths = Vec::new();
    let mut current = None;
    let mut first = None;
    for segment in segments {
        match *segment {
            PathSegment::MoveTo(point) => {
                current = Some(transform.shape_point(point));
                first = current;
            }
            PathSegment::LineTo(to) => {
                let to = transform.shape_point(to);
                if let Some(from) = current
                    && let Some(path) = line_path(from, to)
                {
                    paths.push(path);
                }
                current = Some(to);
            }
            PathSegment::QuadTo { control, to } => {
                let control = transform.shape_point(control);
                let to = transform.shape_point(to);
                if let Some(from) = current {
                    let mut builder = PathBuilder::new();
                    builder.move_to(from.x, from.y);
                    builder.quad_to(control.x, control.y, to.x, to.y);
                    if let Some(path) = builder.finish() {
                        paths.push(path);
                    }
                }
                current = Some(to);
            }
            PathSegment::CubicTo {
                control1,
                control2,
                to,
            } => {
                let control1 = transform.shape_point(control1);
                let control2 = transform.shape_point(control2);
                let to = transform.shape_point(to);
                if let Some(from) = current {
                    let mut builder = PathBuilder::new();
                    builder.move_to(from.x, from.y);
                    builder.cubic_to(control1.x, control1.y, control2.x, control2.y, to.x, to.y);
                    if let Some(path) = builder.finish() {
                        paths.push(path);
                    }
                }
                current = Some(to);
            }
        }
    }
    if closed
        && let (Some(from), Some(to)) = (current, first)
        && let Some(path) = line_path(from, to)
    {
        paths.push(path);
    }
    paths
}

fn line_path(from: tiny_skia::Point, to: tiny_skia::Point) -> Option<Path> {
    let mut builder = PathBuilder::new();
    builder.move_to(from.x, from.y);
    builder.line_to(to.x, to.y);
    builder.finish()
}

fn build_path(segments: &[PathSegment], closed: bool, transform: RasterTransform) -> Option<Path> {
    let mut builder = PathBuilder::new();
    for segment in segments {
        match *segment {
            PathSegment::MoveTo(point) => {
                let point = transform.shape_point(point);
                builder.move_to(point.x, point.y);
            }
            PathSegment::LineTo(point) => {
                let point = transform.shape_point(point);
                builder.line_to(point.x, point.y);
            }
            PathSegment::QuadTo { control, to } => {
                let control = transform.shape_point(control);
                let to = transform.shape_point(to);
                builder.quad_to(control.x, control.y, to.x, to.y);
            }
            PathSegment::CubicTo {
                control1,
                control2,
                to,
            } => {
                let control1 = transform.shape_point(control1);
                let control2 = transform.shape_point(control2);
                let to = transform.shape_point(to);
                builder.cubic_to(control1.x, control1.y, control2.x, control2.y, to.x, to.y);
            }
        }
    }
    if closed {
        builder.close();
    }
    builder.finish()
}

fn build_arc(
    rect: crate::Rect,
    start: f64,
    sweep: f64,
    transform: RasterTransform,
) -> Option<Path> {
    if !start.is_finite() || !sweep.is_finite() || sweep == 0.0 {
        return None;
    }
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let rx = rect.width / 2.0;
    let ry = rect.height / 2.0;
    let count = (sweep.abs() / 90.0).ceil().max(1.0);
    if !count.is_finite() || count > 4096.0 {
        return None;
    }
    let delta = sweep.to_radians() / count;
    let mut builder = PathBuilder::new();
    let mut angle = start.to_radians();
    let first = transform.shape_point(Point::new(cx + rx * angle.cos(), cy + ry * angle.sin()));
    builder.move_to(first.x, first.y);
    let mut segment = 0.0;
    while segment < count {
        let next = angle + delta;
        let factor = (4.0 / 3.0) * (delta / 4.0).tan();
        let p0 = Point::new(cx + rx * angle.cos(), cy + ry * angle.sin());
        let p3 = Point::new(cx + rx * next.cos(), cy + ry * next.sin());
        let p1 = Point::new(
            p0.x - factor * rx * angle.sin(),
            p0.y + factor * ry * angle.cos(),
        );
        let p2 = Point::new(
            p3.x + factor * rx * next.sin(),
            p3.y - factor * ry * next.cos(),
        );
        let p1 = transform.shape_point(p1);
        let p2 = transform.shape_point(p2);
        let p3 = transform.shape_point(p3);
        builder.cubic_to(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
        angle = next;
        segment += 1.0;
    }
    builder.finish()
}

fn color(rgba: Rgba) -> Color {
    Color::from_rgba8(rgba.r, rgba.g, rgba.b, rgba.a)
}
