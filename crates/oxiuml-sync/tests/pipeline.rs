//! Source-to-model portions of the original parser integration tests.
use oxiuml_sync::{Change, DirectivePoint, StatementTarget, Target, read, write};
use oxiuml_syntax::{Diagram, SourceText, parse};

fn apply_move(input: &str, name: &str, x: i32, y: i32) -> String {
    let mut output = input.to_owned();
    for edit in write(
        &SourceText::new(input),
        &parse(input),
        &[Change::Moved(name.into(), DirectivePoint { x, y })],
    )
    .unwrap()
    {
        edit.apply(&mut output).unwrap();
    }
    output
}

#[test]
fn moved_positions_reach_the_model() {
    // ClassPipelineTest.layoutCommentReachesConverter
    let code = "classDiagram\n%% @layout 동물 200 80\nclass 동물\n동물 <|-- 개\n";
    assert_eq!(
        read(&parse(code)).layout["동물"],
        DirectivePoint { x: 200, y: 80 }
    );
    // ClassPipelineTest.movedBoxRoundTripThroughComment
    let first = apply_move(code, "개", 300, 200);
    assert_eq!(
        read(&parse(&first)).layout["개"],
        DirectivePoint { x: 300, y: 200 }
    );
    assert_eq!(
        read(&parse(&first)).layout["동물"],
        DirectivePoint { x: 200, y: 80 }
    );
    // ClassPipelineTest.movedTwiceKeepsOneCommentAndLastPosition
    let second = apply_move(&first, "개", 40, 260);
    assert_eq!(second.matches("@layout 개 ").count(), 1);
    assert_eq!(
        read(&parse(&second)).layout["개"],
        DirectivePoint { x: 40, y: 260 }
    );
    // SequencePipelineTest.layoutCommentReachesSequenceConverter
    let code = "sequenceDiagram\n%% @layout A 120 20\nA->>B: Request\n";
    assert_eq!(
        read(&parse(code)).layout["A"],
        DirectivePoint { x: 120, y: 20 }
    );
    // SequencePipelineTest.movedParticipantRoundTripThroughComment
    let moved = apply_move(code, "B", 500, 40);
    assert_eq!(
        read(&parse(&moved)).layout["B"],
        DirectivePoint { x: 500, y: 40 }
    );
    // SaveReopenPipelineTest.movedBoxSurvivesSaveAndReopen (text round-trip only)
    let moved = apply_move("classDiagram\nclass Animal\n", "Animal", 400, 300);
    assert_eq!(
        read(&parse(&String::from_utf8(moved.into_bytes()).unwrap())).layout["Animal"],
        DirectivePoint { x: 400, y: 300 }
    );
}

#[test]
fn class_colors_reach_typed_styles() {
    // ClassPipelineTest.colorStatementReachesPanelText (panels are downstream)
    let code = "classDiagram\nclass Dog:::warm\nclassDef warm fill:#fdd\nclass Cat\nstyle Cat fill:yellow\nclass Animal\n";
    let directives = read(&parse(code));
    for (name, value) in [("Dog", "#ffdddd"), ("Cat", "yellow")] {
        assert_eq!(
            directives.style[&Target::Class(name.into())]
                .fill
                .as_ref()
                .unwrap()
                .as_str(),
            value
        );
    }
    assert!(
        !directives
            .style
            .contains_key(&Target::Class("Animal".into()))
    );
}

const SEQ: &str = "sequenceDiagram\n  participant A as 앱\n  participant S as 서버\n  A->>+S: 요청\n  alt 성공\n    S-->>A: 응답\n  else 실패\n    S-->>A: 오류\n  end\n  deactivate S\n  Note right of S: 메모\n";

fn sequence_statements_without_spans(
    code: &str,
) -> Vec<std::mem::Discriminant<oxiuml_syntax::Statement>> {
    let Diagram::Sequence(seq) = parse(code).diagram.unwrap() else {
        panic!("not a sequence diagram")
    };
    seq.statements.iter().map(std::mem::discriminant).collect()
}

#[test]
fn legacy_sequence_indices_follow_model_statements() {
    // SequenceColorsPipelineTest.numbersAreStatementPositionsAcrossAllKinds
    let text = format!(
        "{SEQ}%% @style message:0 stroke:blue\n%% @style activation:1 fill:blue\n%% @style frame:2 fill:blue\n%% @style message:3 stroke:blue\n%% @style divider:4 stroke:blue\n%% @style message:5 stroke:blue\n%% @style note:8 fill:blue\n"
    );
    let values = read(&parse(&text));
    assert_eq!(values.style.len(), 7);
    // SequenceColorsPipelineTest.skippedBlocksUseUpNumbersAndAutonumberDoesNot
    let code = "sequenceDiagram\n  autonumber\n  participant A\n  participant B\n  rect rgb(200,200,200)\n  A->>B: x\n  end\n  A->>B: y\n  Note over A,B: n\n%% @style message:1 stroke:orange\n%% @style message:3 stroke:red\n%% @style note:4 fill:yellow\n%% @style note:5 fill:red\n";
    let styles = read(&parse(code)).style;
    assert_eq!(styles.len(), 3);
    assert!(styles.contains_key(&Target::Statement(StatementTarget::Note(4))));
}

#[test]
fn sequence_colors_preserve_statement_kinds() {
    // SequenceColorsPipelineTest.styleLinesAnywhereDoNotChangeTheDrawingExceptColors
    let building = SEQ
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let indent = ["", "  ", "\t", "      "][i % 4];
            format!("{l}\n{indent}%% @style note:8 fill:yellow\n")
        })
        .collect::<Vec<_>>()
        .concat();
    let spread =
        format!("%% @style S fill:#f3dfaf,stroke:#333333\n{building}%% @style frame:2 stroke:red");
    assert_eq!(
        sequence_statements_without_spans(&spread),
        sequence_statements_without_spans(SEQ)
    );
    assert_eq!(read(&parse(&spread)).style.len(), 3);
}

#[test]
fn sequence_styles_are_typed_by_element_kind() {
    // SequenceColorsPipelineTest.colorLinesLandInPanelTextOfEachElementKind (values before panel conversion)
    let source = format!(
        "{SEQ}%% @style S fill:#f3dfaf,stroke:#333333\n%% @style lifeline:S fill:red\n%% @style activation:1 fill:blue,stroke:green\n%% @style frame:2 fill:#ccffcc\n%% @style message:0 stroke:blue,fill:red\n%% @style divider:4 stroke:orange\n%% @style note:8 fill:yellow,stroke:#336699\n"
    );
    let styles = read(&parse(&source)).style;
    for (target, fill, stroke) in [
        (
            Target::Participant("S".into()),
            Some("#f3dfaf"),
            Some("#333333"),
        ),
        (Target::Lifeline("S".into()), Some("red"), None),
        (
            Target::Statement(StatementTarget::Activation(1)),
            Some("blue"),
            Some("green"),
        ),
        (
            Target::Statement(StatementTarget::Frame(2)),
            Some("#ccffcc"),
            None,
        ),
        (
            Target::Statement(StatementTarget::Message(0)),
            None,
            Some("blue"),
        ),
        (
            Target::Statement(StatementTarget::Divider(4)),
            None,
            Some("orange"),
        ),
        (
            Target::Statement(StatementTarget::Note(8)),
            Some("yellow"),
            Some("#336699"),
        ),
    ] {
        let style = &styles[&target];
        assert_eq!(style.fill.as_ref().map(oxiuml_sync::Color::as_str), fill);
        assert_eq!(
            style.stroke.as_ref().map(oxiuml_sync::Color::as_str),
            stroke
        );
    }
    // SequenceColorsPipelineTest.participantGroupLineStaysLastWithColors (panel group ordering is downstream)
    for target in [
        Target::Participant("S".into()),
        Target::Lifeline("S".into()),
        Target::Statement(StatementTarget::Activation(1)),
    ] {
        assert!(styles.contains_key(&target));
    }
}

#[test]
fn unknown_targets_and_indices_do_not_produce_styles() {
    // SequenceColorsPipelineTest.unknownTargetsAndNumbersOutOfRangeAreIgnored
    let code = format!(
        "{SEQ}%% @style 없는참여자 fill:red\n%% @style note:99 fill:red\n%% @style message:7 stroke:red\n%% @style A B fill:red\n%% @style class:A fill:red\n"
    );
    assert_eq!(read(&parse(&code)), read(&parse(SEQ)));
}
