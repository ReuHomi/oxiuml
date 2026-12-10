//! Typed panel properties and comparison with the original `UMLet` panels.
#![cfg(feature = "umlet-text")]

use std::{fs, path::Path};

use oxiuml_diagram::{
    ElementKind, Panel,
    panel::{
        ArrowEnd, Color, FontSize, Format, GroupName, HorizontalAlign, Line, LineStyle, UmletColor,
        VerticalAlign,
    },
};
use proptest::prelude::*;
use quick_xml::{Reader, escape::unescape, events::Event};

const KINDS: [ElementKind; 5] = [
    ElementKind::Class,
    ElementKind::Generic,
    ElementKind::Frame,
    ElementKind::Note,
    ElementKind::Relation,
];
const STYLES: [LineStyle; 3] = [LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted];
const ENDS: [ArrowEnd; 8] = [
    ArrowEnd::None,
    ArrowEnd::Open,
    ArrowEnd::HollowTriangle,
    ArrowEnd::FilledTriangle,
    ArrowEnd::HollowDiamond,
    ArrowEnd::FilledDiamond,
    ArrowEnd::Cross,
    ArrowEnd::Circle,
];
const NAMED: [UmletColor; 13] = [
    UmletColor::Red,
    UmletColor::Green,
    UmletColor::Blue,
    UmletColor::Yellow,
    UmletColor::Magenta,
    UmletColor::White,
    UmletColor::Black,
    UmletColor::Orange,
    UmletColor::Cyan,
    UmletColor::DarkGray,
    UmletColor::Gray,
    UmletColor::LightGray,
    UmletColor::Pink,
];

#[test]
fn fixture_panels_match_reference_after_normalization() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/ref");
    let mut files: usize = 0;
    let mut panels: usize = 0;
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "uxf") {
            continue;
        }
        files += 1;
        let xml = fs::read_to_string(&path).unwrap();
        let mut reader = Reader::from_str(&xml);
        let mut kind = None;
        loop {
            match reader.read_event().unwrap() {
                Event::Start(tag) if tag.name().as_ref() == b"id" => {
                    let id = reader.read_text(tag.name()).unwrap().decode().unwrap();
                    kind = Some(match id.as_ref() {
                        "UMLClass" => ElementKind::Class,
                        "UMLGeneric" => ElementKind::Generic,
                        "UMLFrame" => ElementKind::Frame,
                        "UMLNote" => ElementKind::Note,
                        "Relation" => ElementKind::Relation,
                        id => panic!("unexpected fixture kind {id} in {}", path.display()),
                    });
                }
                Event::Start(tag) if tag.name().as_ref() == b"panel_attributes" => {
                    let xml_text = reader.read_text(tag.name()).unwrap().decode().unwrap();
                    let raw = unescape(&xml_text).unwrap().replace("\r\n", "\n");
                    verify_fixture(kind.take().unwrap(), &raw, &path);
                    panels += 1;
                }
                Event::Empty(tag) if tag.name().as_ref() == b"panel_attributes" => {
                    verify_fixture(kind.take().unwrap(), "", &path);
                    panels += 1;
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    assert!(
        files >= 12 && panels >= 119,
        "only {panels} panels in {files} fixtures"
    );
}

fn verify_fixture(kind: ElementKind, raw: &str, path: &Path) {
    let panel = Panel::parse_umlet(kind, raw);
    let written = panel.to_umlet(kind);
    // The fixture corpus already uses canonical settings and markers; only XML
    // unescaping and CRLF normalization above are necessary for these files.
    assert_eq!(written, raw, "{} ({kind:?})", path.display());
    assert_eq!(Panel::parse_umlet(kind, &written), panel);
}

#[test]
fn whole_line_markup_comments_and_final_blank() {
    let raw = "// omitted\r\nbar *inline*\r\n/*_<<actor>>_*/\r\n\\<<literal\\>>\r\n/*/\r\n";
    let panel = Panel::parse_umlet(ElementKind::Class, raw);
    assert_eq!(
        panel.lines,
        [
            Line::plain("bar *inline*"),
            Line::Text {
                text: "«actor»".into(),
                format: Format {
                    bold: true,
                    italic: true,
                    underline: true
                }
            },
            Line::plain("<<literal>>"),
            Line::Text {
                text: "*".into(),
                format: Format {
                    italic: true,
                    ..Format::default()
                }
            },
            Line::plain(""),
        ]
    );
    assert_eq!(
        panel.to_umlet(ElementKind::Class),
        "bar *inline*\n_*/<<actor>>/*_\n\\<<literal\\>>\n/*/\n"
    );
}

#[test]
fn typed_text_cannot_inject_settings_comments_or_separators() {
    for kind in KINDS {
        let mut panel = Panel::for_kind(kind);
        panel.lines = [
            "bg=red",
            "lt=.",
            "group=g",
            "m1=tag",
            "// comment",
            "--",
            "_looks underlined_",
            "< labels >",
            "actual\nline\r\nend",
            "\\!literal",
        ]
        .map(Line::plain)
        .to_vec();
        assert_eq!(Panel::parse_umlet(kind, &panel.to_umlet(kind)), panel);
    }
}

#[test]
fn relation_parses_longest_tokens_and_separates_labels() {
    let raw = "lt=<<<<<..>>>>>\nm1=one\\n\\<<two\\>>\nm2=*\nfirst label\n< last label >\n--";
    let panel = Panel::parse_umlet(ElementKind::Relation, raw);
    assert_eq!(
        (panel.start, panel.line, panel.end),
        (
            ArrowEnd::FilledDiamond,
            LineStyle::Dotted,
            ArrowEnd::FilledDiamond
        )
    );
    assert_eq!(panel.layer, 1);
    assert_eq!(panel.m1.as_deref(), Some("one\n<<two>>"));
    assert_eq!(panel.m2.as_deref(), Some("*"));
    assert_eq!(
        panel.lines,
        [
            Line::plain("first label"),
            Line::plain("◄ last label ►"),
            Line::plain("--")
        ]
    );
    assert_eq!(
        Panel::parse_umlet(
            ElementKind::Relation,
            &panel.to_umlet(ElementKind::Relation)
        ),
        panel
    );
}

#[test]
fn settings_apply_before_text_and_color_matches_java_decode() {
    let raw = "label\n-\n--\n-.\n-..\nfg=RED\nfg=fg\nbg=#f9f\nlt=.\nfontsize=00.500\nlayer=-2\ngroup=test group\nhalign=right\nvalign=bottom";
    let panel = Panel::parse_umlet(ElementKind::Generic, raw);
    assert_eq!(
        panel.lines,
        [
            Line::plain("label"),
            Line::Separator(LineStyle::Dashed),
            Line::Separator(LineStyle::Solid),
            Line::Separator(LineStyle::Dashed),
            Line::Separator(LineStyle::Dotted)
        ]
    );
    assert_eq!(panel.fg, None);
    assert_eq!(
        panel.bg,
        Some(Color::Rgb {
            r: 0,
            g: 15,
            b: 159
        })
    );
    assert_eq!(panel.font_size, FontSize::new(0.5));
    assert_eq!(panel.layer, -2);
    assert_eq!(panel.halign, Some(HorizontalAlign::Right));
    assert_eq!(panel.valign, Some(VerticalAlign::Bottom));
    assert_eq!(panel.group.as_ref().unwrap().as_str(), "test group");
    assert_eq!(
        Panel::parse_umlet(ElementKind::Generic, &panel.to_umlet(ElementKind::Generic)),
        panel
    );
    assert!(FontSize::new(f64::NAN).is_none());
    assert!(FontSize::new(5000.01).is_none());
    assert!(FontSize::new(0.0).is_some());
}

fn content() -> impl Strategy<Value = String> {
    prop_oneof![
        proptest::collection::vec(any::<char>(), 0..24)
            .prop_map(|chars| chars.into_iter().collect()),
        proptest::collection::vec(
            proptest::sample::select(vec![
                "", "*", "_", "/", "--", "fg=", "red", "<", "<<", ">", ">>", "«", "»", "\\", "\\!",
                "\n", "\r", "\\n", " ", "x"
            ]),
            0..12
        )
        .prop_map(|tokens| tokens.concat()),
    ]
}

fn color() -> impl Strategy<Value = Color> {
    prop_oneof![
        Just(Color::Transparent),
        proptest::sample::select(NAMED.to_vec()).prop_map(Color::Named),
        any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Color::Rgb { r, g, b }),
    ]
}

fn lines(kind: ElementKind) -> impl Strategy<Value = Vec<Line>> {
    let text =
        (content(), any::<(bool, bool, bool)>()).prop_map(|(text, (bold, italic, underline))| {
            Line::Text {
                text,
                format: Format {
                    bold,
                    italic,
                    underline,
                },
            }
        });
    let line = if kind == ElementKind::Relation {
        text.boxed()
    } else {
        prop_oneof![
            text,
            proptest::sample::select(STYLES.to_vec()).prop_map(Line::Separator)
        ]
        .boxed()
    };
    proptest::collection::vec(line, 0..8)
}

proptest! {
    #[test]
    fn typed_panel_round_trip(
        (kind, lines) in proptest::sample::select(KINDS.to_vec()).prop_flat_map(|kind| (Just(kind), lines(kind))),
        bg in proptest::option::of(color()), fg in proptest::option::of(color()),
        font_size in proptest::option::of(0.0_f64..=5000.0), layer in any::<i32>(),
        group in proptest::option::of("[a-zA-Z0-9=_-]+( [a-z]+)?"),
        line in proptest::sample::select(STYLES.to_vec()),
        start in proptest::sample::select(ENDS.to_vec()), end in proptest::sample::select(ENDS.to_vec()),
        m1 in proptest::option::of(content()), m2 in proptest::option::of(content()),
        halign in proptest::option::of(proptest::sample::select(vec![HorizontalAlign::Left, HorizontalAlign::Center, HorizontalAlign::Right])),
        valign in proptest::option::of(proptest::sample::select(vec![VerticalAlign::Top, VerticalAlign::Center, VerticalAlign::Bottom])),
    ) {
        let relation = kind == ElementKind::Relation;
        let panel = Panel {
            lines, bg, fg, font_size: font_size.and_then(FontSize::new), layer,
            group: group.and_then(GroupName::new), line, halign, valign,
            start: if relation { start } else { ArrowEnd::None },
            end: if relation { end } else { ArrowEnd::None },
            m1: if relation { m1 } else { None }, m2: if relation { m2 } else { None },
            umlet_dialect: oxiuml_diagram::panel::UmletDialect::Canonical,
            resize: oxiuml_diagram::panel::ResizeMode::Manual,
        };
        let encoded = panel.to_umlet(kind);
        prop_assert_eq!(Panel::parse_umlet(kind, &encoded), panel, "encoded={:?}", encoded);
    }
}
