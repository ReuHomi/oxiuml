use oxiuml_sync::{Directives, Target};

use crate::{
    Element, ElementKey, ElementKind, Layout,
    geom::{Doc, Rect, RelPoint, Size},
    measure::{FontSpec, TextMeasure},
    panel::{Color, FontSize, Panel},
};

use super::LayoutWarning;

pub(super) const MAX_SIDE: i32 = 10_000;

pub(super) fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[allow(clippy::cast_possible_truncation)] // Rust's float-to-int cast saturates.
pub(super) fn integer(value: f64) -> i32 {
    value as i32
}

#[allow(clippy::cast_precision_loss)] // The source length is bounded well below 2^53.
pub(super) fn count(value: usize) -> f64 {
    value as f64
}

pub(super) fn ceil(value: f64, step: i32) -> i32 {
    integer((value / f64::from(step) - 1e-9).ceil()).saturating_mul(step)
}

pub(super) fn right(rect: Rect<Doc>) -> i32 {
    rect.origin.x.saturating_add(rect.size.width)
}

pub(super) fn bottom(rect: Rect<Doc>) -> i32 {
    rect.origin.y.saturating_add(rect.size.height)
}

pub(super) fn capped(size: Size<Doc>, key: &ElementKey, result: &mut Layout) -> Size<Doc> {
    if size.width > MAX_SIDE || size.height > MAX_SIDE {
        let warning = LayoutWarning::SizeCapped(key.clone());
        if !result.warnings.contains(&warning) {
            result.warnings.push(warning);
        }
    }
    Size::new(size.width.min(MAX_SIDE), size.height.min(MAX_SIDE))
}

pub(super) fn font(directives: &Directives, target: &Target) -> Option<FontSize> {
    directives
        .font
        .get(target)
        .and_then(|font| FontSize::new(f64::from(font.0.clamp(1, 5000))))
}

pub(super) fn style(panel: &mut Panel, directives: &Directives, target: &Target) {
    if let Some(style) = directives.style.get(target) {
        if let Some(color) = style
            .fill
            .as_ref()
            .and_then(|c| Color::from_umlet(c.as_str()))
        {
            panel.bg = Some(color);
        }
        if let Some(color) = style
            .stroke
            .as_ref()
            .and_then(|c| Color::from_umlet(c.as_str()))
        {
            panel.fg = Some(color);
        }
    }
}

pub(super) fn text_width(text: &str, measure: &impl TextMeasure) -> f64 {
    text.split('\n')
        .map(|line| {
            measure.layout_advance(line.strip_suffix('\r').unwrap_or(line), FontSpec::default())
        })
        .fold(0.0, f64::max)
}

pub(super) fn element(
    key: ElementKey,
    kind: ElementKind,
    bounds: Rect<Doc>,
    panel: Panel,
) -> Element {
    Element {
        key,
        kind,
        bounds,
        panel,
        points: Vec::new(),
    }
}

pub(super) fn relation(
    key: ElementKey,
    bounds: Rect<Doc>,
    panel: Panel,
    points: impl IntoIterator<Item = RelPoint>,
) -> Element {
    Element {
        key,
        kind: ElementKind::Relation,
        bounds,
        panel,
        points: points.into_iter().collect(),
    }
}
