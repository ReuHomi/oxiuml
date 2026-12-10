use super::*;
use oxiuml_diagram::{
    StatementId,
    apply::EditAspect,
    panel::{Color, FontSize, UmletColor},
};
use oxiuml_sync::{Change, ColorChange, StatementTarget, Target};

const RED: Option<Color> = Some(Color::Named(UmletColor::Red));
const BLUE: Option<Color> = Some(Color::Named(UmletColor::Blue));
const GREEN: Option<Color> = Some(Color::Named(UmletColor::Green));

#[test]
fn only_known_changed_properties_are_written() {
    // onlyChangedAspectsOfKnownBoxesAreEdits
    let mut replay = Replay::new(BOXES);
    let before = replay.canvas.clone();
    let mut a = replay.get(&class("A")).clone();
    a.bounds.size.width = 140;
    a.panel.bg = RED;
    replay.canvas.insert(a);
    let mut new = manual(1);
    new.key = class("New");
    new.panel.fg = BLUE;
    replay.canvas.insert(new);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert!(
        matches!(&plan.changes[..], [Change::Resized(name, _), Change::Restyled(Target::Class(styled), patch)]
        if name.as_str() == "A" && styled == name && matches!(patch.fill, ColorChange::Set(_)) && patch.stroke == ColorChange::Keep)
    );
    assert_eq!(plan.canvas_only, []);
}

#[test]
fn successful_aspects_leave_only_unwritable_font_dirty() {
    // syncedKeepsOldValuesOnlyForMissedAspects
    let mut replay = Replay::new(BOXES);
    let key = class("A");
    let before = replay.canvas.clone();
    let mut a = replay.get(&key).clone();
    a.bounds.size.width = 200;
    a.bounds.size.height = 80;
    a.panel.bg = RED;
    a.panel.font_size = FontSize::new(14.5);
    replay.canvas.insert(a);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert_eq!(plan.changes.len(), 2);
    assert_eq!(replay.canvas.canvas_only_edits(), plan.canvas_only);
    assert_eq!(plan.canvas_only[0].aspect, EditAspect::Font);
    assert!(replay.source.contains("%% @size A 200 80"));
    assert!(replay.source.contains("style A fill:red"));
    assert!(!replay.source.contains("@font"));
}

#[test]
fn sequence_changes_ignore_unknown_targets_and_keep_unaffected_properties() {
    // changesKeepOnlyWhatDiffersForKnownTargets
    let source = "sequenceDiagram\n%% @style A fill:red,stroke:blue\nparticipant A\nA->>B: hi\n%% @style fill:white\nNote right of B: note\n";
    let mut replay = Replay::new(source);
    let before = replay.canvas.clone();
    let part = Key::Participant("A".into());
    let note = replay
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, Key::Note(_)))
        .unwrap()
        .key
        .clone();
    let mut participant = replay.get(&part).clone();
    participant.panel.fg = None;
    replay.canvas.insert(participant);
    let mut note = replay.get(&note).clone();
    note.panel.fg = GREEN;
    replay.canvas.insert(note);
    let mut unknown = manual(1);
    unknown.key = Key::Note(StatementId(999));
    unknown.panel.fg = BLUE;
    replay.canvas.insert(unknown);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert!(
        matches!(&plan.changes[..], [Change::Restyled(Target::Participant(_), p), Change::Restyled(Target::Statement(StatementTarget::Note(_)), n)]
        if p.fill == ColorChange::Keep && p.stroke == ColorChange::Reset && n.fill == ColorChange::Keep && matches!(n.stroke, ColorChange::Set(_)))
    );
    assert!(replay.source.contains("@style A fill:red\n"));
    assert!(
        replay
            .source
            .contains("@style fill:white,stroke:green\nNote")
    );
}

#[test]
fn canvas_only_color_does_not_mark_writable_stroke_dirty() {
    // colorsThatCannotBeWrittenStayOutOfTheSyncedColors
    // aColorThatCannotBeWrittenStaysACanvasOnlyEdit
    let mut replay = Replay::new("sequenceDiagram\nA->>B: hi\n");
    let key = Key::Message(StatementId(0));
    let before = replay.canvas.clone();
    let mut message = replay.get(&key).clone();
    message.panel.bg = RED; // A message cannot encode a fill.
    message.panel.fg = BLUE;
    replay.canvas.insert(message);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert_eq!(
        replay.source,
        "sequenceDiagram\n%% @style stroke:blue\nA->>B: hi\n"
    );
    assert_eq!(replay.canvas.canvas_only_edits(), plan.canvas_only);
    assert_eq!(plan.canvas_only[0].aspect, EditAspect::Fill);
    assert!(replay.draw(None));
    assert_eq!(replay.reports.last().unwrap().lost, plan.canvas_only);
    assert_eq!(replay.get(&key).panel.fg, BLUE);
    assert_eq!(replay.get(&key).panel.bg, None);
}

#[test]
fn class_box_styling_and_resize_survive_reparse_and_reopen() {
    // classBoxEditsGoIntoTheCodeAndSurviveRedrawsSaveAndReopen
    // backToDefaultsRemovesTheLines
    let mut replay = Replay::new(BOXES);
    let key = class("A");
    replay.style(&key, |elt| {
        elt.bounds.size.width = 160;
        elt.bounds.size.height = 90;
        elt.panel.bg = RED;
        elt.panel.font_size = FontSize::new(18.0);
    });
    assert!(replay.source.contains("%% @size A 160 90"));
    assert!(replay.source.contains("%% @font A 18"));
    assert!(replay.source.ends_with("style A fill:red\n"));
    assert_eq!(Replay::new(&replay.source).get(&key), replay.get(&key));
    replay.style(&key, |elt| {
        elt.panel.bg = None;
        elt.panel.font_size = None;
    });
    assert!(!replay.source.contains("@font"));
    assert!(!replay.source.contains("style A"));
    assert!(replay.source.contains("%% @size A 160 90"));
}

#[test]
fn left_top_corner_commits_size_before_layout_in_class_and_sequence() {
    // classCornerResizeKeepsBothPositionAndSize
    // participantCornerResizeKeepsBothPositionAndSize
    for (source, key) in [
        (BOXES, class("A")),
        (
            "sequenceDiagram\n%% @layout A 20 20\nparticipant A\nparticipant B\n",
            Key::Participant("A".into()),
        ),
    ] {
        let mut replay = Replay::new(source);
        let before = replay.get(&key).bounds;
        replay.drag(before.origin + Vector::new(1, 1), -10, -10);
        assert!(matches!(
            &replay.changes[..],
            [Change::Resized(..), Change::Moved(..)]
        ));
        assert!(replay.source.contains(&format!(
            "%% @size A {} {}",
            before.size.width + 10,
            before.size.height + 10
        )));
        assert!(replay.source.contains("%% @layout A 10 10"));
        assert_eq!(Replay::new(&replay.source).get(&key), replay.get(&key));
    }
}

#[test]
fn style_writer_uses_current_parse_and_places_new_style_after_last_style() {
    // colorAfterSaveUsesCurrentRanges
    // rapidColorEditsUseCurrentRanges
    // aNewStyleLineAfterSaveGoesAfterTheLastStyleLine
    let mut replay = Replay::new(BOXES);
    replay.style(&class("A"), |elt| elt.panel.bg = RED);
    replay.drag(body(replay.get(&class("A"))), 10, 0);
    replay.style(&class("A"), |elt| elt.panel.bg = BLUE);
    replay.style(&class("B"), |elt| elt.panel.fg = GREEN);
    replay.style(&class("A"), |elt| elt.panel.fg = RED);
    assert!(
        replay
            .source
            .ends_with("style A fill:blue,stroke:red\nstyle B stroke:green\n")
    );
    assert!(replay.source.contains("%% @layout A 30 20"));
}

#[test]
fn non_ascii_class_style_fallback_round_trips() {
    // aKoreanClassColorStaysOnTheCanvasAndKeepsTheCodeParseable (now persisted)
    // codeEditsFollowTheRulesOfTheIssue (native class versus fallback style)
    let mut replay = Replay::new("classDiagram\nclass 동물\nclass A\n");
    let key = class("동물");
    replay.style(&key, |e| e.panel.bg = BLUE);
    replay.style(&class("A"), |e| e.panel.bg = RED);
    assert!(replay.source.contains("%% @style 동물 fill:blue"));
    assert!(replay.source.contains("\nstyle A fill:red"));
    assert_eq!(replay.get(&key).panel.bg, BLUE);
}

#[test]
fn classdef_color_reset_stays_canvas_only_but_style_reset_writes() {
    let source = "classDiagram\nclass A:::warm\nclassDef warm fill:red\n";
    let mut replay = Replay::new(source);
    let key = class("A");
    let before = replay.canvas.clone();
    let mut a = replay.get(&key).clone();
    a.panel.bg = None;
    replay.canvas.insert(a);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert!(
        plan.changes
            .iter()
            .all(|change| !matches!(change, Change::Restyled(Target::Class(_), _)))
    );
    assert_eq!(
        plan.canvas_only,
        [oxiuml_diagram::apply::CanvasEdit {
            key: key.clone(),
            aspect: EditAspect::Fill,
        }]
    );

    let mut replay = Replay::new("classDiagram\nclass A\nstyle A fill:red\n");
    let before = replay.canvas.clone();
    let mut a = replay.get(&key).clone();
    a.panel.bg = None;
    replay.canvas.insert(a);
    let plan = replay.finish(&before, &Commit::default(), false);
    assert!(
        matches!(plan.changes.as_slice(), [Change::Restyled(Target::Class(_), patch)] if patch.fill == ColorChange::Reset)
    );
    assert_eq!(plan.canvas_only, []);
}

#[test]
fn ox06_reset_with_classdef_fallback_stays_canvas_only() {
    let source = "classDiagram\nclass A:::warm\nclassDef warm fill:red\nstyle A fill:blue\n";
    let mut replay = Replay::new(source);
    let key = class("A");
    assert_eq!(replay.get(&key).panel.bg, BLUE);

    let plan = replay.style(&key, |element| element.panel.bg = None);

    assert!(plan.changes.is_empty(), "default fill must not restore red");
    assert_eq!(replay.source, source);
    assert_eq!(
        plan.canvas_only,
        [oxiuml_diagram::apply::CanvasEdit {
            key: key.clone(),
            aspect: EditAspect::Fill,
        }]
    );
    assert_eq!(replay.get(&key).panel.bg, None);

    let (parsed, directives) = replay.parsed();
    let displayed = replay.canvas.displayed();
    let pinned = oxiuml_diagram::commit::pin_canvas(
        displayed,
        displayed,
        parsed.diagram.as_ref().unwrap(),
        &directives,
        &FixedMeasure,
    );
    assert!(
        pinned
            .iter()
            .all(|change| !matches!(change, Change::Restyled(..)))
    );
}

#[test]
fn participant_size_and_font_reopen_with_same_geometry() {
    // participantHeadSizeAndFontGoIntoTheCodeAndReopenTheSame
    let mut replay = Replay::new("sequenceDiagram\nparticipant Alice\nAlice->>Bob: hi\n");
    let key = Key::Participant("Alice".into());
    replay.style(&key, |e| {
        e.bounds.size.width = 210;
        e.bounds.size.height = 70;
        e.panel.font_size = FontSize::new(20.0);
    });
    assert!(replay.source.contains("%% @size Alice 210 70"));
    assert!(replay.source.contains("%% @font Alice 20"));
    assert_eq!(Replay::new(&replay.source).get(&key), replay.get(&key));
}
