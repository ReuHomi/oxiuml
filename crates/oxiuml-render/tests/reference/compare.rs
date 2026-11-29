//! Pixel and text-bound comparison helpers for the renderer fixtures.

use image::{Rgba, RgbaImage};
use oxiuml_diagram::measure::{FontSpec as DiagramFontSpec, TextMeasure};
use oxiuml_render::{ContentRect, DisplayList, FontSpec as RenderFontSpec, RenderMeasure, Shape};

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[derive(Debug)]
pub(super) struct Comparison {
    pub(super) agreement: f64,
    pub(super) exact_rgb_agreement: f64,
    pub(super) position_agreement: f64,
    pub(super) compared: (u64, u64),
    pub(super) text_bbox_failures: usize,
}

pub(super) fn text_regions(
    list: &DisplayList,
    content: ContentRect,
    measure: RenderMeasure<'_>,
) -> Vec<Bounds> {
    list.shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::TextRun {
                pos, text, font, ..
            } => Some(text_bounds(*pos, text, *font, content, measure, 2.0)),
            _ => None,
        })
        .collect()
}

pub(super) fn compare(
    actual: &RgbaImage,
    expected: &RgbaImage,
    masks: &[Bounds],
    list: &DisplayList,
    content: ContentRect,
    measure: RenderMeasure<'_>,
) -> Comparison {
    let width = actual.width().min(expected.width());
    let height = actual.height().min(expected.height());
    let (mut exact, mut same_position_ink, mut within_one_pixel, mut compared) =
        (0_u64, 0_u64, 0_u64, 0_u64);
    for y in 0..height {
        for x in 0..width {
            if masks.iter().any(|mask| contains(*mask, x, y)) {
                continue;
            }
            compared += 1;
            let a = actual.get_pixel(x, y).0;
            let b = expected.get_pixel(x, y).0;
            if a[..3] == b[..3] {
                exact += 1;
            }
            let a_ink = a[..3].iter().any(|channel| *channel != 255);
            let b_ink = b[..3].iter().any(|channel| *channel != 255);
            if a_ink == b_ink {
                same_position_ink += 1;
                within_one_pixel += 1;
            } else if (a_ink && ink_within_one(expected, x, y))
                || (b_ink && ink_within_one(actual, x, y))
            {
                within_one_pixel += 1;
            }
        }
    }
    let exact_rgb_agreement = percentage(exact, compared);
    let position_agreement = percentage(same_position_ink, compared);
    let agreement = percentage(within_one_pixel, compared);
    let bbox_failures = text_bbox_failures(actual, expected, list, content, measure);
    Comparison {
        agreement,
        exact_rgb_agreement,
        position_agreement,
        compared: (within_one_pixel, compared),
        text_bbox_failures: bbox_failures,
    }
}

fn percentage(matching: u64, compared: u64) -> f64 {
    if compared == 0 {
        100.0
    } else {
        #[allow(
            clippy::cast_precision_loss,
            reason = "image pixel counts are far below f64's exact integer range"
        )]
        {
            (matching as f64 / compared as f64) * 100.0
        }
    }
}

fn ink_within_one(image: &RgbaImage, x: u32, y: u32) -> bool {
    if image.width() == 0 || image.height() == 0 {
        return false;
    }
    let left = x.saturating_sub(1);
    let top = y.saturating_sub(1);
    let right = x.saturating_add(1).min(image.width() - 1);
    let bottom = y.saturating_add(1).min(image.height() - 1);
    (top..=bottom).any(|row| {
        (left..=right).any(|column| {
            image.get_pixel(column, row).0[..3]
                .iter()
                .any(|channel| *channel != 255)
        })
    })
}

fn text_bbox_failures(
    actual: &RgbaImage,
    expected: &RgbaImage,
    list: &DisplayList,
    content: ContentRect,
    measure: RenderMeasure<'_>,
) -> usize {
    list.shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::TextRun {
                pos, text, font, ..
            } if !text.trim().is_empty() => {
                let region = text_bounds(*pos, text, *font, content, measure, 2.0);
                let actual_box = ink_bounds(actual, region);
                let expected_box = ink_bounds(expected, region);
                let failed = !bbox_within(actual_box, expected_box, 1);
                Some(failed)
            }
            _ => None,
        })
        .filter(|failed| *failed)
        .count()
}

fn text_bounds(
    pos: oxiuml_render::Point,
    text: &str,
    font: oxiuml_render::FontSpec,
    content: ContentRect,
    measure: RenderMeasure<'_>,
    margin: f64,
) -> Bounds {
    let diagram_font = DiagramFontSpec {
        size: oxiuml_diagram::panel::FontSize::new(font.size).unwrap_or_default(),
        bold: font.bold,
        italic: font.italic,
    };
    let render_font = RenderFontSpec {
        size: font.size,
        bold: font.bold,
        italic: font.italic,
    };
    let width = text
        .lines()
        .map(|line| measure.visible_advance(line, diagram_font))
        .fold(0.0_f64, f64::max);
    let ascent = measure.metrics().ascent(render_font);
    let descent = measure.metrics().descent(render_font);
    let left = pos.x - content.x + 20.0;
    let baseline = pos.y - content.y + 20.0;
    Bounds {
        left: pixel(left - margin),
        top: pixel(baseline - ascent - margin),
        right: pixel_ceil(left + width + margin),
        bottom: pixel_ceil(baseline + descent + margin),
    }
}

fn ink_bounds(image: &RgbaImage, region: Bounds) -> Option<Bounds> {
    let mut bounds = None;
    let image_height = i32::try_from(image.height()).unwrap_or(i32::MAX);
    let image_width = i32::try_from(image.width()).unwrap_or(i32::MAX);
    for y in region.top.max(0)..region.bottom.min(image_height) {
        for x in region.left.max(0)..region.right.min(image_width) {
            let (Ok(pixel_x), Ok(pixel_y)) = (u32::try_from(x), u32::try_from(y)) else {
                continue;
            };
            let pixel = image.get_pixel(pixel_x, pixel_y).0;
            if pixel[..3].iter().any(|channel| *channel < 245) {
                bounds = Some(bounds.map_or(
                    Bounds {
                        left: x,
                        top: y,
                        right: x + 1,
                        bottom: y + 1,
                    },
                    |mut found: Bounds| {
                        found.left = found.left.min(x);
                        found.top = found.top.min(y);
                        found.right = found.right.max(x + 1);
                        found.bottom = found.bottom.max(y + 1);
                        found
                    },
                ));
            }
        }
    }
    bounds
}

fn bbox_within(left: Option<Bounds>, right: Option<Bounds>, tolerance: i32) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            (left.left - right.left).abs() <= tolerance
                && (left.top - right.top).abs() <= tolerance
                && (left.right - right.right).abs() <= tolerance
                && (left.bottom - right.bottom).abs() <= tolerance
        }
        _ => false,
    }
}

fn contains(bounds: Bounds, x: u32, y: u32) -> bool {
    let (Ok(x), Ok(y)) = (i32::try_from(x), i32::try_from(y)) else {
        return false;
    };
    x >= bounds.left && x < bounds.right && y >= bounds.top && y < bounds.bottom
}

fn pixel(value: f64) -> i32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "image region coordinates are checked pixel indices"
    )]
    {
        value.floor() as i32
    }
}

fn pixel_ceil(value: f64) -> i32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "image region coordinates are checked pixel indices"
    )]
    {
        value.ceil() as i32
    }
}

pub(super) fn diff_image(actual: &RgbaImage, expected: &RgbaImage) -> RgbaImage {
    let width = actual.width().max(expected.width());
    let height = actual.height().max(expected.height());
    RgbaImage::from_fn(width, height, |x, y| {
        if x >= actual.width()
            || y >= actual.height()
            || x >= expected.width()
            || y >= expected.height()
        {
            return Rgba([255, 0, 255, 255]);
        }
        let a = actual.get_pixel(x, y).0;
        let b = expected.get_pixel(x, y).0;
        if a[..3] == b[..3] {
            return Rgba([255, 255, 255, 255]);
        }
        let a_ink = a[..3].iter().any(|channel| *channel != 255);
        let b_ink = b[..3].iter().any(|channel| *channel != 255);
        if a_ink == b_ink {
            Rgba([255, 190, 0, 255])
        } else {
            Rgba([255, 0, 0, 255])
        }
    })
}
