use oxiuml_diagram::{
    Element, ElementKey, ElementKind,
    geom::{Doc, Rect as DiagramRect},
    panel::{Color, Line, Panel},
};

use crate::{Fonts, RenderMeasure, Rgba, Shape, Theme, draw_layout};

#[test]
fn negative_layer_frame_label_is_raised_over_lifeline_but_outline_is_not() {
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
    let fonts = Fonts::load().expect("system fonts are installed for drawing tests");
    let measure = RenderMeasure::new(&fonts);
    let list = draw_layout(&[frame, lifeline], &Theme::light(), &measure);

    let outline = list
        .shapes()
        .iter()
        .position(|shape| matches!(shape, Shape::Path { .. }))
        .expect("frame outline path");
    let lifeline_body = list
        .shapes()
        .iter()
        .position(|shape| {
            matches!(shape, Shape::Rect { rect, paint }
                if (rect.width - 18.5).abs() < 0.001
                    && paint.fill == Some(Rgba::with_alpha(224, 224, 224, 125)))
        })
        .expect("gray lifeline rectangle");
    let frame_title = list
        .shapes()
        .iter()
        .position(|shape| matches!(shape, Shape::TextRun { text, .. } if text == "loop [매 초]"))
        .expect("frame tab title");

    assert!(
        outline < lifeline_body,
        "frame border stays behind the body"
    );
    assert!(
        lifeline_body < frame_title,
        "frame title paints above lifelines"
    );
    assert_eq!(
        list.shapes()
            .iter()
            .filter(|shape| matches!(shape, Shape::TextRun { text, .. } if text == "loop [매 초]"))
            .count(),
        1,
    );
}
