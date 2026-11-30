use super::*;
use oxiuml_diagram::{
    commit::{reset_routes, route},
    geom::Grid,
};
use oxiuml_sync::{Change, Side};

fn line_key(replay: &Replay) -> Key {
    replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, Key::Relation(_)))
        .unwrap()
        .key
        .clone()
}

fn route_text(replay: &Replay) -> &str {
    replay
        .source
        .lines()
        .find(|line| line.starts_with("%% @route "))
        .unwrap()
}

#[allow(clippy::cast_possible_truncation)] // Generated class route coordinates are integral.
fn point(e: &Element, i: usize) -> Point<Doc> {
    e.bounds.origin + Vector::new(e.points[i].x as i32, e.points[i].y as i32)
}

fn bend(replay: &mut Replay) {
    let key = line_key(replay);
    let start = point(replay.get(&key), 0) + Vector::new(40, 0);
    replay.drag(start, 0, 30);
}

#[test]
fn bent_route_is_written_once_and_bends_stay_absolute() {
    // aBendGoesIntoTheCodeSurvivesMovesAndReopensTheSame
    // resizingABoxKeepsTheBends
    let mut replay = Replay::new(ROUTE);
    bend(&mut replay);
    assert_eq!(
        route_text(&replay),
        "%% @route A B none dependency solid 0 right:20 140,70 left:20"
    );
    let line = line_key(&replay);
    assert_eq!(point(replay.get(&line), 1), Point::new(140, 70));
    replay.drag(body(replay.get(&class("A"))), -20, 0);
    assert_eq!(
        route_text(&replay),
        "%% @route A B none dependency solid 0 right:20 140,70 left:20"
    );
    let mut right_edge = replay.get(&class("A")).bounds.origin;
    right_edge.x += replay.get(&class("A")).bounds.size.width - 1;
    right_edge.y += 10;
    replay.drag(right_edge, 10, 0);
    assert_eq!(point(replay.get(&line), 1), Point::new(140, 70));
    assert_eq!(replay.get(&line).points.len(), 3);
    assert_eq!(Replay::new(&replay.source).get(&line), replay.get(&line));
}

#[test]
fn moving_or_detaching_endpoint_keeps_the_original_box() {
    // anEndpointMovedAlongTheBoxIsKeptWithoutBends
    // aDetachedEndpointIsAttachedToTheNearestSide
    // aVerticallyDetachedEndpointAttachesAgain
    let mut replay = Replay::new(ROUTE);
    let line = line_key(&replay);
    let first = point(replay.get(&line), 0);
    replay.drag(first, 0, 10);
    assert_eq!(
        route_text(&replay),
        "%% @route A B none dependency solid 0 right:30 left:20"
    );
    let first = point(replay.get(&line), 0);
    replay.drag(first, -70, -50);
    assert_eq!(
        route_text(&replay),
        "%% @route A B none dependency solid 0 top:10 left:20"
    );
    assert_eq!(point(replay.get(&line), 0), Point::new(30, 20));
    replay.drag(Point::new(30, 20), 0, -30);
    assert_eq!(point(replay.get(&line), 0), Point::new(30, 20));
    assert_eq!(replay.get(&line).points.len(), 2);
}

#[test]
fn box_move_keeps_automatic_route() {
    // movingABoxDoesNotWriteARoute
    let mut replay = Replay::new(ROUTE);
    replay.drag(body(replay.get(&class("A"))), 0, 20);
    assert_eq!(replay.source, ROUTE.replace("A 20 20", "A 20 40"));
    assert!(!replay.source.contains("@route"));
}

#[test]
fn straighten_bend_removes_the_saved_route_and_reset_menu_does_too() {
    // theResetMenuGoesBackToTheAutomaticRoute
    let mut replay = Replay::new(ROUTE);
    bend(&mut replay);
    let line = line_key(&replay);
    let (_, directives) = replay.parsed();
    let changes = reset_routes(std::slice::from_ref(&line), &directives);
    assert!(matches!(changes.as_slice(), [Change::RouteReset(_)]));
    let (parsed, _) = replay.parsed();
    let mut reset = replay.source.clone();
    for edit in write(&SourceText::new(&reset), &parsed, &changes).unwrap() {
        edit.apply(&mut reset).unwrap();
    }
    assert_eq!(reset, ROUTE);
    // A direct release which straightens a saved bend invokes the same automatic-equality rule.
    let bend_point = point(replay.get(&line), 1);
    replay.drag(bend_point, 0, -30);
    assert_eq!(replay.source, ROUTE);
    assert_eq!(replay.get(&line).points.len(), 2);
}

#[test]
fn ordinal_and_arrow_change_are_keyed() {
    // sameRelationsAreToldApartByOrdinalAndAChangedArrowIsANewRelation
    // changingAnArrowDoesNotCopyCanvasColorToTheNewRelation
    let src = ROUTE.to_owned() + "A --> B\n";
    let mut replay = Replay::new(&src);
    let lines: Vec<_> = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .filter_map(|e| match &e.key {
            Key::Relation(id) => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        lines.iter().map(|id| id.ordinal).collect::<Vec<_>>(),
        [0, 1]
    );
    let chosen = Key::Relation(lines[1].clone());
    replay.style(&chosen, |e| {
        e.panel.fg = Some(oxiuml_diagram::panel::Color::Named(
            oxiuml_diagram::panel::UmletColor::Red,
        ));
    });
    assert!(
        replay
            .source
            .contains("%% @style A B none dependency solid 1 stroke:red")
    );
    assert!(
        route(
            replay.canvas.displayed(),
            replay.canvas.displayed(),
            &lines[0]
        )
        .is_some()
    );
    replay.source = replay
        .source
        .replacen("A --> B\nA --> B", "A --> B\nA ..> B", 1);
    assert!(replay.draw(None));
    assert!(replay.canvas.displayed().get(&chosen).is_none());
    assert!(
        replay
            .canvas
            .displayed()
            .elements()
            .iter()
            .filter(|e| matches!(e.key, Key::Relation(_)))
            .all(|e| e.panel.fg.is_none())
    );
}

#[test]
fn font_and_color_of_another_relation_survive_writeback() {
    // bendingOneLineKeepsTheFontSizeOfAnotherLine
    // editingAnotherRouteKeepsTheRelationColorAndTheDiscardWarning (persistable style is no longer dirty)
    let src = ROUTE.to_owned() + "%% @layout C 20 220\n%% @layout D 260 220\nC --> D\n";
    let mut replay = Replay::new(&src);
    let other = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(&e.key, Key::Relation(id) if id.from.as_str() == "C"))
        .unwrap()
        .key
        .clone();
    replay.style(&other, |e| {
        e.panel.font_size = oxiuml_diagram::panel::FontSize::new(22.0);
        e.panel.fg = Some(oxiuml_diagram::panel::Color::Named(
            oxiuml_diagram::panel::UmletColor::Blue,
        ));
    });
    bend(&mut replay);
    assert!(
        replay
            .source
            .contains("%% @font C D none dependency solid 0 22")
    );
    assert!(
        replay
            .source
            .contains("%% @style C D none dependency solid 0 stroke:blue")
    );
    assert_eq!(replay.canvas.canvas_only_edits(), []);
    assert_eq!(Replay::new(&replay.source).get(&other), replay.get(&other));
}

#[test]
fn off_grid_layout_is_kept_and_anchors_are_on_the_in_model_boxes() {
    // anOffGridLayoutIsKeptOnSaveAndLinesStayOnTheBoxes (no save UI in P5)
    let source = ROUTE.replace("A 20 20", "A 23 27");
    let mut replay = Replay::new(&source);
    replay.view.grid = Grid::new(12).unwrap();
    let key = line_key(&replay);
    let Key::Relation(id) = key else {
        unreachable!()
    };
    let saved = route(replay.canvas.displayed(), replay.canvas.displayed(), &id).unwrap();
    assert_eq!(saved.from.side, Side::Right);
    assert_eq!(replay.source, source);
    assert_eq!(replay.get(&class("A")).bounds.origin, Point::new(23, 27));
    assert_eq!(point(replay.get(&Key::Relation(id)), 0).x, 103);
}
