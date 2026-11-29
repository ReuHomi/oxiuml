use super::*;
use oxiuml_diagram::{
    StatementId,
    geom::{Grid, Rect, RelPoint},
    interact::{HitPart, ResizeDirection, Selection, hit_test},
    panel::{GroupName, ResizeMode},
};
use oxiuml_syntax::{Diagram, Statement};

const BASIC: &str =
    include_str!("../../../../_ref/easy-uml/docs/contracts/examples/06-seq-basic.mmd");
const BLOCKS: &str =
    include_str!("../../../../_ref/easy-uml/docs/contracts/examples/07-seq-blocks.mmd");

fn absolute(element: &Element, i: usize) -> RelPoint {
    RelPoint::new(
        element.points[i].x + f64::from(element.bounds.origin.x),
        element.points[i].y + f64::from(element.bounds.origin.y),
    )
}

#[test]
fn sequence_endpoints_are_on_bodies_and_follow_them() {
    // messageEndsStickToBodiesAndFollowThem
    // example07MessagesStayOnBodiesWithNewElementsPresent
    for source in [BASIC, BLOCKS] {
        let replay = Replay::new(source);
        let Diagram::Sequence(model) = parse(source).diagram.unwrap() else {
            unreachable!()
        };
        for (i, statement) in model.statements.iter().enumerate() {
            let Statement::Message {
                from, to: Some(to), ..
            } = statement
            else {
                continue;
            };
            let key = Key::Message(StatementId(i));
            let relation = replay.get(&key);
            let last = relation.points.len() - 1;
            for (name, index) in [(from, 0), (to, last)] {
                let body_key = Key::Lifeline(name.clone());
                let body = replay.get(&body_key);
                let before = absolute(relation, index);
                let x = f64::from(body.bounds.origin.x);
                let right = x + f64::from(body.bounds.size.width);
                assert!((before.x - x).abs().min((before.x - right).abs()) < 0.5);
                let mut canvas = replay.canvas.clone();
                canvas.selection = Selection {
                    keys: vec![body_key.clone()],
                    dominant: Some(body_key),
                };
                let event = InputEvent::Key(KeyEvent {
                    key: InputKey::Right,
                    modifiers: Modifiers::default(),
                });
                let (_, actions) =
                    interact::handle(Gesture::Idle, &event, &canvas.scene(), &replay.view);
                for action in &actions {
                    canvas.edit(action);
                }
                let after = absolute(canvas.displayed().get(&key).unwrap(), index);
                assert!((after.x - before.x - 10.0).abs() < 0.5);
            }
        }
    }
}

fn attached_canvas() -> (Canvas, Key, Key) {
    let node = Key::Manual(1);
    let line = Key::Manual(2);
    let mut first = manual(1);
    first.bounds = Rect::new(20, 50, 90, 60);
    let relation = Element {
        key: line.clone(),
        kind: ElementKind::Relation,
        bounds: Rect::new(110, 80, 150, 30),
        panel: Panel::for_kind(ElementKind::Relation),
        points: vec![
            RelPoint::new(0., 0.),
            RelPoint::new(30., 15.),
            RelPoint::new(150., 30.),
        ],
    };
    let (canvas, _) = apply(&Canvas::default(), [first, relation].into_iter().collect());
    (canvas, node, line)
}

#[test]
fn capture_is_zoom_independent_but_java_update_distance_uses_grid() {
    for (g, expected_delta) in [(5, 0), (10, 10), (20, 10)] {
        let (mut canvas, node, line) = attached_canvas();
        canvas.edit(&Effect::MoveRelationPoint {
            key: line.clone(),
            index: 0,
            delta: Vector::new(8, 0),
        });
        canvas.edit(&Effect::MoveRelationPoint {
            key: line.clone(),
            index: 2,
            delta: Vector::new(-141, -30),
        }); // x=119, exactly 9 away
        canvas.selection = Selection {
            keys: vec![node.clone()],
            dominant: Some(node),
        };
        let view = View {
            grid: Grid::new(g).unwrap(),
            ..View::default()
        };
        let (_, effects) = interact::handle(
            Gesture::Idle,
            &InputEvent::Key(KeyEvent {
                key: InputKey::Right,
                modifiers: Modifiers::default(),
            }),
            &canvas.scene(),
            &view,
        );
        for effect in &effects {
            canvas.edit(effect);
        }
        let after = canvas.displayed().get(&line).unwrap();
        assert_eq!(
            absolute(after, 0),
            RelPoint::new(f64::from(118 + expected_delta), 80.)
        );
        assert_eq!(absolute(after, 1), RelPoint::new(140., 95.));
        assert_eq!(absolute(after, 2), RelPoint::new(119., 80.));
    }
}

#[test]
fn resize_direction_bands_and_minima() {
    use ResizeDirection::{E, N, Ne, Nw, S, Se, Sw, W};
    for (dx, dy, direction) in [
        (1, 1, Nw),
        (40, 1, N),
        (79, 1, Ne),
        (79, 20, E),
        (79, 29, Se),
        (40, 29, S),
        (1, 29, Sw),
        (1, 20, W),
    ] {
        let replay = Replay::new(BOXES);
        let e = replay.get(&class("A"));
        let screen = replay.view.to_screen(e.bounds.origin + Vector::new(dx, dy));
        assert_eq!(
            hit_test(&replay.canvas.scene(), &replay.view, screen)
                .unwrap()
                .part,
            HitPart::Resize(direction)
        );
    }
    let mut replay = Replay::new(BOXES);
    let mut e = manual(3);
    e.bounds = Rect::new(600, 40, 80, 40);
    replay.canvas.insert(e.clone());
    replay.drag(Point::new(601, 60), 80, 0); // left edge rejects undersize
    assert_eq!(replay.get(&e.key).bounds, e.bounds);
    replay.drag(Point::new(679, 60), -80, 0); // right edge clamps
    assert_eq!(replay.get(&e.key).bounds.size.width, 20);
    for mode in [ResizeMode::Automatic, ResizeMode::Fixed] {
        e.panel.resize = mode;
        replay.canvas.insert(e.clone());
        assert_eq!(
            hit_test(&replay.canvas.scene(), &replay.view, Point::new(601., 60.))
                .unwrap()
                .part,
            HitPart::Body
        );
    }
    e.panel.resize = ResizeMode::Manual;
    replay.canvas.insert(e.clone());
    replay.drag_with(
        Point::new(679, 79),
        Vector::new(10, 30),
        PointerButton::Left,
        Modifiers {
            shift: true,
            command: false,
        },
    );
    assert_eq!(replay.get(&e.key).bounds, Rect::new(600, 40, 110, 70));
}

#[test]
fn ctrl_lasso_selects_whole_groups_and_message_never_inserts() {
    let mut replay =
        Replay::new("sequenceDiagram\n%% @layout A 20 20\n%% @layout B 350 20\nA->>B: hi\n");
    let part = Key::Participant("A".into());
    let body_key = Key::Lifeline("A".into());
    let bounds = replay.get(&part).bounds;
    let modifiers = Modifiers {
        command: true,
        shift: false,
    };
    replay.drag_with(
        bounds.origin + Vector::new(-20, -20),
        Vector::new(bounds.size.width + 30, bounds.size.height + 30),
        PointerButton::Left,
        modifiers,
    );
    assert!(replay.canvas.selection.keys.contains(&part));
    assert!(replay.canvas.selection.keys.contains(&body_key));
    let click = replay.view.to_screen(body(replay.get(&part)));
    for kind in [PointerKind::Down, PointerKind::Up] {
        replay.pointer(kind, PointerButton::Left, click, modifiers);
    }
    assert_eq!(replay.canvas.selection.keys, []);
    let msg = Key::Message(StatementId(0));
    let start = absolute(replay.get(&msg), 0);
    #[allow(clippy::cast_possible_truncation)]
    let doc = Point::new(start.x as i32 + 35, start.y as i32);
    replay.drag(doc, 0, 20);
    assert_eq!(replay.get(&msg).points.len(), 2);
    assert!(!replay.source.contains("@route"));
    let mut manual_node = manual(3);
    manual_node.panel.group = GroupName::new("two");
    replay.canvas.insert(manual_node);
}
