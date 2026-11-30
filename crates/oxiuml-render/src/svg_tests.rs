use quick_xml::{Reader, escape::unescape, events::Event};

use crate::{
    ContentRect, DisplayList, FontSpec, LineCap, LineJoin, Paint, PathSegment, Point, Rect, Rgba,
    Shape, Stroke,
};

use super::export_svg;

fn stroke() -> Stroke {
    Stroke {
        color: Rgba::with_alpha(10, 20, 30, 128),
        width: 2.0,
        dash: Some(crate::DashPattern::new(vec![4.0, 2.0])),
        cap: LineCap::Round,
        join: LineJoin::Bevel,
        miter: 4.0,
    }
}

#[test]
fn reference_display_list_svg_is_well_formed_with_expected_shapes() {
    let paint = Paint {
        stroke: Some(stroke()),
        fill: Some(Rgba::with_alpha(200, 100, 50, 96)),
    };
    let mut list = DisplayList::new();
    list.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(0.0, 0.0)),
            PathSegment::QuadTo {
                control: Point::new(5.0, 10.0),
                to: Point::new(10.0, 0.0),
            },
        ],
        closed: false,
        paint: paint.clone(),
    });
    list.push(Shape::Rect {
        rect: Rect::new(2.0, 3.0, 20.0, 10.0),
        paint: paint.clone(),
    });
    list.push(Shape::Ellipse {
        rect: Rect::new(4.0, 6.0, 12.0, 8.0),
        paint: paint.clone(),
    });
    list.push(Shape::Arc {
        rect: Rect::new(0.0, 0.0, 20.0, 10.0),
        start_angle: 0.0,
        sweep_angle: 270.0,
        paint: Paint {
            stroke: Some(stroke()),
            fill: None,
        },
    });
    list.push(Shape::TextRun {
        pos: Point::new(5.0, 15.0),
        text: "UML frame 한글".to_owned(),
        font: FontSpec {
            size: 14.0,
            bold: true,
            italic: true,
        },
        color: Rgba::rgb(0, 0, 0),
    });

    let svg = export_svg(&list, ContentRect::new(0.0, 0.0, 40.0, 30.0), 2.0);
    let counts = count_svg_elements(&svg);
    assert_eq!(counts, (2, 1, 2, 1));
    assert!(svg.contains("stroke-dasharray=\"8 4\""));
    assert!(svg.contains("stroke-linecap=\"round\""));
    assert!(svg.contains("font-weight=\"bold\" font-style=\"italic\""));
    assert!(svg.contains("font-size=\"28\""));
    assert!(svg.contains("fill-opacity=\""));
}

#[test]
fn actual_sequence_reference_layout_svg_has_expected_element_counts() {
    use oxiuml_diagram::{
        Element, ElementKey, ElementKind,
        geom::{Doc, Rect as DiagramRect},
        panel::{Color, Line, Panel},
    };

    use crate::{Fonts, RenderMeasure, Theme, draw_layout};

    let frame = Element {
        key: ElementKey::Manual(1),
        kind: ElementKind::Frame,
        bounds: DiagramRect::<Doc>::new(0, 0, 180, 100),
        panel: Panel {
            lines: vec![Line::plain("loop [매 초]")],
            layer: -1,
            ..Panel::default()
        },
        points: Vec::new(),
    };
    let lifeline = Element {
        key: ElementKey::Manual(2),
        kind: ElementKind::Generic,
        bounds: DiagramRect::<Doc>::new(50, 0, 20, 100),
        panel: Panel {
            layer: 0,
            bg: Some(Color::Rgb {
                r: 224,
                g: 224,
                b: 224,
            }),
            ..Panel::default()
        },
        points: Vec::new(),
    };
    let fonts = Fonts::load().expect("system fonts are installed for SVG tests");
    let measure = RenderMeasure::new(&fonts);
    let list = draw_layout(&[frame, lifeline], &Theme::light(), &measure);
    let svg = export_svg(&list, ContentRect::new(0.0, 0.0, 180.0, 100.0), 1.0);

    assert_eq!(count_svg_elements(&svg), (2, 0, 1, 1));
    assert!(svg.contains("loop [매 초]"));
}

fn count_svg_elements(svg: &str) -> (usize, usize, usize, usize) {
    let mut reader = Reader::from_str(svg);
    let mut counts = (0, 0, 0, 0);
    loop {
        match reader.read_event().expect("valid SVG XML") {
            Event::Start(event) | Event::Empty(event) => match event.name().as_ref() {
                b"rect" => counts.0 += 1,
                b"ellipse" => counts.1 += 1,
                b"path" => counts.2 += 1,
                b"text" => counts.3 += 1,
                _ => {}
            },
            Event::Eof => return counts,
            _ => {}
        }
    }
}

#[test]
fn text_escapes_xml_metacharacters_and_preserves_korean() {
    let text = "<&>\"' 매 초";
    let mut list = DisplayList::new();
    list.push(Shape::TextRun {
        pos: Point::new(0.0, 12.0),
        text: text.to_owned(),
        font: FontSpec::default(),
        color: Rgba::rgb(0, 0, 0),
    });

    let svg = export_svg(&list, ContentRect::new(0.0, 0.0, 30.0, 20.0), 1.0);
    assert!(svg.contains("&lt;&amp;&gt;&quot;&apos; 매 초"));
    assert!(svg.contains("xml:space=\"preserve\""));

    let mut reader = Reader::from_str(&svg);
    let mut text_content = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event().expect("escaped output parses") {
            Event::Start(event) if event.name().as_ref() == b"text" => in_text = true,
            Event::End(event) if event.name().as_ref() == b"text" => in_text = false,
            Event::Text(event) if in_text => {
                let decoded = event.decode().expect("UTF-8 text");
                text_content.push_str(&unescape(&decoded).expect("valid XML text"));
            }
            Event::GeneralRef(reference) if in_text => {
                let name = reference.decode().expect("UTF-8 entity");
                if let Some(character) = reference.resolve_char_ref().expect("valid character ref")
                {
                    text_content.push(character);
                } else {
                    text_content.push_str(
                        quick_xml::escape::resolve_predefined_entity(&name)
                            .expect("predefined XML entity"),
                    );
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(text_content, text);
}
