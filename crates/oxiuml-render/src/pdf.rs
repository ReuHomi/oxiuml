//! Vector PDF export with subsetted system fonts.

use std::{collections::HashMap, path::PathBuf, sync::Arc};

mod geometry;

use krilla::{
    Document,
    geom::{PathBuilder, Point as PdfPoint, Transform},
    page::PageSettings,
    text::{Font as PdfFont, TextDirection},
};
use thiserror::Error;

use crate::{ContentRect, DisplayList, FontSpec, Fonts, Metrics, Point, Rgba, Shape};

const EXPORT_PADDING: f64 = 20.0;
const POINTS_PER_PIXEL: f64 = 0.75;

/// A failure to export a display list as PDF.
#[derive(Debug, Error)]
pub enum PdfError {
    /// A display list with no vector shapes cannot be exported.
    #[error("cannot export an empty display list")]
    EmptyDisplayList,
    /// The content rectangle or scale is invalid or too large for PDF geometry.
    #[error("content rectangle and export scale must be finite, non-negative, and representable")]
    InvalidBounds,
    /// A stroke has an invalid width, miter limit, or dash pattern.
    #[error("stroke contains invalid width, miter limit, or dash values")]
    InvalidStroke,
    /// A system font file could not be read.
    #[error("unable to read font file {path}: {source}")]
    FontRead {
        /// The selected system font path.
        path: PathBuf,
        /// The file-system error.
        #[source]
        source: std::io::Error,
    },
    /// A selected system font file could not be parsed by krilla.
    #[error("unable to parse selected font file {0}")]
    InvalidFont(PathBuf),
    /// Krilla could not serialize the document or embed a font.
    #[error("PDF backend error: {0}")]
    Backend(#[from] krilla::error::KrillaError),
}

/// Export a display list as a white-backed vector PDF.
///
/// Page dimensions use 0.75 PDF points per document pixel. Thus the page is
/// `((content.width + 40) * scale * 0.75)` by
/// `((content.height + 40) * scale * 0.75)` points; the extra 40 px is the
/// standard 20 px border on every side. Krilla embeds and subsets used fonts.
///
/// # Errors
///
/// Returns [`PdfError`] for empty lists, invalid geometry, inaccessible or
/// invalid fonts, invalid stroke styles, or backend serialization failures.
pub fn export_pdf(
    list: &DisplayList,
    content: ContentRect,
    scale: f64,
    fonts: &Fonts,
) -> Result<Vec<u8>, PdfError> {
    if list.is_empty() {
        return Err(PdfError::EmptyDisplayList);
    }
    validate_content(content, scale)?;
    let factor = scale * POINTS_PER_PIXEL;
    let width = finite_f32((content.width + 2.0 * EXPORT_PADDING) * factor)?;
    let height = finite_f32((content.height + 2.0 * EXPORT_PADDING) * factor)?;
    let page_settings = PageSettings::from_wh(width, height).ok_or(PdfError::InvalidBounds)?;
    let transform = PdfTransform { content, factor };

    let mut document = Document::new();
    let mut page = document.start_page_with(page_settings);
    let mut surface = page.surface();
    let mut font_cache = HashMap::new();
    geometry::draw_white_background(&mut surface, width, height)?;
    for shape in list.shapes() {
        draw_shape(&mut surface, shape, transform, fonts, &mut font_cache)?;
    }
    surface.finish();
    page.finish();
    Ok(document.finish()?)
}

#[derive(Clone, Copy)]
pub(super) struct PdfTransform {
    pub(super) content: ContentRect,
    pub(super) factor: f64,
}

impl PdfTransform {
    fn x(self, value: f64) -> Result<f32, PdfError> {
        finite_f32((value - self.content.x + EXPORT_PADDING) * self.factor)
    }

    fn y(self, value: f64) -> Result<f32, PdfError> {
        finite_f32((value - self.content.y + EXPORT_PADDING) * self.factor)
    }

    fn point(self, point: Point) -> Result<PdfPoint, PdfError> {
        Ok(PdfPoint::from_xy(self.x(point.x)?, self.y(point.y)?))
    }
}

fn validate_content(content: ContentRect, scale: f64) -> Result<(), PdfError> {
    if !content.x.is_finite()
        || !content.y.is_finite()
        || !content.width.is_finite()
        || !content.height.is_finite()
        || content.width < 0.0
        || content.height < 0.0
        || !scale.is_finite()
        || scale <= 0.0
    {
        return Err(PdfError::InvalidBounds);
    }
    finite_f32((content.width + 2.0 * EXPORT_PADDING) * scale * POINTS_PER_PIXEL)?;
    finite_f32((content.height + 2.0 * EXPORT_PADDING) * scale * POINTS_PER_PIXEL)?;
    Ok(())
}

pub(super) fn finite_f32(value: f64) -> Result<f32, PdfError> {
    if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
        return Err(PdfError::InvalidBounds);
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the finite f64 value was range-checked for f32 above"
    )]
    Ok(value as f32)
}

fn draw_shape(
    surface: &mut krilla::surface::Surface<'_>,
    shape: &Shape,
    transform: PdfTransform,
    fonts: &Fonts,
    font_cache: &mut HashMap<PathBuf, PdfFont>,
) -> Result<(), PdfError> {
    match shape {
        Shape::Path {
            segments,
            closed,
            paint,
        } => {
            if let Some(path) = geometry::build_path(segments, *closed, transform)? {
                geometry::draw_painted_path(surface, &path, paint, transform.factor)?;
            }
        }
        Shape::Rect { rect, paint } => {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return Ok(());
            }
            let mut builder = PathBuilder::new();
            builder.move_to(transform.x(rect.x)?, transform.y(rect.y)?);
            builder.line_to(transform.x(rect.x + rect.width)?, transform.y(rect.y)?);
            builder.line_to(
                transform.x(rect.x + rect.width)?,
                transform.y(rect.y + rect.height)?,
            );
            builder.line_to(transform.x(rect.x)?, transform.y(rect.y + rect.height)?);
            builder.close();
            if let Some(path) = builder.finish() {
                geometry::draw_painted_path(surface, &path, paint, transform.factor)?;
            }
        }
        Shape::Ellipse { rect, paint } => {
            if let Some(path) = geometry::build_ellipse(*rect, transform)? {
                geometry::draw_painted_path(surface, &path, paint, transform.factor)?;
            }
        }
        Shape::Arc {
            rect,
            start_angle,
            sweep_angle,
            paint,
        } => {
            if let Some(path) = geometry::build_arc(*rect, *start_angle, *sweep_angle, transform)? {
                geometry::draw_painted_path(surface, &path, paint, transform.factor)?;
            }
        }
        Shape::TextRun {
            pos,
            text,
            font,
            color,
        } => {
            let mut context = PdfTextContext {
                transform,
                fonts,
                font_cache,
            };
            draw_text(surface, *pos, text, *font, *color, &mut context)?;
        }
    }
    Ok(())
}

struct PdfTextContext<'a> {
    transform: PdfTransform,
    fonts: &'a Fonts,
    font_cache: &'a mut HashMap<PathBuf, PdfFont>,
}

fn draw_text(
    surface: &mut krilla::surface::Surface<'_>,
    pos: Point,
    text: &str,
    spec: FontSpec,
    color: Rgba,
    context: &mut PdfTextContext<'_>,
) -> Result<(), PdfError> {
    let transform = context.transform;
    let fonts = context.fonts;
    if !spec.size.is_finite() || spec.size <= 0.0 {
        return Ok(());
    }
    let size = finite_f32(spec.size * transform.factor)?;
    let mut baseline = transform.y(pos.y)?;
    let start_x = transform.x(pos.x)?;
    let line_step = finite_f32(Metrics::new(fonts).line_height(spec) * transform.factor)?;
    surface.set_fill(Some(geometry::pdf_fill(color)));
    surface.set_stroke(None);
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        let groups = text_groups(line, spec, fonts);
        let mut x = f64::from(start_x);
        for group in groups {
            let pdf_font = load_font(&group.path, context.font_cache)?;
            let x_position = finite_f32(x)?;
            if group.synthetic_oblique {
                let shear = 0.212_556_56_f32;
                let italic_transform =
                    Transform::from_row(1.0, 0.0, shear, 1.0, -shear * baseline, 0.0);
                surface.push_transform(&italic_transform);
            }
            surface.draw_text(
                PdfPoint::from_xy(x_position, baseline),
                pdf_font,
                size,
                &group.text,
                false,
                TextDirection::Auto,
            );
            if group.synthetic_oblique {
                surface.pop();
            }
            x += Metrics::new(fonts).advance(&group.text, spec);
        }
        baseline += line_step;
    }
    Ok(())
}

struct TextGroup {
    path: PathBuf,
    synthetic_oblique: bool,
    text: String,
}

fn text_groups(text: &str, spec: FontSpec, fonts: &Fonts) -> Vec<TextGroup> {
    let mut groups: Vec<TextGroup> = Vec::new();
    for character in text.chars() {
        let (path, synthetic_oblique) = fonts.file_for_char(character, spec.bold, spec.italic);
        if let Some(last) = groups.last_mut()
            && last.path == path
            && last.synthetic_oblique == synthetic_oblique
        {
            last.text.push(character);
        } else {
            groups.push(TextGroup {
                path: path.to_owned(),
                synthetic_oblique,
                text: character.to_string(),
            });
        }
    }
    groups
}

fn load_font(path: &PathBuf, cache: &mut HashMap<PathBuf, PdfFont>) -> Result<PdfFont, PdfError> {
    if let Some(font) = cache.get(path) {
        return Ok(font.clone());
    }
    let bytes = std::fs::read(path).map_err(|source| PdfError::FontRead {
        path: path.clone(),
        source,
    })?;
    let font = PdfFont::new(Arc::new(bytes).into(), 0)
        .ok_or_else(|| PdfError::InvalidFont(path.clone()))?;
    cache.insert(path.clone(), font.clone());
    Ok(font)
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
