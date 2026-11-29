use super::*;
use oxiuml_diagram::{
    StatementId,
    apply::{EditAspect, box_positions, layout_name, whole_shift},
    commit::{moved, to_layout_point},
    geom::{Grid, Rect},
};

#[test]
fn layout_names() {
    // layoutNameTakesClassAndParticipantBoxes
    assert_eq!(layout_name(&class("Animal")).unwrap().as_str(), "Animal");
    assert_eq!(
        layout_name(&Key::Participant("Alice".into()))
            .unwrap()
            .as_str(),
        "Alice"
    );
    // layoutNameIgnoresOtherElements
    for key in [
        Key::Manual(1),
        Key::UnpinnedRelation(0),
        Key::Lifeline("Alice".into()),
        Key::Message(StatementId(3)),
        class(""),
        class("Two Words"),
    ] {
        assert!(layout_name(&key).is_none());
    }
}

#[test]
fn legacy_points() {
    // toLayoutPointAtDefaultZoomOnlyAddsOrigin
    for (x, y, grid, ox, oy, px, py) in [
        (120., 80., 10, 0, 0, 120, 80),
        (120., 80., 10, -40, 30, 80, 110),
        // toLayoutPointUndoesZoom
        (240., 160., 20, 0, 0, 120, 80),
        (60., -10., 5, 10, 10, 130, -10),
        (13., 17., 12, 0, 0, 11, 14),
    ] {
        assert_eq!(
            to_layout_point(Point::new(x, y), grid, Point::new(ox, oy)),
            Some(Point::new(px, py))
        );
    }
    // toLayoutPointRejectsNonPositiveGrid
    assert_eq!(to_layout_point(Point::default(), 0, Point::default()), None);
    assert_eq!(
        to_layout_point(Point::default(), -1, Point::default()),
        None
    );
}

fn boxes(entries: &[(&str, i32, i32)]) -> Layout {
    entries
        .iter()
        .map(|&(name, x, y)| {
            let mut e = manual(0);
            e.key = class(name);
            e.bounds.origin = Point::new(x, y);
            e
        })
        .collect()
}

#[test]
fn change_order() {
    // movedKeepsOnlyChangedKnownBoxesInAfterOrder
    let before = box_positions(&boxes(&[("A", 0, 0), ("B", 100, 0), ("C", 200, 0)]));
    let after = boxes(&[("C", 200, 10), ("A", 0, 0), ("B", 130, 0), ("New", 300, 0)]);
    assert_eq!(
        moved(&before, &after),
        [
            ("C".into(), Point::new(200, 10)),
            ("B".into(), Point::new(130, 0))
        ]
    );
    // movedIsEmptyWhenNothingChanged
    assert_eq!(moved(&box_positions(&after), &after), []);
}

#[test]
fn uniform_shift_requires_the_same_nonempty_names() {
    // onlyAnEqualNonZeroMoveOfEveryBoxIsAWholeShift
    let before = box_positions(&boxes(&[("A", 20, 20), ("B", 200, 20)]));
    let mut after = box_positions(&boxes(&[("A", 60, 10), ("B", 240, 10)]));
    assert_eq!(whole_shift(&before, &after), Some(Vector::new(40, -10)));
    after.insert("B".into(), Point::new(250, 10));
    assert_eq!(whole_shift(&before, &after), None);
    after.remove("B");
    assert_eq!(whole_shift(&before, &after), None);
    assert_eq!(whole_shift(&before, &before), None);
    assert_eq!(
        whole_shift(
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new()
        ),
        None
    );
}

#[test]
fn generated_release_is_one_source_edit_and_no_click_repeats_it() {
    // reportsOnlyBoxesMovedSinceTheLastApply
    // movingABoxWritesALayoutCommentIntoTheCode
    let mut replay = Replay::new(BOXES);
    let key = class("A");
    let start = body(replay.get(&key));
    let screen = replay.view.to_screen(start);
    replay.pointer(
        PointerKind::Down,
        PointerButton::Left,
        screen,
        Modifiers::default(),
    );
    replay.pointer(
        PointerKind::Move,
        PointerButton::Left,
        screen + Vector::new(10., 0.),
        Modifiers::default(),
    );
    assert_eq!(replay.get(&key).bounds.origin, Point::new(20, 20));
    replay.pointer(
        PointerKind::Move,
        PointerButton::Left,
        screen + Vector::new(40., 20.),
        Modifiers::default(),
    );
    assert_eq!(replay.source, BOXES);
    replay.pointer(
        PointerKind::Up,
        PointerButton::Left,
        screen + Vector::new(40., 20.),
        Modifiers::default(),
    );
    assert_eq!(replay.source, BOXES.replace("A 20 20", "A 50 40"));
    assert_eq!(replay.changes.len(), 1);
    let changes = replay.changes.clone();
    replay.drag(body(replay.get(&key)), 0, 0);
    assert_eq!(replay.changes, changes);
    assert_eq!(replay.canvas.canvas_only_edits(), []);
}

#[test]
fn pan_is_a_view_edit_on_empty_space_and_over_a_box() {
    // panningTheCanvasIsNotABoxMove
    // movingTheWholeDiagramTogetherIsNotAnEdit
    // clickingABoxAfterPanningTheCanvasChangesNothing
    let mut replay = Replay::new(BOXES);
    replay.drag(Point::new(20, 150), 40, 20);
    let key = class("A");
    replay.drag_with(
        body(replay.get(&key)),
        Vector::new(30, 20),
        PointerButton::Middle,
        Modifiers::default(),
    );
    replay.drag(body(replay.get(&key)), 0, 0);
    assert_eq!(replay.view.origin, Point::new(70., 40.));
    assert_eq!(replay.source, BOXES);
    assert!(!replay.history.can_undo());
    assert_eq!(replay.canvas.canvas_only_edits(), []);
    replay.drag(body(replay.get(&key)), 30, 20);
    assert_eq!(replay.source, BOXES.replace("A 20 20", "A 50 40"));
}

#[test]
fn redraw_preserves_matching_box_positions_and_manuals() {
    // replacesGeneratedElementsAndPreservesManualElementsAndMovedPositions
    // clearingRemovesGeneratedElementsAndKeepsManualOnes
    // emptyingTheCodeAreaEmptiesTheCanvas (without manual elements)
    let mut replay = Replay::new(BOXES);
    let key = class("A");
    replay.canvas.insert(manual(0));
    replay.drag(body(replay.get(&key)), 30, 20);
    assert_eq!(replay.source, BOXES.replace("A 20 20", "A 50 40"));
    assert!(replay.draw(None));
    assert_eq!(replay.get(&key).bounds.origin, Point::new(50, 40));
    assert_eq!(replay.get(&Key::Manual(0)), &manual(0));
    replay.source = "sequenceDiagram\nAlice->>Bob: hi".into();
    assert!(replay.draw(None));
    assert!(replay.canvas.displayed().get(&key).is_none());
    assert!(
        replay
            .canvas
            .displayed()
            .get(&Key::Participant("Alice".into()))
            .is_some()
    );
    replay.source.clear();
    assert!(replay.draw(None));
    assert_eq!(replay.canvas.displayed().elements(), &[manual(0)]);
    replay.canvas.remove(&Key::Manual(0));
    assert!(replay.draw(None));
    assert_eq!(replay.canvas.displayed().elements(), []);
}

#[test]
fn deferred_positions_are_dirty_until_the_write_succeeds() {
    // aMoveThatWasNotWrittenIsTriedAgainAndCountsAsACanvasEdit
    // movesThatAreNotWrittenToTheCodeAreNoticed
    let mut replay = Replay::new(BOXES);
    let before = replay.canvas.clone();
    replay.canvas.edit(&Effect::MoveElements {
        keys: vec![class("A")],
        delta: Vector::new(30, 20),
    });
    let (parsed, directives) = replay.parsed();
    let diagram = parsed.diagram.as_ref().unwrap();
    let make_plan = |after| commit(&before, after, diagram, &directives, &Commit::default());
    let missed = make_plan(&replay.canvas);
    assert_eq!(missed.changes.len(), 1);
    assert_eq!(
        replay.canvas.canvas_only_edits()[0].aspect,
        EditAspect::Position
    );
    // A rejected write never calls `accept`; retry from the original baseline.
    assert_eq!(make_plan(&replay.canvas), missed);
    replay.finish(&before, &Commit::default(), true);
    assert_eq!(replay.source, BOXES.replace("A 20 20", "A 50 40"));
    assert_eq!(replay.canvas.canvas_only_edits(), []);
}

#[test]
fn failed_parse_keeps_canvas_and_component_grid_has_java_floor() {
    // layoutPositionsAreFlooredToTheGridUmletDrawsOn (grid helper, not persisted coordinates)
    assert_eq!(
        [123, 87, 120, 80, -14, -10].map(|p| Grid::DOCUMENT.floor(p)),
        [120, 80, 120, 80, -20, -10]
    );
    // keepsTheLastSuccessfulCanvasWhenTheNextParseFails
    let mut replay = Replay::new(BOXES);
    let before = replay.canvas.clone();
    replay.source = "invalid not-mermaid".into();
    assert!(!replay.draw(None));
    assert_eq!(replay.canvas, before);
}

#[test]
fn arrow_keys_and_history_survive_redraw() {
    // undoAfterARedrawDoesNotBringBackReplacedElements
    // editsAfterARedrawCanStillBeUndone
    let mut replay = Replay::new(BOXES);
    replay.key(InputKey::Right);
    let moved = BOXES
        .replace("A 20 20", "A 30 20")
        .replace("B 260 20", "B 270 20");
    assert_eq!(replay.source, moved);
    assert!(replay.draw(None));
    replay.history(Direction::Undo);
    assert_eq!(replay.source, BOXES);
    assert_eq!(replay.get(&class("A")).bounds.origin, Point::new(20, 20));
    replay.history(Direction::Redo);
    assert_eq!(replay.source, moved);
    replay.history(Direction::Undo);
    replay.key(InputKey::Down);
    assert!(!replay.history.can_redo());
    assert_eq!(
        replay.source,
        BOXES
            .replace("A 20 20", "A 20 30")
            .replace("B 260 20", "B 260 30")
    );
}

#[test]
fn canvas_edit_reports_and_undo_remain_after_regeneration() {
    // canvasOnlyEditsAreNoticedButRecordedMovesAndZoomAreNot
    // deletedGeneratedElementsAreNoticed
    let mut replay = Replay::new(BOXES);
    replay.key(InputKey::Plus);
    replay.key(InputKey::Right);
    assert_eq!(replay.canvas.canvas_only_edits(), []);
    let before = replay.canvas.clone();
    replay.canvas.remove(&class("A"));
    let edits = replay.canvas.canvas_only_edits();
    assert_eq!(edits[0].aspect, EditAspect::Deleted);
    replay.history.push([HistoryChange::Canvas(Command::between(
        &before,
        &replay.canvas,
        &edits,
    ))]);
    assert!(replay.draw(None));
    assert_eq!(replay.reports.last().unwrap().lost, edits);
    replay.history(Direction::Undo);
    assert_eq!(replay.get(&class("A")).bounds.origin, Point::new(30, 20));
    replay.history(Direction::Redo);
    assert!(replay.canvas.displayed().get(&class("A")).is_none());
}

#[test]
fn first_automatic_box_position_restored_after_undo() {
    let src = "classDiagram\nclass A\n";
    let mut replay = Replay::new(src);
    let before = replay.get(&class("A")).bounds;
    replay.key(InputKey::Right);
    assert!(replay.source.contains("%% @layout A "));
    replay.history(Direction::Undo);
    assert_eq!(replay.source, src);
    assert_eq!(replay.get(&class("A")).bounds, before);
}

#[test]
fn legacy_pan_absorbs_uniform_geometry_but_not_keyboard_moves() {
    let mut replay = Replay::new(BOXES);
    let before = replay.canvas.clone();
    replay.canvas.edit(&Effect::MoveElements {
        keys: vec![class("A"), class("B")],
        delta: Vector::new(40, -10),
    });
    assert_eq!(
        replay.canvas.absorb_whole_move(&before),
        Some(Vector::new(40, -10))
    );
    assert_eq!(replay.canvas.displayed(), before.displayed());
    assert_eq!(
        replay.canvas.displayed().get(&class("A")).unwrap().bounds,
        Rect::new(20, 20, 80, 30)
    );
}
