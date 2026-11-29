#![cfg(feature = "raster")]

//! Integration tests that compare UMLet fixture exports to source PNGs.

use std::{error::Error, fs, path::PathBuf};

use image::{Rgba, RgbaImage};
use oxiuml_diagram::{
    Element, ElementKey, ElementKind,
    geom::{Doc, Rect as DiagramRect, RelPoint},
    measure::{FontSpec as DiagramFontSpec, TextMeasure},
    panel::Panel,
};
use oxiuml_render::{
    ContentRect, DisplayList, Fonts, RenderMeasure, Shape, Theme, draw_layout, rasterize,
};
use quick_xml::{Reader, escape::unescape, events::Event};

const FIXTURES: [&str; 12] = [
    "01-class-basic",
    "02-class-relations",
    "03-class-duplicate",
    "04-class-extras",
    "05-class-namespace",
    "06-seq-basic",
    "07-seq-blocks",
    "10-class-lollipop",
    "11-class-inline-style",
    "class-all",
    "korean",
    "sequence-all",
];

#[derive(Debug, Default)]
struct RawElement {
    id: String,
    x: Option<String>,
    y: Option<String>,
    width: Option<String>,
    height: Option<String>,
    panel: String,
    points: String,
}

#[derive(Debug, Default)]
struct RawDiagram {
    zoom: Option<String>,
    elements: Vec<RawElement>,
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[test]
fn uxf_elements_render_against_all_original_pngs() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/ref");
    let output_dir = target_directory().join("render-diff");
    fs::create_dir_all(&output_dir)?;
    let fonts = Fonts::load().map_err(|error| format!("font load failed: {error}"))?;
    let measure = RenderMeasure::new(&fonts);
    let theme = Theme::light();
    let mut report =
        String::from("fixture\timage\tshape agreement\tmasked/checked\ttext bbox failures\n");
    let mut failures = Vec::new();

    for name in FIXTURES {
        let uxf = fs::read_to_string(root.join(format!("{name}.uxf")))?;
        let diagram = parse_uxf(&uxf)?;
        let elements = make_elements(diagram)?;
        if name == "01-class-basic" {
            for relation in elements
                .iter()
                .filter(|element| element.kind == ElementKind::Relation)
            {
                eprintln!(
                    "reference relation panel: {:?}; points: {:?}",
                    relation.panel, relation.points
                );
            }
        }
        let list = draw_layout(&elements, &theme, &measure);
        let content = export_content(&elements);
        let actual = rasterize(&list, content, 1.0, &fonts)?;
        let actual_image =
            RgbaImage::from_raw(actual.width(), actual.height(), actual.pixels().to_vec())
                .ok_or("invalid raster pixel buffer")?;
        let expected_image = image::open(root.join(format!("{name}.png")))?.to_rgba8();
        let dimensions_match = (actual_image.width(), actual_image.height())
            == (expected_image.width(), expected_image.height());
        let text_masks = text_regions(&list, content, &measure);
        let (agreement, compared, text_bbox_failures) = compare(
            &actual_image,
            &expected_image,
            &text_masks,
            &list,
            content,
            &measure,
        );
        let diff = diff_image(&actual_image, &expected_image);
        actual_image.save(output_dir.join(format!("{name}-actual.png")))?;
        diff.save(output_dir.join(format!("{name}-diff.png")))?;
        report.push_str(&format!(
            "{name}\t{}x{} / {}x{}\t{agreement:.5}%\t{} / {}\t{text_bbox_failures}\n",
            actual_image.width(),
            actual_image.height(),
            expected_image.width(),
            expected_image.height(),
            compared.0,
            compared.1,
        ));
        if !dimensions_match {
            failures.push(format!(
                "{name}: image size {:?} differs from {:?}",
                (actual_image.width(), actual_image.height()),
                (expected_image.width(), expected_image.height()),
            ));
        }
        if agreement < 99.5 {
            failures.push(format!(
                "{name}: shape agreement {agreement:.5}% is below 99.5%"
            ));
        }
        if text_bbox_failures > 0 {
            failures.push(format!(
                "{name}: {text_bbox_failures} text ink bounds differ by more than 1 px"
            ));
        }
    }

    fs::write(output_dir.join("scores.tsv"), report)?;
    assert!(
        failures.is_empty(),
        "reference rendering failures:\n{}",
        failures.join("\n")
    );
    Ok(())
}

fn target_directory() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"))
}

fn parse_uxf(input: &str) -> Result<RawDiagram, Box<dyn Error>> {
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(false);
    let mut diagram = RawDiagram::default();
    let mut stack = Vec::new();
    let mut current = None;
    loop {
        match reader.read_event()? {
            Event::Start(event) => {
                let name = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                if name == "element" {
                    current = Some(RawElement::default());
                } else {
                    stack.push(name);
                }
            }
            Event::End(event) => {
                let name = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                if name == "element" {
                    if let Some(element) = current.take() {
                        diagram.elements.push(element);
                    }
                } else {
                    stack.pop();
                }
            }
            Event::Text(event) => {
                let decoded = event.decode()?;
                let text = unescape(&decoded)?.into_owned();
                if let Some(field) = stack.last().map(String::as_str) {
                    if let Some(element) = current.as_mut() {
                        match field {
                            "id" => element.id.push_str(&text),
                            "x" => set_once(&mut element.x, &text),
                            "y" => set_once(&mut element.y, &text),
                            "w" => set_once(&mut element.width, &text),
                            "h" => set_once(&mut element.height, &text),
                            "panel_attributes" => element.panel.push_str(&text),
                            "additional_attributes" => element.points.push_str(&text),
                            _ => {}
                        }
                    } else if field == "zoom_level" {
                        diagram.zoom = Some(text);
                    }
                }
            }
            Event::CData(event) => {
                if let (Some(element), Some("panel_attributes")) =
                    (current.as_mut(), stack.last().map(String::as_str))
                {
                    element.panel.push_str(&event.decode()?);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(diagram)
}

fn set_once(slot: &mut Option<String>, value: &str) {
    slot.get_or_insert_with(String::new).push_str(value);
}

fn make_elements(diagram: RawDiagram) -> Result<Vec<Element>, Box<dyn Error>> {
    let zoom = diagram.zoom.as_deref().unwrap_or("10").parse::<f64>()?;
    if !zoom.is_finite() || zoom <= 0.0 {
        return Err("invalid UXF zoom_level".into());
    }
    let scale = 10.0 / zoom;
    diagram
        .elements
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let kind = match raw.id.trim() {
                "UMLClass" => ElementKind::Class,
                "UMLGeneric" => ElementKind::Generic,
                "UMLFrame" => ElementKind::Frame,
                "UMLNote" => ElementKind::Note,
                "Relation" => ElementKind::Relation,
                other => return Err(format!("unknown UMLet element id {other:?}").into()),
            };
            let coord = |value: Option<String>| -> Result<i32, Box<dyn Error>> {
                Ok(scaled_i32(value.as_deref().unwrap_or("0"), scale)?)
            };
            let x = coord(raw.x)?;
            let y = coord(raw.y)?;
            let width = coord(raw.width)?;
            let height = coord(raw.height)?;
            let points = parse_points(&raw.points, scale)?;
            let key = ElementKey::Manual(u64::try_from(index)?);
            Ok(Element {
                key,
                kind,
                bounds: DiagramRect::<Doc>::new(x, y, width, height),
                panel: Panel::parse_umlet(kind, &raw.panel),
                points,
            })
        })
        .collect()
}

fn scaled_i32(input: &str, scale: f64) -> Result<i32, Box<dyn Error>> {
    let value = input.trim().parse::<f64>()? * scale;
    if !value.is_finite()
        || value.round() < f64::from(i32::MIN)
        || value.round() > f64::from(i32::MAX)
    {
        return Err(format!("UXF coordinate out of range: {input:?}").into());
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the rounded coordinate was range-checked above"
    )]
    Ok(value.round() as i32)
}

fn parse_points(input: &str, scale: f64) -> Result<Vec<RelPoint>, Box<dyn Error>> {
    let values: Result<Vec<_>, _> = input
        .split(';')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::parse::<f64>)
        .collect();
    let values = values?;
    if !values.len().is_multiple_of(2) {
        return Err(format!("odd number of UXF relation coordinates: {input:?}").into());
    }
    Ok(values
        .chunks_exact(2)
        .map(|pair| RelPoint::new(pair[0] * scale, pair[1] * scale))
        .collect())
}

fn export_content(elements: &[Element]) -> ContentRect {
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = 0.0_f64;
    let mut bottom = 0.0_f64;
    for element in elements {
        let origin = element.bounds.origin;
        let size = element.bounds.size;
        let x = f64::from(origin.x);
        let y = f64::from(origin.y);
        let x2 = x + f64::from(size.width);
        let y2 = y + f64::from(size.height);
        left = left.min(x - 20.0);
        top = top.min(y - 20.0);
        right = right.max(x2 + 20.0);
        bottom = bottom.max(y2 + 20.0);
    }
    let right = right.max(0.0);
    let bottom = bottom.max(0.0);
    ContentRect::new(
        left + 20.0,
        top + 20.0,
        (right - left - 40.0).max(0.0),
        (bottom - top - 40.0).max(0.0),
    )
}

fn text_regions(
    list: &DisplayList,
    content: ContentRect,
    measure: &RenderMeasure<'_>,
) -> Vec<Bounds> {
    list.shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::TextRun {
                pos, text, font, ..
            } => {
                let diagram_font = DiagramFontSpec {
                    size: oxiuml_diagram::panel::FontSize::new(font.size).unwrap_or_default(),
                    bold: font.bold,
                    italic: font.italic,
                };
                let width = measure.visible_advance(text, diagram_font);
                let height = measure.ink_height("Hy", diagram_font);
                Some(Bounds {
                    left: pixel(pos.x - content.x + 20.0 - 3.0),
                    top: pixel(pos.y - content.y + 20.0 - height - 3.0),
                    right: pixel(pos.x - content.x + 20.0 + width + 3.0),
                    bottom: pixel(pos.y - content.y + 20.0 + 3.0),
                })
            }
            _ => None,
        })
        .collect()
}

fn compare(
    actual: &RgbaImage,
    expected: &RgbaImage,
    masks: &[Bounds],
    list: &DisplayList,
    content: ContentRect,
    measure: &RenderMeasure<'_>,
) -> (f64, (u64, u64), usize) {
    let width = actual.width().min(expected.width());
    let height = actual.height().min(expected.height());
    let mut matching = 0_u64;
    let mut compared = 0_u64;
    for y in 0..height {
        for x in 0..width {
            if masks.iter().any(|mask| contains(*mask, x, y)) {
                continue;
            }
            compared += 1;
            let a = actual.get_pixel(x, y).0;
            let b = expected.get_pixel(x, y).0;
            if a[..3] == b[..3] {
                matching += 1;
            }
        }
    }
    let agreement = if compared == 0 {
        100.0
    } else {
        (matching as f64 / compared as f64) * 100.0
    };
    let bbox_failures = text_bbox_failures(actual, expected, list, content, measure);
    (agreement, (matching, compared), bbox_failures)
}

fn text_bbox_failures(
    actual: &RgbaImage,
    expected: &RgbaImage,
    list: &DisplayList,
    content: ContentRect,
    measure: &RenderMeasure<'_>,
) -> usize {
    list.shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::TextRun {
                pos, text, font, ..
            } if !text.trim().is_empty() => {
                let diagram_font = DiagramFontSpec {
                    size: oxiuml_diagram::panel::FontSize::new(font.size).unwrap_or_default(),
                    bold: font.bold,
                    italic: font.italic,
                };
                let width = measure.visible_advance(text, diagram_font);
                let height = measure.ink_height("Hy", diagram_font);
                let region = Bounds {
                    left: pixel(pos.x - content.x + 20.0 - 4.0),
                    top: pixel(pos.y - content.y + 20.0 - height - 4.0),
                    right: pixel(pos.x - content.x + 20.0 + width + 4.0),
                    bottom: pixel(pos.y - content.y + 20.0 + 4.0),
                };
                let actual_box = ink_bounds(actual, region);
                let expected_box = ink_bounds(expected, region);
                let failed = !bbox_within(actual_box, expected_box, 1);
                if failed {
                    eprintln!("text {text:?} at {pos:?}: actual {actual_box:?}, reference {expected_box:?}");
                }
                Some(failed)
            }
            _ => None,
        })
        .filter(|failed| *failed)
        .count()
}

fn ink_bounds(image: &RgbaImage, region: Bounds) -> Option<Bounds> {
    let mut bounds = None;
    for y in region.top.max(0)..region.bottom.min(image.height() as i32) {
        for x in region.left.max(0)..region.right.min(image.width() as i32) {
            let pixel = image.get_pixel(x as u32, y as u32).0;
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
    let (x, y) = (x as i32, y as i32);
    x >= bounds.left && x < bounds.right && y >= bounds.top && y < bounds.bottom
}

fn pixel(value: f64) -> i32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "image regions are integer pixel indices"
    )]
    {
        value.floor() as i32
    }
}

fn diff_image(actual: &RgbaImage, expected: &RgbaImage) -> RgbaImage {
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
        let delta = a[..3]
            .iter()
            .zip(&b[..3])
            .map(|(left, right)| left.abs_diff(*right))
            .max()
            .unwrap_or(0);
        if delta == 0 {
            Rgba([255, 255, 255, 255])
        } else {
            Rgba([255, 255 - delta, 255 - delta, 255])
        }
    })
}
