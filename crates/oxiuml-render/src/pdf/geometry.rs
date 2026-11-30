//! PDF path construction and paint-style conversion.

use krilla::{
    geom::{Path, PathBuilder},
    num::NormalizedF32,
    paint::{Fill, FillRule, Stroke as PdfStroke, StrokeDash},
};

use crate::{Paint, PathSegment, Point, Rgba};

use super::{PdfError, PdfTransform, finite_f32};

pub(super) fn draw_white_background(
    surface: &mut krilla::surface::Surface<'_>,
    width: f32,
    height: f32,
) -> Result<(), PdfError> {
    let mut builder = PathBuilder::new();
    builder.move_to(0.0, 0.0);
    builder.line_to(width, 0.0);
    builder.line_to(width, height);
    builder.line_to(0.0, height);
    builder.close();
    let path = builder.finish().ok_or(PdfError::InvalidBounds)?;
    surface.set_fill(Some(Fill {
        paint: krilla::color::rgb::Color::new(255, 255, 255).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }));
    surface.set_stroke(None);
    surface.draw_path(&path);
    Ok(())
}

pub(super) fn build_path(
    segments: &[PathSegment],
    closed: bool,
    transform: PdfTransform,
) -> Result<Option<Path>, PdfError> {
    let mut builder = PathBuilder::new();
    for segment in segments {
        match *segment {
            PathSegment::MoveTo(point) => {
                let point = transform.point(point)?;
                builder.move_to(point.x, point.y);
            }
            PathSegment::LineTo(point) => {
                let point = transform.point(point)?;
                builder.line_to(point.x, point.y);
            }
            PathSegment::QuadTo { control, to } => {
                let control = transform.point(control)?;
                let to = transform.point(to)?;
                builder.quad_to(control.x, control.y, to.x, to.y);
            }
            PathSegment::CubicTo {
                control1,
                control2,
                to,
            } => {
                let control1 = transform.point(control1)?;
                let control2 = transform.point(control2)?;
                let to = transform.point(to)?;
                builder.cubic_to(control1.x, control1.y, control2.x, control2.y, to.x, to.y);
            }
        }
    }
    if closed {
        builder.close();
    }
    Ok(builder.finish())
}

pub(super) fn build_ellipse(
    rect: crate::Rect,
    transform: PdfTransform,
) -> Result<Option<Path>, PdfError> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Ok(None);
    }
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let rx = rect.width / 2.0;
    let ry = rect.height / 2.0;
    let k = 0.552_284_749_830_793_6;
    let mut builder = PathBuilder::new();
    let point = |x, y| transform.point(Point::new(x, y));
    let start = point(cx + rx, cy)?;
    builder.move_to(start.x, start.y);
    let c1 = point(cx + rx, cy + k * ry)?;
    let c2 = point(cx + k * rx, cy + ry)?;
    let end = point(cx, cy + ry)?;
    builder.cubic_to(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    let c1 = point(cx - k * rx, cy + ry)?;
    let c2 = point(cx - rx, cy + k * ry)?;
    let end = point(cx - rx, cy)?;
    builder.cubic_to(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    let c1 = point(cx - rx, cy - k * ry)?;
    let c2 = point(cx - k * rx, cy - ry)?;
    let end = point(cx, cy - ry)?;
    builder.cubic_to(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    let c1 = point(cx + k * rx, cy - ry)?;
    let c2 = point(cx + rx, cy - k * ry)?;
    let end = point(cx + rx, cy)?;
    builder.cubic_to(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    builder.close();
    Ok(builder.finish())
}

pub(super) fn build_arc(
    rect: crate::Rect,
    start: f64,
    sweep: f64,
    transform: PdfTransform,
) -> Result<Option<Path>, PdfError> {
    if !start.is_finite() || !sweep.is_finite() || sweep == 0.0 {
        return Ok(None);
    }
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Ok(None);
    }
    let count = (sweep.abs() / 90.0).ceil().max(1.0);
    if !count.is_finite() || count > 4096.0 {
        return Ok(None);
    }
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let rx = rect.width / 2.0;
    let ry = rect.height / 2.0;
    let delta = sweep.to_radians() / count;
    let point_at = |angle: f64| Point::new(cx + rx * angle.cos(), cy + ry * angle.sin());
    let first = transform.point(point_at(start.to_radians()))?;
    let mut builder = PathBuilder::new();
    builder.move_to(first.x, first.y);
    let mut index = 0.0;
    while index < count {
        let angle0 = start.to_radians() + delta * index;
        let angle1 = angle0 + delta;
        let factor = (4.0 / 3.0) * (delta / 4.0).tan();
        let p0 = point_at(angle0);
        let p3 = point_at(angle1);
        let p1 = Point::new(
            p0.x - factor * rx * angle0.sin(),
            p0.y + factor * ry * angle0.cos(),
        );
        let p2 = Point::new(
            p3.x + factor * rx * angle1.sin(),
            p3.y - factor * ry * angle1.cos(),
        );
        let p1 = transform.point(p1)?;
        let p2 = transform.point(p2)?;
        let p3 = transform.point(p3)?;
        builder.cubic_to(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
        index += 1.0;
    }
    Ok(builder.finish())
}

pub(super) fn draw_painted_path(
    surface: &mut krilla::surface::Surface<'_>,
    path: &Path,
    paint: &Paint,
    factor: f64,
) -> Result<(), PdfError> {
    surface.set_fill(paint.fill.map(pdf_fill));
    surface.set_stroke(
        paint
            .stroke
            .as_ref()
            .filter(|stroke| stroke.width > 0.0)
            .map(|stroke| pdf_stroke(stroke, factor))
            .transpose()?,
    );
    surface.draw_path(path);
    Ok(())
}

pub(super) fn pdf_fill(color: Rgba) -> Fill {
    Fill {
        paint: krilla::color::rgb::Color::new(color.r, color.g, color.b).into(),
        opacity: opacity(color.a),
        rule: FillRule::NonZero,
    }
}

fn pdf_stroke(stroke: &crate::Stroke, factor: f64) -> Result<PdfStroke, PdfError> {
    if !stroke.width.is_finite() || stroke.width < 0.0 || !stroke.miter.is_finite() {
        return Err(PdfError::InvalidStroke);
    }
    let dash = stroke
        .dash
        .as_ref()
        .map(|dash| {
            if !dash.phase.is_finite()
                || dash.intervals.len() < 2
                || dash
                    .intervals
                    .iter()
                    .any(|interval| !interval.is_finite() || *interval <= 0.0)
            {
                return Err(PdfError::InvalidStroke);
            }
            Ok(StrokeDash {
                array: dash
                    .intervals
                    .iter()
                    .map(|interval| finite_f32(interval * factor))
                    .collect::<Result<_, _>>()?,
                offset: finite_f32(dash.phase * factor)?,
            })
        })
        .transpose()?;
    Ok(PdfStroke {
        paint: krilla::color::rgb::Color::new(stroke.color.r, stroke.color.g, stroke.color.b)
            .into(),
        width: finite_f32(stroke.width * factor)?,
        miter_limit: finite_f32(stroke.miter.max(1.0))?,
        line_cap: match stroke.cap {
            crate::LineCap::Butt => krilla::paint::LineCap::Butt,
            crate::LineCap::Square => krilla::paint::LineCap::Square,
            crate::LineCap::Round => krilla::paint::LineCap::Round,
        },
        line_join: match stroke.join {
            crate::LineJoin::Miter => krilla::paint::LineJoin::Miter,
            crate::LineJoin::Bevel => krilla::paint::LineJoin::Bevel,
            crate::LineJoin::Round => krilla::paint::LineJoin::Round,
        },
        opacity: opacity(stroke.color.a),
        dash,
    })
}

fn opacity(alpha: u8) -> NormalizedF32 {
    let value = f32::from(alpha) / 255.0;
    match NormalizedF32::new(value) {
        Some(opacity) => opacity,
        None => NormalizedF32::ZERO,
    }
}
