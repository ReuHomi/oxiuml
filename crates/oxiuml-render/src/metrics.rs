//! Unhinted font measurements used by diagram layout and drawing.

use ab_glyph::{Font, OutlineCurve, ScaleFont};

use crate::{FontSpec, Fonts};

/// Measurements backed by a loaded [`Fonts`] set.
#[derive(Debug, Clone, Copy)]
pub struct Metrics<'a> {
    fonts: &'a Fonts,
}

impl<'a> Metrics<'a> {
    /// Create a metrics view over loaded operating-system fonts.
    pub const fn new(fonts: &'a Fonts) -> Self {
        Self { fonts }
    }

    /// Return the unhinted advance of all characters in `text`.
    ///
    /// The measurement sums glyph advances in font units and does not apply
    /// kerning, matching the original Java `TextLayout` fractional metrics.
    pub fn advance(&self, text: &str, font: FontSpec) -> f64 {
        self.measure_advance(text, font)
    }

    /// Return the advance after removing trailing Unicode whitespace.
    pub fn visible_advance(&self, text: &str, font: FontSpec) -> f64 {
        self.measure_advance(text.trim_end_matches(char::is_whitespace), font)
    }

    /// Return the ascent of the primary font at this size.
    pub fn ascent(&self, font: FontSpec) -> f64 {
        let size = valid_size(font.size);
        if self.fonts.has_windows_reference_fonts() {
            // Java's Windows logical SansSerif composite line metrics from P0.
            size * 2229.0 / 2048.0
        } else {
            let selected = self.fonts.primary(font.bold, font.italic);
            f64::from(selected.font.as_scaled(f32_from_f64(size)).ascent())
        }
    }

    /// Return the positive descent below the baseline.
    pub fn descent(&self, font: FontSpec) -> f64 {
        let size = valid_size(font.size);
        if self.fonts.has_windows_reference_fonts() {
            size * 495.0 / 2048.0
        } else {
            let selected = self.fonts.primary(font.bold, font.italic);
            f64::from(-selected.font.as_scaled(f32_from_f64(size)).descent())
        }
    }

    /// Return ascent plus descent, excluding any font leading.
    pub fn line_height(&self, font: FontSpec) -> f64 {
        self.ascent(font) + self.descent(font)
    }

    /// Return the glyph ink bounds height for `text`, excluding leading.
    ///
    /// Empty strings and strings containing only whitespace have zero ink
    /// height. A typical UML line-height probe is `ink_height("Hy", font)`.
    pub fn ink_height(&self, text: &str, font: FontSpec) -> f64 {
        let size = f32_from_f64(valid_size(font.size));
        if size == 0.0 {
            return 0.0;
        }

        let mut top_y = f32::NEG_INFINITY;
        let mut bottom_y = f32::INFINITY;
        for character in text.chars() {
            if character == '\n' || character == '\r' {
                continue;
            }
            let selected = self.fonts.for_char(character, font.bold, font.italic);
            let face = selected.font;
            let Some(units_per_em) = face.units_per_em() else {
                continue;
            };
            if let Some(outline) = face.outline(face.glyph_id(character)) {
                let Some((glyph_top, glyph_bottom)) = curve_y_bounds(&outline.curves) else {
                    continue;
                };
                let factor = size / units_per_em;
                top_y = top_y.max(pixel_round(glyph_top * factor));
                bottom_y = bottom_y.min(pixel_round(glyph_bottom * factor));
            }
        }
        if top_y.is_finite() && bottom_y.is_finite() {
            f64::from(top_y - bottom_y)
        } else {
            0.0
        }
    }

    fn measure_advance(self, text: &str, font: FontSpec) -> f64 {
        let size = f32_from_f64(valid_size(font.size));
        if size == 0.0 {
            return 0.0;
        }
        let mut total = 0.0_f32;
        for character in text.chars() {
            if character == '\n' || character == '\r' {
                continue;
            }
            let selected = self.fonts.for_char(character, font.bold, font.italic);
            let face = selected.font;
            let glyph = face.glyph_id(character);
            total += face.h_advance_unscaled(glyph) * (size / face.units_per_em().unwrap_or(1.0));
        }
        f64::from(total)
    }
}

fn curve_y_bounds(curves: &[OutlineCurve]) -> Option<(f32, f32)> {
    let (mut top, mut bottom) = (f32::NEG_INFINITY, f32::INFINITY);
    for curve in curves {
        match curve {
            OutlineCurve::Line(from, to) => {
                include_y(from.y, &mut top, &mut bottom);
                include_y(to.y, &mut top, &mut bottom);
            }
            OutlineCurve::Quad(from, control, to) => {
                let (y0, y1, y2) = (from.y, control.y, to.y);
                include_y(y0, &mut top, &mut bottom);
                include_y(y2, &mut top, &mut bottom);
                let denominator = y0 - 2.0 * y1 + y2;
                if denominator.abs() > f32::EPSILON {
                    let t = (y0 - y1) / denominator;
                    if (0.0..1.0).contains(&t) {
                        include_y(quad_value(y0, y1, y2, t), &mut top, &mut bottom);
                    }
                }
            }
            OutlineCurve::Cubic(from, c1, c2, to) => {
                let (y0, y1, y2, y3) = (from.y, c1.y, c2.y, to.y);
                include_y(y0, &mut top, &mut bottom);
                include_y(y3, &mut top, &mut bottom);
                let (a, b, c) = (
                    -y0 + 3.0 * y1 - 3.0 * y2 + y3,
                    2.0 * (y0 - 2.0 * y1 + y2),
                    y1 - y0,
                );
                if a.abs() <= f32::EPSILON {
                    if b.abs() > f32::EPSILON {
                        include_cubic_root(-c / b, (y0, y1, y2, y3), &mut top, &mut bottom);
                    }
                } else {
                    let discriminant = b * b - 4.0 * a * c;
                    if discriminant >= 0.0 {
                        let root = discriminant.sqrt();
                        include_cubic_root(
                            (-b - root) / (2.0 * a),
                            (y0, y1, y2, y3),
                            &mut top,
                            &mut bottom,
                        );
                        include_cubic_root(
                            (-b + root) / (2.0 * a),
                            (y0, y1, y2, y3),
                            &mut top,
                            &mut bottom,
                        );
                    }
                }
            }
        }
    }
    (top.is_finite() && bottom.is_finite()).then_some((top, bottom))
}

fn include_cubic_root(t: f32, points: (f32, f32, f32, f32), top: &mut f32, bottom: &mut f32) {
    if (0.0..1.0).contains(&t) {
        let (y0, y1, y2, y3) = points;
        let one_minus_t = 1.0 - t;
        let value = one_minus_t.powi(3) * y0
            + 3.0 * one_minus_t.powi(2) * t * y1
            + 3.0 * one_minus_t * t.powi(2) * y2
            + t.powi(3) * y3;
        include_y(value, top, bottom);
    }
}

fn quad_value(y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    (1.0 - t).powi(2) * y0 + 2.0 * (1.0 - t) * t * y1 + t.powi(2) * y2
}

fn include_y(value: f32, top: &mut f32, bottom: &mut f32) {
    *top = top.max(value);
    *bottom = bottom.min(value);
}

fn pixel_round(value: f32) -> f32 {
    (value * 64.0).round() / 64.0
}

fn valid_size(size: f64) -> f64 {
    if size.is_finite() && size > 0.0 && size <= f64::from(f32::MAX) {
        size
    } else {
        0.0
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "ab_glyph exposes pixel scales as f32"
)]
fn f32_from_f64(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // Empty and blank text has a width of exactly zero.
mod tests {
    use super::*;

    #[test]
    fn visible_width_ignores_trailing_whitespace_only() {
        let fonts = Fonts::load().expect("system fonts are installed for this test");
        let metrics = Metrics::new(&fonts);
        let spec = FontSpec::default();
        assert!(metrics.visible_advance("word  \t", spec) < metrics.advance("word  \t", spec));
        assert_eq!(metrics.visible_advance("   ", spec), 0.0);
    }

    #[test]
    fn empty_text_has_no_advance_or_ink() {
        let fonts = Fonts::load().expect("system fonts are installed for this test");
        let metrics = Metrics::new(&fonts);
        let spec = FontSpec::default();
        assert_eq!(metrics.advance("", spec), 0.0);
        assert_eq!(metrics.ink_height("", spec), 0.0);
    }
}
