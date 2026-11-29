//! Class converter ports. The original class fake used 8 px glyphs and 16 px lines.
#![cfg(feature = "umlet-text")]
#![allow(clippy::many_single_char_names)] // Numeric geometry oracles use short axis names.

use std::fmt::Write as _;

use oxiuml_diagram::{
    Element, ElementKey as Key, ElementKind as Kind, FixedMeasure, Layout, TextMeasure,
    geom::{Doc, Point, Rect, RelPoint},
    layout,
    measure::FontSpec,
};
use oxiuml_sync::{Directives, relation_ids};
use oxiuml_syntax::{ClassDiagram, Diagram, RelationEnd, parse};

const BASIC: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/01-class-basic.mmd");
const RELATIONS: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/02-class-relations.mmd");
const DUPLICATE: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/03-class-duplicate.mmd");
const EXTRAS: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/04-class-extras.mmd");
const NAMESPACE: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/05-class-namespace.mmd");
const LOLLIPOP: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/10-class-lollipop.mmd");
const INLINE_STYLE: &str =
    include_str!("../../../_ref/easy-uml/docs/contracts/examples/11-class-inline-style.mmd");
const FIXTURES: [&str; 7] = [
    BASIC,
    RELATIONS,
    DUPLICATE,
    EXTRAS,
    NAMESPACE,
    LOLLIPOP,
    INLINE_STYLE,
];

struct ClassMeasure;
impl TextMeasure for ClassMeasure {
    fn advance(&self, text: &str, font: FontSpec) -> f64 {
        FixedMeasure.advance(&text.replace('\\', ""), font) * 0.8
    }
    fn visible_advance(&self, text: &str, font: FontSpec) -> f64 {
        self.advance(text.trim_end(), font)
    }
    fn line_height(&self, font: FontSpec) -> f64 {
        FixedMeasure.line_height(font) * 0.8
    }
    fn ink_height(&self, text: &str, font: FontSpec) -> f64 {
        FixedMeasure.ink_height(text, font) * 0.8
    }
}
fn model(src: &str) -> Diagram {
    parse(src).diagram.unwrap()
}
fn class_model(d: &Diagram) -> &ClassDiagram {
    let Diagram::Class(m) = d else { unreachable!() };
    m
}
fn convert(src: &str) -> Layout {
    layout(&model(src), &Directives::default(), None, &ClassMeasure)
}
fn with_directives(src: &str) -> Layout {
    let p = parse(src);
    layout(
        p.diagram.as_ref().unwrap(),
        &oxiuml_sync::read(&p),
        None,
        &ClassMeasure,
    )
}
fn bx<'a>(l: &'a Layout, n: &str) -> &'a Element {
    l.get(&Key::Class(n.into()))
        .unwrap_or_else(|| panic!("missing class {n}"))
}
fn rect(l: &Layout, n: &str) -> Rect<Doc> {
    bx(l, n).bounds
}
fn relations(l: &Layout) -> impl Iterator<Item = &Element> {
    l.elements().iter().filter(|e| e.kind == Kind::Relation)
}
fn panel(e: &Element) -> String {
    e.panel.to_umlet(e.kind)
}
fn points(e: &Element) -> Vec<RelPoint> {
    e.points
        .iter()
        .map(|p| {
            RelPoint::new(
                p.x + f64::from(e.bounds.origin.x),
                p.y + f64::from(e.bounds.origin.y),
            )
        })
        .collect()
}
fn right(r: Rect<Doc>) -> i32 {
    r.origin.x + r.size.width
}
fn bottom(r: Rect<Doc>) -> i32 {
    r.origin.y + r.size.height
}
fn border(r: Rect<Doc>, p: RelPoint) -> f64 {
    let (left, top, right, bottom) = (
        f64::from(r.origin.x),
        f64::from(r.origin.y),
        f64::from(right(r)),
        f64::from(bottom(r)),
    );
    if (left..=right).contains(&p.x) && (top..=bottom).contains(&p.y) {
        (p.x - left)
            .min(right - p.x)
            .min(p.y - top)
            .min(bottom - p.y)
    } else {
        (left - p.x)
            .max(p.x - right)
            .max(0.)
            .hypot((top - p.y).max(p.y - bottom).max(0.))
    }
}
fn no_overlap(l: &Layout) {
    let boxes: Vec<_> = l
        .elements()
        .iter()
        .filter(|e| e.kind == Kind::Class)
        .map(|e| e.bounds)
        .collect();
    for (i, a) in boxes.iter().copied().enumerate() {
        for b in boxes[..i].iter().copied() {
            assert!(
                right(a) <= b.origin.x
                    || right(b) <= a.origin.x
                    || bottom(a) <= b.origin.y
                    || bottom(b) <= a.origin.y
            );
        }
    }
}
fn without(l: &Layout, names: &[&str]) -> Layout {
    l.elements()
        .iter()
        .filter(|e| !matches!(&e.key, Key::Class(n) if names.contains(&n.as_str())))
        .cloned()
        .collect()
}

#[test]
fn class_order_identity_attachment_and_determinism() {
    // ClassDiagramConverterTest.everyClassAndDrawableRelationGetsOneElementInOrder,
    // boundsAreGridAlignedAndBoxesDoNotOverlap, relationEndsStickToTheirBoxesInUmlet (geometry),
    // sameInputGivesSameLayout, example01ParentIsAboveChild, example03DuplicateLinesAreSpread,
    // example10LollipopHasNoInterfaceBox.
    for text in FIXTURES {
        let m = model(text);
        let c = class_model(&m);
        let l = convert(text);
        let ids = relation_ids(&c.relations);
        let expected: Vec<_> = c
            .classes
            .iter()
            .map(|c| Key::Class(c.name.clone()))
            .chain(c.relations.iter().map(|r| {
                ids.get(&r.index)
                    .map_or(Key::UnpinnedRelation(r.index), |id| {
                        Key::Relation(id.clone())
                    })
            }))
            .collect();
        assert_eq!(
            l.elements()
                .iter()
                .map(|e| e.key.clone())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(l, convert(text));
        no_overlap(&l);
        for e in l.elements() {
            let r = e.bounds;
            assert!(
                [r.origin.x, r.origin.y, r.size.width, r.size.height]
                    .iter()
                    .all(|a| a % 10 == 0)
            );
        }
        for (r, e) in c.relations.iter().zip(relations(&l)) {
            let p = points(e);
            for (name, mark, p) in [
                (&r.from, r.from_end, p[0]),
                (&r.to, r.to_end, p[p.len() - 1]),
            ] {
                if mark == RelationEnd::Lollipop {
                    assert!(l.get(&Key::Class(name.clone())).is_none());
                } else {
                    assert!(border(rect(&l, name.as_str()), p) < 1.);
                }
            }
        }
    }
    let l = convert(BASIC);
    assert!(rect(&l, "Animal").origin.y < rect(&l, "Dog").origin.y);
    let l = convert(DUPLICATE);
    let p: Vec<_> = relations(&l).map(|e| points(e)[0]).collect();
    assert!((p[0].x - p[1].x).hypot(p[0].y - p[1].y) >= 19.);
    let l = convert(LOLLIPOP);
    let a = rect(&l, "Car");
    let mut r = relations(&l);
    let p = points(r.next().unwrap())[0];
    let q = points(r.next().unwrap())[1];
    assert_eq!(
        p,
        RelPoint::new(f64::from(right(a) + 40), f64::from(a.origin.y + 20))
    );
    assert_eq!(q, RelPoint::new(p.x, p.y + 30.));
}

#[test]
fn previous_width_and_position_and_fixed_precedence() {
    // ClassDiagramConverterTest.previousPositionsAndWidthsAreKept, fixedPositionsWin,
    // relationBetweenBoxesAtTheSamePlaceStillSticks.
    let mut old = convert(BASIC);
    let mut dog = bx(&old, "Dog").clone();
    dog.bounds = Rect::new(400, 400, 200, 30);
    old.insert(dog);
    let m = model(BASIC);
    let l = layout(&m, &Directives::default(), Some(&old), &ClassMeasure);
    assert_eq!(rect(&l, "Dog"), Rect::new(400, 400, 200, 30));
    let fixed = with_directives(&format!("{BASIC}\n%% @layout Dog 500 300"));
    let dog = rect(&fixed, "Dog");
    assert_eq!(dog.origin, Point::new(500, 300));
    assert!(border(dog, points(relations(&fixed).next().unwrap())[1]) < 1.);
    let natural = rect(&convert(BASIC), "Animal").size;
    let basic = BASIC
        .lines()
        .filter(|line| !line.trim_start().starts_with("%%"))
        .collect::<Vec<_>>()
        .join("\n");
    let coincident = with_directives(&format!(
        "{basic}\n%% @layout Animal 100 100\n%% @layout Dog 100 100\n%% @size Dog {} {}",
        natural.width, natural.height
    ));
    let a = rect(&coincident, "Animal");
    assert_eq!(a, rect(&coincident, "Dog"));
    for p in points(relations(&coincident).next().unwrap()) {
        assert!(border(a, p) < 1.);
    }
}

#[test]
fn insertion_is_related_or_in_a_free_column() {
    // ClassDiagramConverterTest.newRelatedClassGoesBelowItsRelatedBox,
    // newClassesWithoutPlacedRelativesStartTheRightColumnAndPullTheirPartner,
    // newBoxesNeverOverlapKeptBoxes, besideRelatedFollowsDirection.
    let before = without(&convert(BASIC), &["Dog"]);
    let m = model(BASIC);
    let l = layout(&m, &Directives::default(), Some(&before), &ClassMeasure);
    let a = rect(&l, "Animal");
    let b = rect(&l, "Dog");
    assert_eq!(b.origin, Point::new(a.origin.x, bottom(a) + 80));
    assert!(border(b, points(relations(&l).next().unwrap())[1]) < 1.);
    let m = model(RELATIONS);
    let full = convert(RELATIONS);
    let before = without(&full, &["Student", "Course"]);
    let x = before
        .elements()
        .iter()
        .filter(|e| e.kind == Kind::Class)
        .map(|e| right(e.bounds))
        .max()
        .unwrap();
    let l = layout(&m, &Directives::default(), Some(&before), &ClassMeasure);
    let student = rect(&l, "Student");
    assert_eq!(student.origin, Point::new(x + 60, 20));
    assert_eq!(
        rect(&l, "Course").origin,
        Point::new(x + 60, bottom(student) + 80)
    );
    no_overlap(&l);
    for names in [
        &["Pet", "Engine", "Book", "Service", "Circle"][..],
        &["Owner", "Car", "Library", "Client", "Shape", "Student"],
    ] {
        no_overlap(&layout(
            &m,
            &Directives::default(),
            Some(&without(&full, names)),
            &ClassMeasure,
        ));
    }
    let old = with_directives("classDiagram\nclass A\n%% @layout A 100 100\n%% @size A 80 40");
    for (dir, x, y) in [
        ("TB", 100, 220),
        ("BT", 100, -10),
        ("LR", 260, 100),
        ("RL", -60, 100),
    ] {
        let m = model(&format!("classDiagram\ndirection {dir}\nA -- B"));
        let l = layout(&m, &Directives::default(), Some(&old), &ClassMeasure);
        // Class height is recomputed rather than carried from previous, unless kept as @size.
        let d = oxiuml_sync::read(&parse("classDiagram\nclass A\n%% @size A 80 40"));
        let lr = layout(&m, &d, Some(&l), &ClassMeasure);
        let l = layout(&m, &d, Some(&old), &ClassMeasure);
        assert_eq!(rect(&l, "B").origin, Point::new(x, y));
        assert_eq!(rect(&lr, "A").size.height, 40);
    }
}

#[test]
fn class_ranks_match_layer_rules() {
    // ClassLayouterTest.parentAboveChildAndCentered, edgeRulesPickTheTopSide,
    // cycleIsBrokenDeterministically, isolatedClassesGoToTheEndOfFirstLayer,
    // directionsFlipAndRotate, barycenterReducesCrossings, noOverlapAndGridAlignedForManyShapes.
    let l = with_directives(
        "classDiagram\nAnimal <|-- Dog\nAnimal <|-- Cat\n%% @size Animal 80 40\n%% @size Dog 80 40\n%% @size Cat 80 40",
    );
    assert_eq!(rect(&l, "Animal").origin, Point::new(90, 20));
    assert_eq!(rect(&l, "Dog").origin, Point::new(20, 140));
    assert_eq!(rect(&l, "Cat").origin, Point::new(160, 140));
    for (r, a_above) in [
        ("--|>", false),
        ("*--", true),
        ("--o", false),
        ("-->", true),
        ("<--", false),
        ("--", true),
    ] {
        let l = convert(&format!("classDiagram\nA {r} B"));
        assert_eq!(rect(&l, "A").origin.y < rect(&l, "B").origin.y, a_above);
    }
    let cycle = "classDiagram\nA -- B\nB -- C\nC -- A";
    let l = convert(cycle);
    assert_eq!(l, convert(cycle));
    assert!(
        rect(&l, "A").origin.y < rect(&l, "B").origin.y
            && rect(&l, "B").origin.y < rect(&l, "C").origin.y
    );
    let l = convert("classDiagram\nclass Lonely\nParent <|-- Child");
    assert_eq!(rect(&l, "Parent").origin.y, rect(&l, "Lonely").origin.y);
    assert!(rect(&l, "Parent").origin.x < rect(&l, "Lonely").origin.x);
    let l = convert("classDiagram\nclass P1\nclass P2\nclass C2\nclass C1\nP1 <|-- C1\nP2 <|-- C2");
    assert!(rect(&l, "C1").origin.x < rect(&l, "C2").origin.x);
    for (dir, a, b) in [
        ("TB", Point::new(20, 20), Point::new(20, 140)),
        ("BT", Point::new(20, 140), Point::new(20, 20)),
        ("LR", Point::new(20, 20), Point::new(200, 20)),
        ("RL", Point::new(200, 20), Point::new(20, 20)),
    ] {
        let l = with_directives(&format!(
            "classDiagram\ndirection {dir}\nA <|-- B\n%% @size A 100 40\n%% @size B 100 40"
        ));
        assert_eq!(rect(&l, "A").origin, a);
        assert_eq!(rect(&l, "B").origin, b);
        let mut source = format!("classDiagram\ndirection {dir}");
        for i in 0..12 {
            write!(
                source,
                "\nclass N{i}\n%% @size N{i} {} {}",
                80 + 10 * (i % 5),
                30 + 10 * (i % 4)
            )
            .unwrap();
            if i > 0 {
                write!(source, "\nN{} <|-- N{i}", (i - 1) / 2).unwrap();
            }
        }
        let l = with_directives(&source);
        no_overlap(&l);
        for e in l.elements().iter().filter(|e| e.kind == Kind::Class) {
            assert!(
                e.bounds.origin.x >= 20
                    && e.bounds.origin.y >= 20
                    && e.bounds.origin.x % 10 == 0
                    && e.bounds.origin.y % 10 == 0
            );
        }
    }
}

#[path = "layout_class/route.rs"]
mod route;
#[path = "layout_class/size.rs"]
mod size;
#[path = "layout_class/text.rs"]
mod text;
