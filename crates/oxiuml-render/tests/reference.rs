//! Integration tests that compare `UMLet` fixture exports to source PNGs.
//!
//! The original reference images use the Windows fonts Arial and Malgun Gothic.
#![cfg(all(windows, feature = "raster"))]

use std::{error::Error, fmt::Write as _, fs, path::PathBuf};

#[path = "reference/compare.rs"]
mod reference_compare;

use image::RgbaImage;
use oxiuml_diagram::{
    Element, ElementKey, ElementKind,
    geom::{Doc, Rect as DiagramRect, RelPoint},
    panel::Panel,
};
use oxiuml_render::{ContentRect, Fonts, RenderMeasure, Theme, draw_layout, rasterize};
use quick_xml::{Reader, escape::unescape, events::Event};
use reference_compare::{compare, diff_image, text_regions};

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

#[test]
fn uxf_elements_render_against_all_original_pngs() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/ref");
    let output_dir = target_directory().join("render-diff");
    fs::create_dir_all(&output_dir)?;
    let fonts = Fonts::load().map_err(|error| format!("font load failed: {error}"))?;
    let measure = RenderMeasure::new(&fonts);
    let theme = Theme::light();
    let mut report = String::from(
        "fixture\timage\twithin-1px ink agreement\tsame-position ink agreement\texact RGB agreement\tmasked/checked\ttext bbox failures\n",
    );
    let mut failures = Vec::new();

    for name in FIXTURES {
        let uxf = fs::read_to_string(root.join(format!("{name}.uxf")))?;
        let diagram = parse_uxf(&uxf)?;
        let elements = make_elements(diagram)?;
        let list = draw_layout(&elements, &theme, &measure);
        let content = export_content(&elements);
        let actual = rasterize(&list, content, 1.0, &fonts)?;
        let actual_image =
            RgbaImage::from_raw(actual.width(), actual.height(), actual.pixels().to_vec())
                .ok_or("invalid raster pixel buffer")?;
        let expected_image = image::open(root.join(format!("{name}.png")))?.to_rgba8();
        let dimensions_match = (actual_image.width(), actual_image.height())
            == (expected_image.width(), expected_image.height());
        let text_masks = text_regions(&list, content, measure);
        let comparison = compare(
            &actual_image,
            &expected_image,
            &text_masks,
            &list,
            content,
            measure,
        );
        let diff = diff_image(&actual_image, &expected_image);
        actual_image.save(output_dir.join(format!("{name}-actual.png")))?;
        diff.save(output_dir.join(format!("{name}-diff.png")))?;
        writeln!(
            report,
            "{name}\t{}x{} / {}x{}\t{:.5}%\t{:.5}%\t{:.5}%\t{} / {}\t{}",
            actual_image.width(),
            actual_image.height(),
            expected_image.width(),
            expected_image.height(),
            comparison.agreement,
            comparison.position_agreement,
            comparison.exact_rgb_agreement,
            comparison.compared.0,
            comparison.compared.1,
            comparison.text_bbox_failures,
        )?;
        if !dimensions_match {
            failures.push(format!(
                "{name}: image size {:?} differs from {:?}",
                (actual_image.width(), actual_image.height()),
                (expected_image.width(), expected_image.height()),
            ));
        }
        if comparison.agreement < 99.5 {
            failures.push(format!(
                "{name}: within-1px ink agreement {:.5}% is below 99.5%",
                comparison.agreement
            ));
        }
        if comparison.text_bbox_failures > 0 {
            failures.push(format!(
                "{name}: {} text ink bounds differ by more than 1 px",
                comparison.text_bbox_failures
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
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        PathBuf::from,
    )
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
            Event::GeneralRef(reference) => {
                let name = reference.decode()?;
                let text = if let Some(character) = reference.resolve_char_ref()? {
                    character.to_string()
                } else {
                    quick_xml::escape::resolve_predefined_entity(&name)
                        .ok_or_else(|| format!("unknown UXF XML entity: {name}"))?
                        .to_owned()
                };
                if let (Some(element), Some("panel_attributes")) =
                    (current.as_mut(), stack.last().map(String::as_str))
                {
                    element.panel.push_str(&text);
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
                scaled_i32(value.as_deref().unwrap_or("0"), scale)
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
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[x, y]| RelPoint::new(x * scale, y * scale))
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
