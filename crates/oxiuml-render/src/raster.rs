//! Antialiased PNG/JPG rasterization with tiny-skia.

mod geometry;
mod text;

use std::path::Path;

use image::{ImageFormat, RgbImage};
use thiserror::Error;
use tiny_skia::{Color, Pixmap, Rect as SkiaRect};

use crate::{DisplayList, Fonts, Point, Shape};

const EXPORT_PADDING: f64 = 20.0;

#[allow(
    clippy::cast_possible_truncation,
    reason = "tiny-skia uses f32 geometry"
)]
pub(super) fn f32_from_f64(value: f64) -> f32 {
    value as f32
}

/// The content bounds to export, before the standard 20 px border.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentRect {
    /// Left edge in document coordinates.
    pub x: f64,
    /// Top edge in document coordinates.
    pub y: f64,
    /// Content width in document coordinates.
    pub width: f64,
    /// Content height in document coordinates.
    pub height: f64,
}

impl ContentRect {
    /// Create content bounds from an origin and size.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// A rendering or image-export failure.
#[derive(Debug, Error)]
pub enum RasterError {
    /// A display list with no vector shapes cannot be exported.
    #[error("cannot export an empty display list")]
    EmptyDisplayList,
    /// The content rectangle or scale is invalid.
    #[error("content rectangle and export scale must be finite and non-negative")]
    InvalidBounds,
    /// A dash pattern cannot be represented by tiny-skia.
    #[error("dash pattern must contain positive finite intervals and a finite phase")]
    InvalidDashPattern,
    /// The requested bitmap is too large or allocation failed.
    #[error("unable to allocate raster surface")]
    Allocation,
    /// PNG/JPG encoding failed.
    #[error("image encoding failed: {0}")]
    Image(#[from] image::ImageError),
}

/// An opaque white-backed raster image.
#[derive(Debug, Clone)]
pub struct RasterImage {
    pixmap: Pixmap,
}

impl RasterImage {
    /// Bitmap width in pixels.
    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    /// Bitmap height in pixels.
    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// Borrow the premultiplied RGBA pixel data.
    pub fn pixels(&self) -> &[u8] {
        self.pixmap.data()
    }

    /// Encode the image as RGB PNG.
    ///
    /// # Errors
    ///
    /// Returns [`RasterError::Image`] if encoding or writing fails.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), RasterError> {
        self.write_image(path, ImageFormat::Png)
    }

    /// Encode the image as RGB JPEG.
    ///
    /// # Errors
    ///
    /// Returns [`RasterError::Image`] if encoding or writing fails.
    pub fn write_jpg(&self, path: impl AsRef<Path>) -> Result<(), RasterError> {
        self.write_image(path, ImageFormat::Jpeg)
    }

    fn write_image(&self, path: impl AsRef<Path>, format: ImageFormat) -> Result<(), RasterError> {
        let capacity = usize::try_from(self.width())
            .ok()
            .and_then(|width| {
                let height = usize::try_from(self.height()).ok()?;
                width.checked_mul(height)
            })
            .and_then(|pixels| pixels.checked_mul(3))
            .ok_or(RasterError::Allocation)?;
        let mut rgb = Vec::with_capacity(capacity);
        for pixel in self.pixmap.data().as_chunks::<4>().0 {
            rgb.extend_from_slice(&pixel[..3]);
        }
        let image =
            RgbImage::from_raw(self.width(), self.height(), rgb).ok_or(RasterError::Allocation)?;
        image.save_with_format(path, format)?;
        Ok(())
    }
}

/// Rasterize a display list with a 20 px white border and source-over alpha.
///
/// Shape coordinates use the `Java2D` `+0.5` convention. Text anchors do not.
///
/// # Errors
///
/// Returns [`RasterError`] for invalid bounds, invalid dash patterns, empty
/// lists, or image allocation failures.
pub fn rasterize(
    display_list: &DisplayList,
    content: ContentRect,
    scale: f64,
    fonts: &Fonts,
) -> Result<RasterImage, RasterError> {
    if display_list.is_empty() {
        return Err(RasterError::EmptyDisplayList);
    }
    if !content.x.is_finite()
        || !content.y.is_finite()
        || !content.width.is_finite()
        || !content.height.is_finite()
        || content.width < 0.0
        || content.height < 0.0
        || !scale.is_finite()
        || scale <= 0.0
        || scale > f64::from(f32::MAX)
    {
        return Err(RasterError::InvalidBounds);
    }

    let width = dimension((content.width + 2.0 * EXPORT_PADDING) * scale)?;
    let height = dimension((content.height + 2.0 * EXPORT_PADDING) * scale)?;
    let mut pixmap = Pixmap::new(width, height).ok_or(RasterError::Allocation)?;
    pixmap.fill(Color::WHITE);
    let transform = RasterTransform {
        content,
        scale: f32_from_f64(scale),
    };

    for shape in display_list.shapes() {
        draw_shape(&mut pixmap, shape, transform, fonts)?;
    }
    Ok(RasterImage { pixmap })
}

#[derive(Clone, Copy)]
pub(super) struct RasterTransform {
    pub(super) content: ContentRect,
    pub(super) scale: f32,
}

impl RasterTransform {
    pub(super) fn shape_point(self, point: Point) -> tiny_skia::Point {
        tiny_skia::Point::from_xy(
            f32_from_f64((point.x + 0.5 - self.content.x + EXPORT_PADDING) * f64::from(self.scale)),
            f32_from_f64((point.y + 0.5 - self.content.y + EXPORT_PADDING) * f64::from(self.scale)),
        )
    }

    pub(super) fn text_point(self, point: Point) -> tiny_skia::Point {
        tiny_skia::Point::from_xy(
            f32_from_f64((point.x - self.content.x + EXPORT_PADDING) * f64::from(self.scale)),
            f32_from_f64((point.y - self.content.y + EXPORT_PADDING) * f64::from(self.scale)),
        )
    }

    pub(super) fn shape_rect(self, rect: crate::Rect) -> Option<SkiaRect> {
        let top_left = self.shape_point(Point::new(rect.x, rect.y));
        SkiaRect::from_xywh(
            top_left.x,
            top_left.y,
            f32_from_f64(rect.width * f64::from(self.scale)),
            f32_from_f64(rect.height * f64::from(self.scale)),
        )
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the dimension is checked against the u32 range before conversion"
)]
fn dimension(value: f64) -> Result<u32, RasterError> {
    if !value.is_finite() || value.ceil() > f64::from(u32::MAX) {
        return Err(RasterError::InvalidBounds);
    }
    Ok(value.ceil().max(1.0) as u32)
}

fn draw_shape(
    pixmap: &mut Pixmap,
    shape: &Shape,
    transform: RasterTransform,
    fonts: &Fonts,
) -> Result<(), RasterError> {
    geometry::draw_shape(pixmap, shape, transform, fonts)
}

#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
