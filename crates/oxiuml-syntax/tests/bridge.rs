//! Focused regressions ported from the bridge's range, prep, identifier, and location tests.

use oxiuml_syntax::{
    ClassDiagram, DiagnosticKind, Diagram, SequenceDiagram, SourceText, Statement, TokenClass,
    Utf16Offset, parse,
};

fn class(input: &str) -> ClassDiagram {
    match parse(input).diagram.unwrap() {
        Diagram::Class(diagram) => diagram,
        Diagram::Sequence(_) => panic!("expected a class diagram"),
    }
}

fn sequence(input: &str) -> SequenceDiagram {
    match parse(input).diagram.unwrap() {
        Diagram::Sequence(diagram) => diagram,
        Diagram::Class(_) => panic!("expected a sequence diagram"),
    }
}

#[test]
fn raw_ranges_with_front_matter_astral_text_and_entities() {
    let input = "---\ntitle: 🚀\n---\n\nsequenceDiagram\n  %% 🚀 note\n  A->>B: 🌏 #9829;\n";
    let source = SourceText::new(input);
    let parsed = parse(input);
    let diagram = sequence(input);
    let Statement::Message { text, range, .. } = &diagram.statements[0] else {
        panic!("expected message")
    };
    assert_eq!(text, "🌏 #9829;");
    assert_eq!(range.start.line, 7);
    assert_eq!(range.start.col, 2);
    assert_eq!(range.end.col, 18);
    assert_eq!(source.slice(*range), Some("A->>B: 🌏 #9829;"));
    assert_eq!(source.slice(parsed.comments[0].span), Some("%% 🚀 note"));
    let rocket = input.find('🚀').unwrap();
    let offset = source.utf16_offset(rocket).unwrap();
    assert_eq!(source.byte_offset(Utf16Offset(offset.0 + 1)), None);
    assert_eq!(source.position(rocket + 1), None);
}

#[test]
fn front_matter_is_ignored_and_class_member_source_is_untouched() {
    let input = "---\nnot YAML [🚀\n---\n\nclassDiagram\n  class 동물 {\n    +이름 String\n  }\n  동물 : +f(#35;) int\n  동물 <|-- 개\n";
    let text = SourceText::new(input);
    let diagram = class(input);
    assert_eq!(text.slice(diagram.relations[0].range), Some("동물 <|-- 개"));
    let members = &diagram.classes[0].members;
    assert_eq!(
        members.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["+이름 String", "+f(#35;) int"]
    );
    assert_eq!(text.slice(members[1].range), Some("동물 : +f(#35;) int"));
}

#[test]
fn private_use_literals_and_adjacent_entities_survive() {
    let input = "classDiagram\nclass Duck[\"label\u{e000}#59;\u{e001}\u{e002}\u{e003}\"] {\n  +field: string\u{e000}#59;\u{e001}\n}\nclass Goose\nDuck --> Goose : relation\u{e000}\u{e001}\n";
    let diagram = class(input);
    assert_eq!(
        diagram.classes[0].label,
        "label\u{e000}#59;\u{e001}\u{e002}\u{e003}"
    );
    assert_eq!(
        diagram.classes[0].members[0].text,
        "+field: string\u{e000}#59;\u{e001}"
    );
    assert_eq!(
        diagram.relations[0].label.as_deref(),
        Some("relation\u{e000}\u{e001}")
    );
    let shape = "\u{e000}\u{e001}\u{e002}\u{e003}";
    let input = format!(
        "sequenceDiagram\nparticipant A as participant {shape}\nparticipant B\nA->>B: message {shape} #59; ﬂ°fake¶ß\n"
    );
    let diagram = sequence(&input);
    assert_eq!(
        diagram.participants[0].label,
        format!("participant {shape}")
    );
    let Statement::Message { text, .. } = &diagram.statements[0] else {
        panic!("expected message")
    };
    assert_eq!(text, &format!("message {shape} #59; ﬂ°fake¶ß"));
}

#[test]
fn identifiers_survive_entity_protection_and_unrelated_comments() {
    for comment in ["", "%% literal \u{e000}\n", "%% @layout A#59; 10 20\n"] {
        for (left, right) in [("A#59;", "B"), ("A\u{e000}", "A\u{e002}")] {
            let input = format!(
                "classDiagram\n{comment}class `{left}`\nclass `{right}`\n`{left}` --> `{right}` : links\n"
            );
            let diagram = class(&input);
            assert_eq!(
                diagram
                    .classes
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>(),
                [left, right]
            );
            assert_eq!(diagram.relations[0].from.as_str(), left);
            assert_eq!(diagram.relations[0].to.as_str(), right);
            let input = format!(
                "sequenceDiagram\n{comment}participant {left}\nparticipant {right}\n{left}->>{right}: call\n"
            );
            let diagram = sequence(&input);
            assert!(diagram.participants.iter().all(|p| p.declared));
            assert_eq!(
                diagram
                    .participants
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>(),
                [left, right]
            );
            let Statement::Message { from, to, .. } = &diagram.statements[0] else {
                panic!("expected message")
            };
            assert_eq!(from.as_str(), left);
            assert_eq!(to.as_ref().unwrap().as_str(), right);
        }
    }
}

#[test]
fn exhausted_private_use_markers_are_a_typed_error() {
    let all: String = ('\u{e000}'..='\u{f8ff}').collect();
    let errors = parse(&format!("classDiagram\n{all}")).diagram.unwrap_err();
    assert_eq!(errors[0].kind, DiagnosticKind::EntityMarkersExhausted);
    assert!(errors[0].span.is_none());
}

#[test]
fn comments_use_ecmascript_edge_space_and_utf16_spans() {
    let input = "classDiagram\n\u{feff}\u{a0}\u{2007}\t%% 🚀 note\u{202f}\u{3000}\u{feff}\n\u{feff}%%{init: {}}%%\n\u{85}%% not a bridge comment\n\u{1680}%% keep\u{200a}\n";
    let source = SourceText::new(input);
    let parsed = parse(input);
    assert_eq!(parsed.comments.len(), 2);
    let first = &parsed.comments[0];
    assert_eq!(first.text, "%% 🚀 note");
    assert_eq!(source.slice(first.span), Some(first.text.as_str()));
    assert_eq!(
        (
            first.span.start.line,
            first.span.start.col,
            first.span.start.offset
        ),
        (2, 4, Utf16Offset(17))
    );
    assert_eq!(
        (
            first.span.end.line,
            first.span.end.col,
            first.span.end.offset
        ),
        (2, 14, Utf16Offset(27))
    );
    assert_eq!(source.slice(parsed.comments[1].span), Some("%% keep"));
}

#[test]
fn crlf_is_rejected_without_losing_comments() {
    let parsed = parse("classDiagram\r\n  %% keep\r\n  class A\r\n");
    assert_eq!(parsed.comments[0].text, "%% keep");
    let errors = parsed.diagram.unwrap_err();
    assert_eq!(errors[0].kind, DiagnosticKind::InvalidLineEnding);
    assert!(errors[0].span.is_none());
}

#[test]
fn error_range_uses_original_lines_even_after_entity_and_front_matter() {
    let input = "---\ntitle: 🚀\n---\n\nclassDiagram\n  class `A#59;`\n  `A#59;` <|-\n";
    let errors = parse(input).diagram.unwrap_err();
    let error = &errors[0];
    assert_eq!(error.kind, DiagnosticKind::Syntax);
    assert_eq!(error.expected, [TokenClass::Line, TokenClass::DottedLine]);
    assert_eq!(error.found, Some(TokenClass::Minus));
    let span = error.span.unwrap();
    assert_eq!(span.start.line, 7);
    assert_eq!(SourceText::new(input).slice(span), Some("<|"));
}

#[test]
fn class_duplicate_relations_namespace_and_inline_members_keep_spans() {
    let input = "classDiagram\n  namespace Zoo {\n    class Animal {\n      +String name\n    }\n    class Keeper\n  }\n  Keeper --> Animal\n  Keeper --> Animal\n  class C { +x }\n  Animal : +eat() void\n  style Animal fill:#f9f\n";
    let source = SourceText::new(input);
    let diagram = class(input);
    assert_eq!(
        diagram
            .relations
            .iter()
            .map(|r| r.range.start.line)
            .collect::<Vec<_>>(),
        [8, 9]
    );
    assert_eq!(
        source.slice(diagram.namespaces[0].range),
        Some(
            "namespace Zoo {\n    class Animal {\n      +String name\n    }\n    class Keeper\n  }"
        )
    );
    let animal = &diagram.classes[0];
    assert_eq!(
        source.slice(animal.range.head.unwrap()),
        Some("class Animal")
    );
    assert_eq!(
        source.slice(animal.range.statement.unwrap()),
        Some("class Animal {\n      +String name\n    }")
    );
    assert_eq!(source.slice(animal.members[0].range), Some("+String name"));
    assert_eq!(
        source.slice(animal.members[1].range),
        Some("Animal : +eat() void")
    );
    assert_eq!(
        source.slice(diagram.styles[0].range),
        Some("style Animal fill:#f9f")
    );
    assert_eq!(
        source.slice(diagram.classes[2].members[0].range),
        Some("+x")
    );
}

#[test]
fn sequence_control_and_message_spans_are_statement_lines() {
    let input = "sequenceDiagram\n  participant A as Alice\n  A->>B: hi\n  loop every 1s\n    B-->>A: ok\n  end\n  alt yes\n    A->>B: go\n  else no\n    A-xB: stop\n  end\n";
    let source = SourceText::new(input);
    let diagram = sequence(input);
    assert_eq!(
        diagram
            .statements
            .iter()
            .map(|s| source.slice(s.span()).unwrap())
            .collect::<Vec<_>>(),
        [
            "A->>B: hi",
            "loop every 1s",
            "B-->>A: ok",
            "end",
            "alt yes",
            "A->>B: go",
            "else no",
            "A-xB: stop",
            "end"
        ]
    );
}
