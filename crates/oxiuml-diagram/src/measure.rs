//! Font-independent measurement interface shared by layout and rendering.

use crate::panel::FontSize;

/// Diagram font size and whole-line styles that can affect measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontSpec {
    /// Size in document pixels at 100% zoom.
    pub size: FontSize,
    /// Whether to use bold metrics.
    pub bold: bool,
    /// Whether to use italic metrics.
    pub italic: bool,
}

/// Text metrics in document pixels. Implementations own font selection and shaping.
///
/// Layout uses full advance and ascent plus descent at size 14, then scales
/// the result. Drawing uses visible advance and ink height at the actual size.
pub trait TextMeasure {
    /// Full styled advance, including trailing spaces; zero for empty text.
    fn advance(&self, text: &str, font: FontSpec) -> f64;

    /// Styled advance excluding trailing whitespace; zero for empty text.
    fn visible_advance(&self, text: &str, font: FontSpec) -> f64;

    /// Ascent plus descent, excluding leading, for text such as `Hy`.
    fn line_height(&self, font: FontSpec) -> f64;

    /// Height of the visible ink bounds at the requested size, not line height.
    fn ink_height(&self, text: &str, font: FontSpec) -> f64;

    /// Generator width: full advance at size 14 multiplied by `size / 14`.
    fn layout_advance(&self, text: &str, font: FontSpec) -> f64 {
        self.advance(
            text,
            FontSpec {
                size: FontSize::DEFAULT,
                ..font
            },
        ) * font.size.scale()
    }

    /// Generator advance of a stereotype with generated guillemets.
    fn layout_stereotype_advance(&self, label: &str, font: FontSpec) -> f64 {
        self.layout_advance(&format!("«{label}»"), font)
    }

    /// Generator line height: plain ascent plus descent at size 14, scaled.
    fn layout_line_height(&self, font: FontSpec) -> f64 {
        self.line_height(FontSpec::default()) * font.size.scale()
    }

    /// Renderer reference ink height: measure plain `Hy` at the actual size.
    fn render_ink_height(&self, font: FontSpec) -> f64 {
        self.ink_height(
            "Hy",
            FontSpec {
                size: font.size,
                ..FontSpec::default()
            },
        )
    }
}

/// Original test metrics: 10 px per UTF-16 code unit and 20 px per line at size 14.
#[derive(Clone, Copy, Debug, Default)]
pub struct FixedMeasure;

impl TextMeasure for FixedMeasure {
    #[allow(clippy::cast_precision_loss)] // Font metrics are already floating point.
    fn advance(&self, text: &str, font: FontSpec) -> f64 {
        text.encode_utf16().count() as f64 * 10.0 * font.size.scale()
    }

    fn layout_stereotype_advance(&self, label: &str, font: FontSpec) -> f64 {
        self.layout_advance(&format!("<<{label}>>"), font)
    }

    fn visible_advance(&self, text: &str, font: FontSpec) -> f64 {
        self.advance(text.trim_end(), font)
    }

    fn line_height(&self, font: FontSpec) -> f64 {
        20.0 * font.size.scale()
    }

    fn ink_height(&self, text: &str, font: FontSpec) -> f64 {
        if text.trim().is_empty() {
            0.0
        } else {
            self.line_height(font)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_scales_base_metrics_and_keeps_trailing_advance() {
        let font = FontSpec {
            size: FontSize::new(21.0).unwrap(),
            bold: true,
            italic: true,
        };
        assert!((FixedMeasure.layout_advance("한  ", font) - 45.0).abs() < f64::EPSILON);
        assert!((FixedMeasure.visible_advance("한  ", font) - 15.0).abs() < f64::EPSILON);
        assert!((FixedMeasure.layout_line_height(font) - 30.0).abs() < f64::EPSILON);
        assert!((FixedMeasure.render_ink_height(font) - 30.0).abs() < f64::EPSILON);
    }
}
