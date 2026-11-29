//! Check the original Windows reference captures against freshly parsed layouts.
#![cfg(windows)]

use std::{fs, path::Path};

use oxiuml_diagram::{
    Element, ElementKind, TextMeasure,
    geom::{Doc, Grid, Rect, RelPoint},
    layout,
    measure::FontSpec,
    panel::FontSize,
};
use oxiuml_render::{Fonts, RenderMeasure, Shape, Theme, draw};
use oxiuml_syntax::parse;
use quick_xml::{Reader, escape::unescape, events::Event};

#[derive(Default)]
struct Reference {
    kind: String,
    panel: String,
    bounds: Rect<Doc>,
    points: Vec<RelPoint>,
}

fn read_reference(xml: &str) -> Vec<Reference> {
    let mut reader = Reader::from_str(xml);
    let mut elements = Vec::new();
    let mut element = Reference::default();
    loop {
        match reader.read_event().unwrap() {
            Event::Start(tag) => {
                let name = tag.name();
                let key = name.as_ref();
                if !matches!(
                    key,
                    b"id"
                        | b"x"
                        | b"y"
                        | b"w"
                        | b"h"
                        | b"panel_attributes"
                        | b"additional_attributes"
                        | b"zoom_level"
                ) {
                    continue;
                }
                let raw = reader.read_text(name).unwrap();
                let value = unescape(&raw).unwrap();
                match key {
                    b"id" => element.kind = value.into_owned(),
                    b"x" => element.bounds.origin.x = value.parse().unwrap(),
                    b"y" => element.bounds.origin.y = value.parse().unwrap(),
                    b"w" => element.bounds.size.width = value.parse().unwrap(),
                    b"h" => element.bounds.size.height = value.parse().unwrap(),
                    b"panel_attributes" => element.panel = value.replace("\r\n", "\n"),
                    b"additional_attributes" => {
                        let scalar: Vec<_> = value
                            .split(';')
                            .map(|s| s.parse::<f64>().unwrap())
                            .collect();
                        assert_eq!(scalar.len() % 2, 0);
                        element.points = scalar
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|p| RelPoint::new(p[0], p[1]))
                            .collect();
                    }
                    b"zoom_level" => assert_eq!(value, "10"),
                    _ => unreachable!(),
                }
            }
            Event::End(tag) if tag.name().as_ref() == b"element" => {
                elements.push(std::mem::take(&mut element));
            }
            Event::Eof => return elements,
            _ => {}
        }
    }
}

fn label(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Class => "UMLClass",
        ElementKind::Generic => "UMLGeneric",
        ElementKind::Frame => "UMLFrame",
        ElementKind::Note => "UMLNote",
        ElementKind::Relation => "Relation",
    }
}

#[allow(clippy::cast_possible_truncation)]
fn java_round(n: f64) -> i32 {
    (n + 0.5).floor() as i32
}

// RefCapture saves after Swing recomputes relation component bounds. Converter
// bounds are checked separately by the Java geometry ports. Apply the UI's
// save projection (02-rendering §3.4) without changing the converter output.
#[allow(
    clippy::many_single_char_names,
    reason = "same symbols as the geometry spec"
)]
fn saved_geometry(e: &Element, measure: RenderMeasure<'_>) -> (Rect<Doc>, Vec<RelPoint>) {
    if e.kind != ElementKind::Relation {
        return (e.bounds, e.points.clone());
    }
    let (x, y) = (f64::from(e.bounds.origin.x), f64::from(e.bounds.origin.y));
    let points: Vec<_> = e
        .points
        .iter()
        .map(|p| RelPoint::new(p.x + x, p.y + y))
        .collect();
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for p in &points {
        let (x, y) = (java_round(p.x), java_round(p.y));
        l = l.min(x - 10);
        r = r.max(x + 10);
        t = t.min(y - 10);
        b = b.max(y + 10);
    }
    let g = Grid::DOCUMENT;
    let mut labels: Option<(i32, i32, i32, i32)> = None;
    for shape in draw(e, &Theme::light(), &measure).shapes() {
        if let Shape::TextRun {
            pos, text, font, ..
        } = shape
        {
            let font = FontSpec {
                size: FontSize::new(font.size).unwrap(),
                bold: font.bold,
                italic: font.italic,
            };
            let height = measure.render_ink_height(font);
            let width = measure.visible_advance(text, font);
            let (x, y) = (java_round(pos.x), java_round(pos.y - height));
            let (right, bottom) = (x + java_round(width), y + java_round(height));
            labels = Some(labels.map_or((x, y, right, bottom), |(l, t, r, b)| {
                (l.min(x), t.min(y), r.max(right), b.max(bottom))
            }));
        }
    }
    if let Some((x, y, right, bottom)) = labels {
        l = l.min(g.floor(x));
        t = t.min(g.floor(y));
        r = r.max(g.ceil(right));
        b = b.max(g.ceil(bottom));
    }
    let bounds = Rect::new(
        g.floor(l),
        g.floor(t),
        g.ceil(r - l) + 10,
        g.ceil(b - t) + 10,
    );
    let local = points
        .into_iter()
        .map(|p| {
            RelPoint::new(
                p.x - f64::from(bounds.origin.x),
                p.y - f64::from(bounds.origin.y),
            )
        })
        .collect();
    (bounds, local)
}

#[test]
fn windows_reference_layouts_match() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fonts = Fonts::load().expect("original Windows font families");
    let measure = RenderMeasure::new(&fonts);
    let mut checked = 0;
    let mut differences = Vec::new();
    let mut fixtures: Vec<_> = fs::read_dir(root.join("docs/design/ref"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| path.extension().is_some_and(|s| s == "uxf"))
        .collect();
    fixtures.sort();
    for path in fixtures {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let source = [
            "_ref/easy-uml/docs/contracts/examples",
            "tools/refcapture/extra",
        ]
        .iter()
        .map(|dir| root.join(dir).join(format!("{stem}.mmd")))
        .find(|p| p.is_file());
        let Some(source) = source else {
            continue;
        };
        let parsed = parse(&fs::read_to_string(source).unwrap());
        let directives = oxiuml_sync::read(&parsed);
        let actual = layout(
            parsed
                .diagram
                .as_ref()
                .unwrap_or_else(|err| panic!("{stem}: {err:?}")),
            &directives,
            None,
            &measure,
        );
        let expected = read_reference(&fs::read_to_string(&path).unwrap());
        if actual.elements().len() != expected.len() {
            differences.push(format!(
                "{stem}: count {} != {}",
                actual.elements().len(),
                expected.len()
            ));
        }
        for (e, model) in actual.elements().iter().zip(expected) {
            let (bounds, points) = saved_geometry(e, measure);
            let panel = e.panel.to_umlet(e.kind);
            if label(e.kind) != model.kind
                || bounds != model.bounds
                || points != model.points
                || panel != model.panel
            {
                differences.push(format!("{stem} {:?}:\n kind {} / {}\n bounds {:?} / {:?}\n points {:?} / {:?}\n panel {:?} / {:?}", e.key, label(e.kind), model.kind, bounds, model.bounds, points, model.points, panel, model.panel));
            }
            checked += 1;
        }
    }
    assert!(checked >= 119, "only {checked} reference elements");
    assert!(
        differences.is_empty(),
        "{} of {checked} reference comparisons differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

#[test]
fn original_real_font_measurer_is_plausible() {
    // BoxSizerTest.fontMeasurerGivesPlausibleSizes
    let fonts = Fonts::load().unwrap();
    let m = RenderMeasure::new(&fonts);
    let font = FontSpec::default();
    assert!((10.0..25.0).contains(&m.layout_line_height(font)));
    assert!(
        m.layout_advance("Animal", FontSpec { bold: true, ..font })
            > m.layout_advance("Animal", font)
    );
    assert!(m.layout_advance("", font).abs() < f64::EPSILON);
}
