//! Geometry and panel ports from the original sequence converter tests.
#![cfg(feature = "umlet-text")]
#![allow(clippy::many_single_char_names)] // Numeric geometry oracles use short axis names.

use oxiuml_diagram::{
    Element, ElementKey as Key, ElementKind as Kind, FixedMeasure, Layout, SkipReason, Skipped,
    StatementId as Id,
    geom::{Doc, Rect, RelPoint},
    layout,
};
use oxiuml_sync::{DirectivePoint, Directives};
use oxiuml_syntax::{
    Block, Diagram, LineType, NodeName, Participant, ParticipantKind, Placement, SequenceDiagram,
    Span, Statement, parse,
};

fn fixture(number: u8) -> &'static str {
    match number {
        6 => include_str!("../../../_ref/easy-uml/docs/contracts/examples/06-seq-basic.mmd"),
        7 => include_str!("../../../_ref/easy-uml/docs/contracts/examples/07-seq-blocks.mmd"),
        _ => unreachable!(),
    }
}
fn convert(source: &str) -> Layout {
    layout(
        &parse(source).diagram.unwrap(),
        &Directives::default(),
        None,
        &FixedMeasure,
    )
}
fn example(number: u8) -> Layout {
    convert(fixture(number))
}
#[allow(clippy::needless_pass_by_value)] // Inline key constructors keep assertions readable.
fn el(l: &Layout, key: Key) -> &Element {
    l.get(&key).unwrap_or_else(|| panic!("missing {key:?}"))
}
fn part<'a>(l: &'a Layout, name: &str) -> &'a Element {
    el(l, Key::Participant(name.into()))
}
fn life<'a>(l: &'a Layout, name: &str) -> &'a Element {
    el(l, Key::Lifeline(name.into()))
}
fn msg(l: &Layout, index: usize) -> &Element {
    el(l, Key::Message(Id(index)))
}
fn panel(e: &Element) -> String {
    e.panel.to_umlet(e.kind)
}
fn center(l: &Layout, name: &str) -> i32 {
    life(l, name).bounds.origin.x + 10
}
fn bottom(r: Rect<Doc>) -> i32 {
    r.origin.y + r.size.height
}
fn right(r: Rect<Doc>) -> i32 {
    r.origin.x + r.size.width
}
fn assert_bounds(e: &Element, [x, y, w, h]: [i32; 4]) {
    assert_eq!(e.bounds, Rect::new(x, y, w, h), "{:?}", e.key);
}
fn abs(e: &Element, i: usize) -> RelPoint {
    RelPoint::new(
        e.points[i].x + f64::from(e.bounds.origin.x),
        e.points[i].y + f64::from(e.bounds.origin.y),
    )
}
fn side(body: &Element, p: RelPoint) {
    let b = body.bounds;
    assert!(
        (p.x - f64::from(b.origin.x))
            .abs()
            .min((p.x - f64::from(right(b))).abs())
            < 1.0
    );
    assert!((f64::from(b.origin.y)..=f64::from(bottom(b))).contains(&p.y));
}
fn span() -> Span {
    let pos = oxiuml_syntax::Pos {
        line: 1,
        col: 0,
        offset: oxiuml_syntax::Utf16Offset(0),
    };
    Span {
        start: pos,
        end: pos,
    }
}
fn participant(name: &str, label: &str, kind: ParticipantKind) -> Participant {
    Participant {
        name: name.into(),
        label: label.into(),
        kind,
        declared: true,
        range: span(),
    }
}
fn model(names: &[&str], statements: Vec<Statement>) -> Diagram {
    Diagram::Sequence(SequenceDiagram {
        participants: names
            .iter()
            .map(|n| participant(n, n, ParticipantKind::Participant))
            .collect(),
        statements,
        unsupported: Vec::new(),
    })
}
fn draw(model: &Diagram) -> Layout {
    layout(model, &Directives::default(), None, &FixedMeasure)
}
fn message(from: &str, to: &str, text: &str) -> Statement {
    Statement::Message {
        from: from.into(),
        to: Some(to.into()),
        line_type: LineType::Solid,
        text: text.into(),
        range: span(),
    }
}
fn note(placement: Placement, text: &str, names: &[&str]) -> Statement {
    Statement::Note {
        placement,
        text: text.into(),
        participants: names.iter().map(|&n| NodeName::from(n)).collect(),
        range: span(),
    }
}
fn start(block: Block, text: &str) -> Statement {
    Statement::BlockStart {
        block,
        text: text.into(),
        range: span(),
    }
}
fn end(block: Block) -> Statement {
    Statement::BlockEnd {
        block,
        range: span(),
    }
}
fn divider(block: Block, text: &str) -> Statement {
    Statement::BlockDivider {
        block,
        text: text.into(),
        range: span(),
    }
}
fn activate(name: &str) -> Statement {
    Statement::Activate {
        participant: name.into(),
        range: span(),
    }
}
fn deactivate(name: &str) -> Statement {
    Statement::Deactivate {
        participant: name.into(),
        range: span(),
    }
}
fn fixed<'a>(pairs: impl IntoIterator<Item = (&'a str, i32, i32)>) -> Directives {
    Directives {
        layout: pairs
            .into_iter()
            .map(|(name, x, y)| (name.into(), DirectivePoint { x, y }))
            .collect(),
        ..Directives::default()
    }
}
fn skipped(l: &Layout, id: usize, reason: SkipReason) -> bool {
    l.skipped.contains(&Skipped::Statement {
        id: Id(id),
        span: span(),
        reason,
    })
}

#[test]
#[allow(clippy::too_many_lines)] // Keep the original table intact.
fn sequence_coordinate_table() {
    // SequenceDiagramConverterTest.example07MatchesReferenceValues, example07SkipsNothing
    let l = example(7);
    let a = |x, y| [RelPoint::new(x, 20.), RelPoint::new(y, 20.)];
    let expected = [
        (
            Key::Participant("A".into()),
            Kind::Generic,
            [20, 20, 80, 30],
            "A\ngroup=seq-A",
            None,
        ),
        (
            Key::Participant("B".into()),
            Kind::Generic,
            [180, 20, 80, 30],
            "B\ngroup=seq-B",
            None,
        ),
        (
            Key::Lifeline("A".into()),
            Kind::Generic,
            [50, 50, 20, 580],
            "bg=#e0e0e0\ngroup=seq-A",
            None,
        ),
        (
            Key::Lifeline("B".into()),
            Kind::Generic,
            [210, 50, 20, 580],
            "bg=#e0e0e0\ngroup=seq-B",
            None,
        ),
        (
            Key::Frame(Id(0)),
            Kind::Frame,
            [10, 80, 260, 80],
            "loop [매 초]\nlayer=-1",
            None,
        ),
        (
            Key::Message(Id(1)),
            Kind::Relation,
            [60, 110, 160, 30],
            "lt=->>>\nping",
            Some(a(10., 150.)),
        ),
        (
            Key::Frame(Id(3)),
            Kind::Frame,
            [10, 180, 260, 200],
            "alt [성공]\nlayer=-1",
            None,
        ),
        (
            Key::Message(Id(4)),
            Kind::Relation,
            [60, 210, 160, 30],
            "lt=->>>\nok",
            Some(a(150., 10.)),
        ),
        (
            Key::Activation(Id(5)),
            Kind::Generic,
            [50, 230, 20, 40],
            "bg=#ffffff\nlayer=1\ngroup=seq-A",
            None,
        ),
        (
            Key::Message(Id(6)),
            Kind::Relation,
            [60, 250, 160, 30],
            "lt=.>>>\nack",
            Some(a(10., 150.)),
        ),
        (
            Key::Divider(Id(8)),
            Kind::Relation,
            [0, 280, 280, 30],
            "lt=.\n[실패]",
            Some(a(10., 270.)),
        ),
        (
            Key::Message(Id(9)),
            Kind::Relation,
            [60, 330, 160, 30],
            "lt=->>>\nerror",
            Some(a(150., 10.)),
        ),
        (
            Key::Frame(Id(11)),
            Kind::Frame,
            [10, 400, 260, 80],
            "opt [선택]\nlayer=-1",
            None,
        ),
        (
            Key::Message(Id(12)),
            Kind::Relation,
            [60, 430, 160, 30],
            "lt=->>>\nretry",
            Some(a(10., 150.)),
        ),
        (
            Key::Note(Id(14)),
            Kind::Note,
            [250, 500, 80, 40],
            "메모\nbg=#ffffff\nlayer=1",
            None,
        ),
        (
            Key::Note(Id(15)),
            Kind::Note,
            [30, 560, 220, 40],
            "공통\nbg=#ffffff\nlayer=1",
            None,
        ),
    ];
    assert_eq!(l.elements().len(), expected.len());
    assert_eq!(l.skipped, []);
    for (e, (key, kind, bounds, text, points)) in l.elements().iter().zip(expected) {
        assert_eq!(e.key, key);
        assert_eq!(e.kind, kind);
        assert_bounds(e, bounds);
        assert_eq!(panel(e), text);
        assert_eq!(e.points, points.into_iter().flatten().collect::<Vec<_>>());
    }
}

#[test]
fn participants_headers_bodies_groups_and_order() {
    // example06HeaderTextsUseLabelAndActorLine, everyParticipantPartSharesOneGroup,
    // participantNameWithWhitespaceHasNoGroup, example06OrdersParticipantsAcrossAndMessagesDown,
    // example06MessageLineTypes, allHeadersShareTallestHeight, getElementsReturnsSpecs,
    // noMessagesStillDrawsShortBodies, emptyFixedAndPreviousEqualNull, sameInputGivesSameResult
    let l = example(6);
    for (name, text) in [("A", "앨리스"), ("B", "<<actor>>\nBob"), ("C", "C")] {
        assert_eq!(panel(part(&l, name)), format!("{text}\ngroup=seq-{name}"));
        assert_eq!(part(&l, name).bounds.size.height, 50);
        assert_eq!(life(&l, name).kind, Kind::Generic);
    }
    assert!(center(&l, "A") < center(&l, "B") && center(&l, "B") < center(&l, "C"));
    let mut last_y = f64::NEG_INFINITY;
    for (i, text) in [
        "lt=->>>\n안녕",
        "lt=.>>>\n응답",
        "lt=->\n비동기",
        "lt=-x\n실패",
    ]
    .into_iter()
    .enumerate()
    {
        let e = msg(&l, i);
        assert_eq!(panel(e), text);
        let y = abs(e, 0).y;
        assert!(y > last_y);
        last_y = y;
    }
    let l = example(7);
    for e in l.elements() {
        match &e.key {
            Key::Participant(n) | Key::Lifeline(n) => {
                assert!(panel(e).ends_with(&format!("group=seq-{n}")));
            }
            Key::Activation(_) => assert!(panel(e).ends_with("group=seq-A")),
            _ => assert!(e.panel.group.is_none()),
        }
    }
    let l = draw(&model(
        &["Alice Smith"],
        vec![activate("Alice Smith"), deactivate("Alice Smith")],
    ));
    assert_eq!(panel(part(&l, "Alice Smith")), "Alice Smith");
    assert_eq!(panel(life(&l, "Alice Smith")), "bg=#e0e0e0");
    assert_eq!(panel(el(&l, Key::Activation(Id(0)))), "bg=#ffffff\nlayer=1");
    let short = draw(&model(&["A", "B", "C"], vec![]));
    assert_eq!(life(&short, "A").bounds.size.height, 40);
    assert_eq!(short.elements().len(), 6);
    assert_eq!(short.skipped, []);
    assert!(std::ptr::eq(short.elements(), short.elements()));
    for i in [6, 7] {
        assert_eq!(example(i), example(i));
    }
}

#[test]
fn all_default_bounds_and_message_edges() {
    // messageEndsLieOnBodyEdges, allBoundsOnGrid, headersDoNotOverlap;
    // UmletStickingTest.example07MessagesStayOnBodiesWithNewElementsPresent (geometry).
    for i in [6, 7] {
        let diagram = parse(fixture(i)).diagram.unwrap();
        let l = draw(&diagram);
        let Diagram::Sequence(model) = diagram else {
            unreachable!()
        };
        for e in l.elements() {
            let r = e.bounds;
            assert!(
                [r.origin.x, r.origin.y, r.size.width, r.size.height]
                    .iter()
                    .all(|v| v % 10 == 0)
            );
        }
        for w in model.participants.windows(2) {
            assert!(
                right(part(&l, w[0].name.as_str()).bounds)
                    <= part(&l, w[1].name.as_str()).bounds.origin.x
            );
        }
        for (n, s) in model.statements.iter().enumerate() {
            if let Statement::Message {
                from, to: Some(to), ..
            } = s
            {
                let e = msg(&l, n);
                side(life(&l, from.as_str()), abs(e, 0));
                side(life(&l, to.as_str()), abs(e, e.points.len() - 1));
            }
        }
    }
}

#[test]
fn sequence_insert_remove_and_fixed_positions() {
    // keepsExistingParticipantsWhenOneIsAdded, middleInsertDoesNotOverlap,
    // middleInsertWithPreviousDoesNotOverlap, newFirstParticipantDoesNotOverlap,
    // removedParticipantDisappears, fixedPositionWins, fixedPositionNeedNotBeOnGrid,
    // layoutCommentFromSyncFixesParticipant, messagesStartBelowLowestHeader,
    // example07IsEqualWhenAllParticipantPositionsAreFixed.
    let prior = example(6);
    let model = parse(&format!("{}\nC->>D: 추가", fixture(6)))
        .diagram
        .unwrap();
    let after = layout(&model, &Directives::default(), Some(&prior), &FixedMeasure);
    for name in ["A", "B", "C"] {
        assert_eq!(
            part(&after, name).bounds.origin,
            part(&prior, name).bounds.origin
        );
    }
    assert!(center(&after, "D") > center(&after, "C"));
    let insert = parse("sequenceDiagram\nparticipant A\nparticipant X\nparticipant B\nparticipant C\nA->>B:\nB->>C:").diagram.unwrap();
    let old = convert("sequenceDiagram\nA->>B:\nB->>C:");
    let f = fixed([("A", 20, 20), ("B", 180, 20), ("C", 340, 20)]);
    for (directives, previous) in [(&f, None), (&Directives::default(), Some(&old))] {
        let result = layout(&insert, directives, previous, &FixedMeasure);
        let x = part(&result, "X").bounds;
        for name in ["A", "B", "C"] {
            let r = part(&result, name).bounds;
            assert!(right(x) + 40 <= r.origin.x || right(r) + 40 <= x.origin.x);
            if previous.is_none() {
                assert_eq!(r, part(&old, name).bounds);
            }
        }
    }
    let after = layout(
        &parse("sequenceDiagram\nparticipant Z\nparticipant A\nparticipant B\nA->>B:x")
            .diagram
            .unwrap(),
        &Directives::default(),
        Some(&example(7)),
        &FixedMeasure,
    );
    assert!(right(part(&after, "Z").bounds) + 40 <= part(&after, "A").bounds.origin.x);
    let after = layout(
        &parse("sequenceDiagram\nA->>B:x\nB->>A:y").diagram.unwrap(),
        &Directives::default(),
        Some(&prior),
        &FixedMeasure,
    );
    for key in [
        Key::Participant("C".into()),
        Key::Lifeline("C".into()),
        Key::Message(Id(2)),
    ] {
        assert!(after.get(&key).is_none());
    }
    let model = parse(fixture(7)).diagram.unwrap();
    for (x, y) in [(120, 80), (125, 83), (20, 100)] {
        let l = layout(
            &model,
            &fixed([("A", x, y)]),
            Some(&example(7)),
            &FixedMeasure,
        );
        assert_bounds(part(&l, "A"), [x, y, 80, 30]);
        assert_eq!(life(&l, "A").bounds.origin.y, y + 30);
        let p = abs(msg(&l, 1), 0);
        side(life(&l, "A"), p);
        assert!((p.y - f64::from(y + 110)).abs() < f64::EPSILON);
    }
    let parsed = parse(fixture(6));
    let l = layout(
        &parsed.diagram.clone().unwrap(),
        &oxiuml_sync::read(&parsed),
        None,
        &FixedMeasure,
    );
    assert_eq!(part(&l, "A").bounds.origin.x, 120);
    assert_eq!(part(&l, "A").bounds.origin.y, 20);
    assert_eq!(
        example(7).elements(),
        layout(
            &model,
            &fixed([("A", 20, 20), ("B", 180, 20)]),
            None,
            &FixedMeasure
        )
        .elements()
    );
}

#[test]
fn message_gaps_loops_and_new_text() {
    // longTextWidensGap, selfMessageIsLoopOnRightSide, selfMessageTextWidensRightGap.
    let names = ["A", "B", "C"];
    let before = draw(&model(&names, vec![message("A", "C", "x")]));
    let m = model(&names, vec![message("A", "C", &"x".repeat(40))]);
    let result = layout(&m, &Directives::default(), Some(&before), &FixedMeasure);
    assert_eq!(center(&result, "B") - center(&result, "A"), 160);
    assert_eq!(center(&result, "C") - center(&result, "B"), 280);
    let result = layout(
        &m,
        &fixed([("A", 20, 20), ("C", 340, 20)]),
        None,
        &FixedMeasure,
    );
    assert_eq!(
        result.warnings,
        [oxiuml_diagram::LayoutWarning::InsufficientFixedGap(Id(0))]
    );
    let result = draw(&model(&names, vec![message("A", "A", &"x".repeat(20))]));
    assert_bounds(msg(&result, 0), [60, 70, 60, 50]);
    assert_eq!(
        msg(&result, 0).points,
        [(10., 20.), (50., 20.), (50., 40.), (10., 40.)].map(|(x, y)| RelPoint::new(x, y))
    );
    assert_eq!(center(&result, "B") - center(&result, "A"), 260);
}

#[path = "layout_sequence/statements.rs"]
mod statements;
#[path = "layout_sequence/text.rs"]
mod text;
