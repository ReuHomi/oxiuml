//! Inline canvas writeback changes model spans without editing unrelated text.

use oxiuml_sync::{Change, TextSlot, editable_text, write};
use oxiuml_syntax::{Diagram, NodeName, SourceText, parse};

fn edit(code: &str, name: &str, slot: TextSlot, original: &str, updated: &str) -> String {
    let source = SourceText::new(code);
    let parsed = parse(code);
    assert!(parsed.diagram.is_ok(), "{:?}", parsed.diagram);
    let target = editable_text(&source, &parsed, &NodeName::from(name), slot).unwrap();
    assert_eq!(target.text(), original);
    let change = target.change(code, updated).unwrap();
    assert!(matches!(change, Change::TextEdited(_)));
    let mut changed = code.to_owned();
    for edit in write(&source, &parsed, &[change]).unwrap() {
        edit.apply(&mut changed).unwrap();
    }
    assert!(parse(&changed).diagram.is_ok(), "{changed}");
    changed
}

#[test]
fn inline_class_alias_and_external_member_edit_the_precise_utf8_slice() {
    let code =
        "classDiagram\n    %% 😀 독립 주석\n    class A[\"Old label\"]\n    A : +String 동물  \n";
    let changed = edit(code, "A", TextSlot::ClassName, "Old label", "새 이름");
    let changed = edit(
        &changed,
        "A",
        TextSlot::Member(0),
        "+String 동물",
        "-String 새",
    );
    assert_eq!(
        changed,
        "classDiagram\n    %% 😀 독립 주석\n    class A[\"새 이름\"]\n    A : -String 새  \n"
    );
}

#[test]
fn inline_class_rename_keeps_routes_and_style_even_if_length_changes() {
    let code = "classDiagram\nclass Cat\nclass Dog\nCat --> Dog: Cat says hi\nCat : +int age\n%% @layout Cat 20 40\n%% @size Cat 120 60\n%% @font Cat 18\n%% @route Cat Dog none dependency solid 0 right:20 150,60 left:20\nstyle Cat fill:red\n";
    let changed = edit(code, "Cat", TextSlot::ClassName, "Cat", "LongerName");
    assert_eq!(
        changed,
        code.replace("Cat", "LongerName")
            .replace("LongerName says hi", "Cat says hi")
    );
    let parsed = parse(&changed);
    assert_eq!(oxiuml_sync::read(&parsed).route.len(), 1);
    let Diagram::Class(diagram) = parsed.diagram.unwrap() else {
        panic!("class diagram")
    };
    assert_eq!(diagram.classes.len(), 2);
}

#[test]
fn participant_alias_is_not_a_rename_but_its_id_is() {
    let code = "sequenceDiagram\nactor A as Old label\nparticipant B\nA->>B: B is here\nNote over A,B: B text\nactivate B\ndeactivate B\n%% @layout B 200 20\n%% @size B 80 40\n%% @font B 18\n%% @style lifeline:B stroke:blue\n";
    let changed = edit(code, "A", TextSlot::Participant, "Old label", "새 이름");
    assert_eq!(changed, code.replace("Old label", "새 이름"));
    let changed = edit(&changed, "B", TextSlot::Participant, "B", "LongName");
    assert!(changed.contains("A->>LongName: B is here"));
    assert!(changed.contains("Note over A,LongName: B text"));
    assert!(changed.contains("activate LongName\ndeactivate LongName"));
    assert!(changed.contains("%% @layout LongName 200 20"));
    assert!(changed.contains("%% @size LongName 80 40"));
    assert!(changed.contains("%% @font LongName 18"));
    assert!(changed.contains("%% @style lifeline:LongName stroke:blue"));
}

#[test]
fn implicit_boxes_get_aliases_without_breaking_references() {
    let class = "classDiagram\nA --> B\n";
    let changed = edit(class, "B", TextSlot::ClassName, "B", "Shown class");
    let Diagram::Class(model) = parse(&changed).diagram.unwrap() else {
        panic!("class")
    };
    assert_eq!(model.relations[0].to.as_str(), "B");
    assert_eq!(
        model
            .classes
            .iter()
            .find(|c| c.name.as_str() == "B")
            .unwrap()
            .label,
        "Shown class"
    );

    let sequence = "sequenceDiagram\nA->>B: Request\n";
    let changed = edit(
        sequence,
        "B",
        TextSlot::Participant,
        "B",
        "Shown participant",
    );
    let Diagram::Sequence(model) = parse(&changed).diagram.unwrap() else {
        panic!("sequence")
    };
    assert_eq!(model.participants[1].name.as_str(), "B");
    assert_eq!(model.participants[1].label, "Shown participant");
}

#[test]
fn reject_stale_and_multiline_inline_replacement() {
    let code = "classDiagram\nclass A\n";
    let target = editable_text(
        &SourceText::new(code),
        &parse(code),
        &NodeName::from("A"),
        TextSlot::ClassName,
    )
    .unwrap();
    assert!(target.change("classDiagram\nclass B\n", "C").is_err());
    assert!(target.change(code, "B\nclass C").is_err());
}

#[test]
fn ox18_rename_follows_a_note_with_wide_separators() {
    for space in ["\u{3000}", "\u{a0}", "\t", "  "] {
        let code = format!(
            "sequenceDiagram\nparticipant A\nparticipant B\nNote{space}over{space}A,{space}B: 메모 B\nNote{space}left of{space}B: 메모\n"
        );
        let changed = edit(&code, "B", TextSlot::Participant, "B", "새이름");
        assert_eq!(
            changed,
            code.replace('B', "새이름").replace("메모 새이름", "메모 B"),
            "{space:?}"
        );
    }
}
