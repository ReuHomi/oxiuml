use super::*;

#[test]
fn sequence_activations() {
    // nestedActivationsCloseInReverseOrder, activationWithoutMessagesStaysInsideLifeline.
    let l = draw(&model(
        &["A", "B", "C"],
        vec![
            message("A", "B", "a"),
            activate("B"),
            message("B", "B", "b"),
            activate("B"),
            message("B", "A", "c"),
            deactivate("B"),
            message("B", "A", "d"),
            deactivate("B"),
        ],
    ));
    assert_bounds(el(&l, Key::Activation(Id(1))), [210, 90, 20, 120]);
    assert_bounds(el(&l, Key::Activation(Id(3))), [220, 130, 20, 40]);
    assert_bounds(life(&l, "B"), [210, 50, 20, 200]);
    assert_eq!(l.skipped, []);
    for ss in [
        vec![activate("A")],
        vec![activate("A"), deactivate("A")],
        vec![activate("A"), activate("A")],
    ] {
        let l = draw(&model(&["A", "B"], ss));
        for e in l
            .elements()
            .iter()
            .filter(|e| matches!(e.key, Key::Activation(_)))
        {
            assert!(bottom(e.bounds) <= bottom(life(&l, "A").bounds));
        }
        assert_eq!(bottom(life(&l, "A").bounds), bottom(life(&l, "B").bounds));
    }
}

#[test]
fn nested_unclosed_and_long_frames() {
    // nestedFramesIncludeInnerFrameAndReferencedHeads, unclosedActivationsAndFramesFinishAtFinalCursor,
    // longFrameTitleWidensFrameAndDivider.
    let names = ["A", "B", "C"];
    let frame = |id| Key::Frame(Id(id));
    let l = draw(&model(
        &names,
        vec![
            start(Block::Alt, "성공"),
            message("A", "B", "x"),
            start(Block::Loop, "반복"),
            message("B", "C", "y"),
            end(Block::Loop),
            end(Block::Alt),
        ],
    ));
    assert_bounds(el(&l, frame(0)), [10, 80, 430, 180]);
    assert_eq!(panel(el(&l, frame(0))), "alt [성공]\nlayer=-1");
    assert_bounds(el(&l, frame(2)), [170, 160, 260, 80]);
    assert_eq!(panel(el(&l, frame(2))), "loop [반복]\nlayer=-1");
    assert_bounds(msg(&l, 1), [60, 110, 160, 30]);
    assert_bounds(msg(&l, 3), [220, 190, 160, 30]);
    assert_bounds(life(&l, "A"), [50, 50, 20, 240]);
    assert_eq!(l.skipped, []);
    let l = draw(&model(&names, vec![start(Block::Alt, ""), activate("A")]));
    assert_bounds(el(&l, frame(0)), [10, 80, 100, 40]);
    assert_bounds(el(&l, Key::Activation(Id(1))), [50, 120, 20, 20]);
    let l = draw(&model(
        &names,
        vec![
            start(Block::Loop, ""),
            activate("A"),
            message("A", "B", "x"),
        ],
    ));
    assert_bounds(el(&l, frame(0)), [10, 80, 260, 80]);
    assert_bounds(el(&l, Key::Activation(Id(1))), [50, 120, 20, 30]);
    let l = draw(&model(
        &names,
        vec![
            start(Block::ParOver, &"x".repeat(45)),
            divider(Block::Par, ""),
            end(Block::Par),
        ],
    ));
    assert_bounds(el(&l, frame(0)), [10, 80, 550, 80]);
    let d = el(&l, Key::Divider(Id(1)));
    assert_bounds(d, [0, 100, 570, 30]);
    assert_eq!(panel(d), "lt=.");
    assert_eq!(
        d.points,
        [RelPoint::new(10., 20.), RelPoint::new(560., 20.)]
    );
}

#[test]
fn typed_skipped_statements_do_not_advance_row() {
    // rectDoesNotDrawOrMoveCursor, unmatchedDeactivationBlockEndAndDividerAreSkipped,
    // skipsNoteIfAnyParticipantIsUnknown, skippedNoteDoesNotNarrowTheFrame, plus #137.
    let names = ["A", "B", "C"];
    let l = draw(&model(
        &names,
        vec![
            start(Block::Rect, "rgb(0,0,0)"),
            message("A", "B", "x"),
            end(Block::Rect),
        ],
    ));
    assert!(skipped(&l, 0, SkipReason::UnsupportedBlock));
    assert!(skipped(&l, 2, SkipReason::UnsupportedBlock));
    assert!(l.get(&Key::Frame(Id(0))).is_none());
    assert_bounds(msg(&l, 1), [60, 70, 160, 30]);
    let l = draw(&model(
        &names,
        vec![
            deactivate("A"),
            end(Block::Loop),
            divider(Block::Alt, "다른 갈래"),
            activate("Z"),
        ],
    ));
    assert_eq!(l.skipped.len(), 4);
    for i in 0..3 {
        assert!(skipped(&l, i, SkipReason::UnmatchedStatement));
    }
    assert!(skipped(&l, 3, SkipReason::UnknownParticipant));
    assert_eq!(l.elements().len(), 6);
    assert_bounds(life(&l, "A"), [50, 50, 20, 40]);
    let unknown = note(Placement::Over, "미등록", &["A", "Z"]);
    let no_dest = Statement::Message {
        from: "A".into(),
        to: None,
        line_type: LineType::Other(33),
        text: String::new(),
        range: span(),
    };
    let l = draw(&model(
        &names,
        vec![unknown.clone(), no_dest, message("A", "B", "x")],
    ));
    assert!(skipped(&l, 0, SkipReason::UnknownParticipant));
    assert!(skipped(&l, 1, SkipReason::MissingDestination));
    assert_bounds(msg(&l, 2), [60, 70, 160, 30]);
    let l = draw(&model(
        &names,
        vec![
            start(Block::Alt, ""),
            unknown,
            message("A", "C", "x"),
            end(Block::Alt),
        ],
    ));
    assert_bounds(el(&l, Key::Frame(Id(0))), [10, 80, 420, 80]);
}

#[test]
fn note_coordinates_and_spacing() {
    // firstParticipantMovesRightForLeftNote, rightNoteWidensOnlyAdjacentGap,
    // overNoteRoundsWidthForOneParticipantAndCentersWideTextOverMany,
    // fixedFirstParticipantLeavesLeftNoteAtNegativeX, noteAndMessageSpacingAreAppliedInStatementOrder.
    let a = ["A", "B"];
    let names = ["A", "B", "C"];
    let n = Key::Note(Id(0));
    let left = note(Placement::LeftOf, "긴 메모 글자", &["A"]);
    let m = model(&a, vec![left, message("A", "B", "m")]);
    let l = draw(&m);
    assert_eq!(center(&l, "A"), 150);
    assert_eq!(center(&l, "B"), 310);
    assert_bounds(el(&l, n.clone()), [20, 80, 100, 40]);
    assert_bounds(msg(&l, 1), [150, 130, 160, 30]);
    assert_bounds(life(&l, "A"), [140, 50, 20, 140]);
    let l = layout(&m, &fixed([("A", 20, 20)]), None, &FixedMeasure);
    assert_bounds(part(&l, "A"), [20, 20, 80, 30]);
    assert_bounds(el(&l, n.clone()), [-70, 80, 100, 40]);
    let l = draw(&model(
        &names,
        vec![note(Placement::RightOf, "열글자짜리메모입니다", &["A"])],
    ));
    assert_bounds(part(&l, "B"), [210, 20, 80, 30]);
    assert_bounds(part(&l, "C"), [370, 20, 80, 30]);
    assert_bounds(el(&l, n.clone()), [90, 80, 130, 40]);
    let l = draw(&model(&a, vec![note(Placement::Over, "123456", &["A"])]));
    assert_bounds(el(&l, n.clone()), [10, 80, 100, 40]);
    let l = draw(&model(
        &names,
        vec![note(Placement::Over, &"x".repeat(40), &["C", "A", "B"])],
    ));
    assert_bounds(el(&l, n), [10, 80, 430, 40]);
    let n = note(Placement::RightOf, &"x".repeat(19), &["A"]);
    let s = message("A", "C", &"x".repeat(40));
    for (ss, last) in [(vec![n.clone(), s.clone()], 160), (vec![s, n], 280)] {
        let l = draw(&model(&names, ss));
        assert_eq!(center(&l, "B") - center(&l, "A"), 280);
        assert_eq!(center(&l, "C") - center(&l, "B"), last);
    }
}

#[test]
fn note_text_and_guards() {
    // noteLineBreaksSetHeightAndPanelText, noteAndBlockLabelsEscapeUserText.
    for (src, h, body) in [
        ("첫 줄<br/>둘째 줄", 60, "첫 줄\n둘째 줄"),
        ("가<BR>나<br />다\n라", 100, "가\n나\n다\n라"),
    ] {
        let l = draw(&model(
            &["A", "B"],
            vec![note(Placement::Over, src, &["A"])],
        ));
        let n = el(&l, Key::Note(Id(0)));
        assert_bounds(n, [20, 80, 80, h]);
        assert_eq!(panel(n), format!("{body}\nbg=#ffffff\nlayer=1"));
    }
    let l = draw(&model(
        &["A", "B"],
        vec![
            start(Block::Alt, "<<x>>"),
            divider(Block::Alt, "<<x>>"),
            note(Placement::RightOf, "<<x>><br>bg=red", &["B"]),
            end(Block::Alt),
        ],
    ));
    assert_eq!(
        panel(el(&l, Key::Frame(Id(0)))),
        "alt [\\<<x\\>>]\nlayer=-1"
    );
    assert_eq!(panel(el(&l, Key::Divider(Id(1)))), "lt=.\n[\\<<x\\>>]");
    assert_eq!(
        panel(el(&l, Key::Note(Id(2)))),
        "\\<<x\\>>\n bg=red\nbg=#ffffff\nlayer=1"
    );
    assert_bounds(el(&l, Key::Frame(Id(0))), [170, 80, 180, 160]);
}
