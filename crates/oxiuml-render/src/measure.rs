//! Adapter from loaded renderer fonts to diagram layout measurements.

use oxiuml_diagram::{TextMeasure, measure::FontSpec as DiagramFontSpec};

use crate::{FontSpec, Fonts, Metrics};

/// Real-font measurements shared by diagram layout and element drawing.
#[derive(Debug, Clone, Copy)]
pub struct RenderMeasure<'a> {
    metrics: Metrics<'a>,
}

impl<'a> RenderMeasure<'a> {
    /// Create a text-measure adapter over loaded platform fonts.
    pub const fn new(fonts: &'a Fonts) -> Self {
        Self {
            metrics: Metrics::new(fonts),
        }
    }

    /// Borrow the lower-level renderer metrics.
    pub const fn metrics(&self) -> &Metrics<'a> {
        &self.metrics
    }
}

impl TextMeasure for RenderMeasure<'_> {
    fn advance(&self, text: &str, font: DiagramFontSpec) -> f64 {
        self.metrics.advance(text, font_spec(font))
    }

    fn visible_advance(&self, text: &str, font: DiagramFontSpec) -> f64 {
        self.metrics.visible_advance(text, font_spec(font))
    }

    fn line_height(&self, font: DiagramFontSpec) -> f64 {
        self.metrics.line_height(font_spec(font))
    }

    fn ink_height(&self, text: &str, font: DiagramFontSpec) -> f64 {
        self.metrics.ink_height(text, font_spec(font))
    }
}

fn font_spec(font: DiagramFontSpec) -> FontSpec {
    FontSpec {
        size: font.size.get(),
        bold: font.bold,
        italic: font.italic,
    }
}
