//! Shared document-space content bounds for raster and vector exports.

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
