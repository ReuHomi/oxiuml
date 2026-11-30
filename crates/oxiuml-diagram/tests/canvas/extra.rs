use super::*;
use oxiuml_diagram::{
    apply::EditAspect,
    geom::{Rect, RelPoint},
    interact::{HitPart, Selection, hit_test},
    panel::{Color, FontSize, GroupName, UmletColor},
};

#[test]
fn relation_bounds_and_priority_are_based_on_visible_geometry() {
    let replay = Replay::new(ROUTE);
    let e = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, Key::Relation(_)))
        .unwrap();
    assert_eq!(e.bounds, Rect::new(90, 30, 190, 30));
    assert_eq!(
        e.points,
        [RelPoint::new(10., 10.), RelPoint::new(170., 10.)]
    );
    for (pos, expected) in [
        (Point::new(180., 40.), Some(HitPart::RelationCenter)),
        (Point::new(100., 40.), Some(HitPart::RelationPoint(0))),
        (Point::new(140., 40.), Some(HitPart::RelationSegment(0))),
        (Point::new(140., 52.), None),
    ] {
        assert_eq!(
            hit_test(&replay.canvas.scene(), &replay.view, pos).map(|hit| hit.part),
            expected
        );
    }
}

#[test]
fn multiple_node_drag_does_not_capture_bends_or_new_endpoints() {
    let mut replay = Replay::new(BOXES);
    let group = GroupName::new("pair");
    for (id, x) in [(1, 600), (2, 900)] {
        let mut e = manual(id);
        e.bounds = Rect::new(x, 200, 60, 60);
        e.panel.group.clone_from(&group);
        replay.canvas.insert(e);
    }
    let line = |id, points| Element {
        key: Key::Manual(id),
        kind: ElementKind::Relation,
        bounds: Rect::default(),
        panel: Panel::for_kind(ElementKind::Relation),
        points,
    };
    replay.canvas.insert(line(
        3,
        vec![
            RelPoint::new(660., 230.),
            RelPoint::new(660., 240.),
            RelPoint::new(900., 230.),
        ],
    ));
    replay.canvas.insert(line(
        4,
        vec![RelPoint::new(700., 210.), RelPoint::new(760., 160.)],
    ));
    replay.drag(Point::new(620, 220), 50, 0);
    assert_eq!(
        replay.get(&Key::Manual(1)).bounds.origin,
        Point::new(650, 200)
    );
    assert_eq!(
        replay.get(&Key::Manual(2)).bounds.origin,
        Point::new(950, 200)
    );
    let abs = |key: &Key| {
        let e = replay.get(key);
        e.points
            .iter()
            .map(|p| {
                RelPoint::new(
                    p.x + f64::from(e.bounds.origin.x),
                    p.y + f64::from(e.bounds.origin.y),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        abs(&Key::Manual(3)),
        [
            RelPoint::new(710., 230.),
            RelPoint::new(660., 240.),
            RelPoint::new(950., 230.)
        ]
    );
    assert_eq!(abs(&Key::Manual(4))[0], RelPoint::new(700., 210.));
    assert!(replay.canvas.has_canvas_only_edits());
    replay.history(Direction::Undo);
    assert_eq!(
        replay.get(&Key::Manual(1)).bounds.origin,
        Point::new(600, 200)
    );
    assert_eq!(
        replay.get(&Key::Manual(2)).bounds.origin,
        Point::new(900, 200)
    );
}

#[test]
fn code_edit_styling_remains_keyed_and_grows_to_fit_content() {
    // codeEditsFollowTheRulesOfTheIssue
    let src = "classDiagram\n%% @size A 300 120\n%% @font B 18\nclass A {\n  +String name\n}\nclass B\nstyle A fill:yellow\nstyle B fill:blue\n";
    let mut replay = Replay::new(src);
    let a = class("A");
    let b = class("B");
    assert_eq!(replay.get(&a).bounds.size.width, 300);
    assert_eq!(replay.get(&b).panel.font_size, FontSize::new(18.));
    replay.source = src.replace("  +String name", "  +String name\n  +int age");
    assert!(replay.draw(None));
    assert_eq!(replay.get(&a).bounds.size.width, 300);
    assert_eq!(
        replay.get(&a).panel.bg,
        Some(Color::Named(UmletColor::Yellow))
    );
    replay.source = src.replace(
        "+String name",
        "+String anExtremelyLongMemberNameThatMustExpandTheBox",
    );
    assert!(replay.draw(None));
    assert!(replay.get(&a).bounds.size.width > 300);
    replay.source = src.replace("class B\n", "");
    assert!(replay.draw(None));
    assert!(replay.canvas.displayed().get(&b).is_none());
    replay.source = src.into();
    assert!(replay.draw(None));
    assert_eq!(replay.get(&b).panel.font_size, FontSize::new(18.));
    replay.source = src.replace("class B", "class Puppy");
    assert!(replay.draw(None));
    assert_eq!(replay.get(&class("Puppy")).panel.font_size, None);
    assert_eq!(replay.get(&class("Puppy")).panel.bg, None);
    assert!(replay.source.contains("@font B 18"));
}

#[test]
fn relation_styles_use_source_defaults_after_deletion_and_dirty_paths_are_reported() {
    let mut replay = Replay::new(ROUTE);
    let line = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, Key::Relation(_)))
        .unwrap()
        .key
        .clone();
    replay.style(&line, |e| e.panel.fg = Some(Color::Named(UmletColor::Red)));
    replay.source = ROUTE.into();
    assert!(replay.draw(None));
    assert_eq!(replay.get(&line).panel.fg, None);
    replay.canvas.edit(&Effect::MoveRelationPoint {
        key: line.clone(),
        index: 0,
        delta: Vector::new(0, 10),
    });
    assert!(replay.draw(None));
    assert_eq!(
        replay.reports.last().unwrap().lost[0].aspect,
        EditAspect::Path
    );
}

#[test]
fn holding_shift_suppresses_attachment_during_a_live_sample() {
    let mut replay = Replay::new(ROUTE);
    let line = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, Key::Relation(_)))
        .unwrap()
        .key
        .clone();
    let key = class("A");
    let start = replay.view.to_screen(body(replay.get(&key)));
    replay.canvas.selection = Selection {
        keys: vec![key.clone()],
        dominant: Some(key),
    };
    let mods = Modifiers::default();
    replay.pointer(PointerKind::Down, PointerButton::Left, start, mods);
    replay.pointer(PointerKind::Move, PointerButton::Left, start, mods);
    let old = replay.get(&line).clone();
    let effects = replay.pointer(
        PointerKind::Move,
        PointerButton::Left,
        start + Vector::new(20., 0.),
        Modifiers {
            shift: true,
            command: false,
        },
    );
    assert_eq!(replay.get(&line), &old);
    assert!(matches!(&effects[..], [Effect::MoveElements { .. }]));
}
