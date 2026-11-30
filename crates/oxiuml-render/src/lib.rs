//! UMLet-compatible drawing, fonts, measurement and export.
//!
//! Specification: `docs/design/05-architecture.md`.

#![forbid(unsafe_code)]

mod content;
mod display;
mod draw;
mod fonts;
mod measure;
mod metrics;

#[cfg(feature = "pdf")]
mod pdf;
#[cfg(feature = "svg")]
mod svg;

#[cfg(feature = "raster")]
mod raster;

pub use content::ContentRect;
pub use display::{
    DashPattern, DisplayList, LineCap, LineJoin, Paint, PathSegment, Point, Rect, Rgba, Shape,
    Stroke,
};
pub use draw::{Theme, draw, draw_layout};
pub use fonts::{FontLoadError, Fonts};
pub use measure::RenderMeasure;
pub use metrics::Metrics;

#[cfg(test)]
mod measure_tests;

/// Style and physical size for one text run, in document pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSpec {
    /// Font size in document pixels.
    pub size: f64,
    /// Use the bold face where available.
    pub bold: bool,
    /// Use the italic face or synthesize oblique for fallback glyphs.
    pub italic: bool,
}

impl FontSpec {
    /// Create a plain, non-bold, non-italic font style.
    pub const fn new(size: f64) -> Self {
        Self {
            size,
            bold: false,
            italic: false,
        }
    }
}

impl Default for FontSpec {
    fn default() -> Self {
        Self::new(14.0)
    }
}

#[cfg(feature = "raster")]
pub use raster::{RasterError, RasterImage, rasterize};

#[cfg(feature = "svg")]
pub use svg::export_svg;

#[cfg(feature = "pdf")]
pub use pdf::{PdfError, export_pdf};
