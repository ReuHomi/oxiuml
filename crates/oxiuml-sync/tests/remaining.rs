//! Additional parity cases for Unicode, typed targets and edit errors.
use oxiuml_sync::{
    Change, Color, ColorChange, DirectivePoint, DirectiveSize, FontSize, StatementTarget,
    StyleChange, SyncError, Target, read, write,
};
use oxiuml_syntax::{SourceText, parse};

fn apply(input: &str, changes: &[Change]) -> Result<String, SyncError> {
    let mut out = input.to_owned();
    for edit in write(&SourceText::new(input), &parse(input), changes)? {
        edit.apply(&mut out)?;
    }
    Ok(out)
}
fn moved() -> Change {
    Change::Moved("A".into(), DirectivePoint { x: 50, y: 80 })
}
fn sized() -> Change {
    Change::Resized(
        "A".into(),
        DirectiveSize {
            width: 200,
            height: 60,
        },
    )
}
fn target() -> Target {
    Target::Class("A".into())
}
fn red(target: Target) -> Change {
    Change::Restyled(
        target,
        StyleChange {
            fill: ColorChange::Set(Color::parse("red").unwrap()),
            stroke: ColorChange::Keep,
        },
    )
}

#[test]
fn comment_spaces_are_ecmascript_edge_spaces() {
    // CommentSpaceTest.spacesAreExactlyThoseOfJavaScript
    for space in [
        '\t', '\u{b}', '\u{c}', ' ', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}',
        '\u{2003}', '\u{2004}', '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}',
        '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
    ] {
        let code = format!("classDiagram\n{space}%% @layout A 10 20{space}\nclass A\n");
        assert_eq!(
            apply(&code, &[moved()]).unwrap(),
            code.replace("10 20", "50 80"),
            "{space:?}"
        );
    }
    for nonspace in ['\u{0085}', '\u{180e}', '\u{200b}', '\u{2060}'] {
        let code = format!("classDiagram\n{nonspace}%% @layout A 10 20\nclass A\n");
        let written = apply(&code, &[moved()]).unwrap();
        assert!(written.contains("%% @layout A 50 80\n"));
        assert!(written.contains(&format!("{nonspace}%% @layout A 10 20\n")));
    }
}

#[test]
fn edge_spaces_are_preserved_without_reinterpreting_inner_spaces() {
    // CommentSpaceTest.onlyNonAsciiSpacesAtTheEdgesBecomeAsciiSpaces
    let code = "classDiagram\n\u{a0}\u{3000}%% @layout A 10 20\u{feff}\u{a0}\nclass A\n";
    assert_eq!(
        apply(code, &[moved()]).unwrap(),
        code.replace("10 20", "50 80")
    );
    let code = "classDiagram\n\u{a0}%% @layout A\u{a0}10 20\nclass A\n";
    assert_eq!(
        apply(code, &[moved()]).unwrap(),
        format!(
            "classDiagram\n%% @layout A 50 80\n{}",
            &code["classDiagram\n".len()..]
        )
    );
}

#[test]
fn unicode_layout_roundtrip() {
    // CommentSpaceTest.anIndentedLayoutLineIsUpdatedInPlace
    // UnicodeIndentBridgeTest.anIndentedLayoutLineIsUpdatedOnce
    let code = "classDiagram\n\u{a0}%% @layout A 10 20\n%% @layout B 100 100\nclass A\nclass B\n";
    let written = apply(code, &[moved()]).unwrap();
    assert_eq!(written, code.replace("A 10 20", "A 50 80"));
    assert_eq!(written.matches("%% @layout A ").count(), 1);
    let d = read(&parse(&written));
    assert_eq!(d.layout["A"], DirectivePoint { x: 50, y: 80 });
    assert_eq!(d.layout["B"], DirectivePoint { x: 100, y: 100 });
}

#[test]
fn unicode_size_and_font_roundtrip() {
    // CommentSpaceTest.indentedSizeAndFontLinesAreUpdatedAndRemoved
    let code = "classDiagram\n\u{a0}%% @size A 100 50\u{a0}\n\u{2003}%% @font A 18\nclass A\n";
    assert_eq!(read(&parse(code)).font[&target()], FontSize(18));
    assert_eq!(
        apply(code, &[sized()]).unwrap(),
        code.replace("100 50", "200 60")
    );
    assert_eq!(
        apply(code, &[Change::FontChanged(target(), FontSize(24))]).unwrap(),
        code.replace("@font A 18", "@font A 24")
    );
    assert_eq!(
        apply(code, &[Change::FontChanged(target(), FontSize::default())]).unwrap(),
        code.replace("\u{2003}%% @font A 18\n", "")
    );
    // UnicodeIndentBridgeTest.anIndentedSizeLineIsUpdatedOnce
    for space in ['\u{a0}', '\u{3000}', '\u{2003}', '\u{feff}'] {
        let code = format!("classDiagram\n{space}%% @size A 100 50{space}\nclass A\n");
        let written = apply(&code, &[sized()]).unwrap();
        assert_eq!(written, code.replace("100 50", "200 60"));
        assert_eq!(written.matches("%% @size A ").count(), 1);
        // oxiuml-syntax trims Rust whitespace and does not return BOM-indented comments.
        if space != '\u{feff}' {
            assert_eq!(
                read(&parse(&written)).size["A"],
                DirectiveSize {
                    width: 200,
                    height: 60
                }
            );
        }
    }
}

#[test]
fn only_supported_targets_receive_their_colors() {
    // SequenceStylesTest.keysAndTargetsMapBothWays (typed target variants replace string keys).
    let code = "sequenceDiagram\nparticipant S\nS->>+S: act\nalt a\nelse b\nend\ndeactivate S\nNote over S: msg\n";
    for (label, target, allow_fill) in [
        ("S", Target::Participant("S".into()), true),
        ("lifeline:S", Target::Lifeline("S".into()), true),
        (
            "message:0",
            Target::Statement(StatementTarget::Message(0)),
            false,
        ),
        (
            "activation:1",
            Target::Statement(StatementTarget::Activation(1)),
            true,
        ),
        (
            "frame:2",
            Target::Statement(StatementTarget::Frame(2)),
            true,
        ),
        (
            "divider:3",
            Target::Statement(StatementTarget::Divider(3)),
            false,
        ),
        ("note:6", Target::Statement(StatementTarget::Note(6)), true),
    ] {
        let styled = format!("{code}%% @style {label} fill:blue,stroke:red\n");
        let values = read(&parse(&styled));
        assert_eq!(values.style.len(), 1, "{label}");
        let style = &values.style[&target];
        assert_eq!(style.fill.is_some(), allow_fill);
        assert_eq!(style.stroke.as_ref().unwrap().as_str(), "red");
    }
    for label in [
        "A B",
        "class:S",
        "relation:0",
        "participant:",
        "lifeline:A B",
    ] {
        assert!(
            read(&parse(&format!("{code}%% @style {label} fill:red\n")))
                .style
                .is_empty(),
            "{label}"
        );
    }
}

#[test]
fn invalid_changes_can_be_reported_separately() {
    // CanvasStylesTest.whatCannotBeWrittenIsMissedAndTheRestIsWritten
    let code = "classDiagram\nclass A\nstyle A fill:#111\n";
    assert!(Color::parse("rgb(1,2,3)").is_none());
    assert!("14.5".parse::<i32>().is_err());
    assert_eq!(
        apply(code, &[sized()]).unwrap(),
        "classDiagram\n%% @size A 200 60\nclass A\nstyle A fill:#111\n"
    );
}

#[test]
fn stale_style_does_not_prevent_a_separate_box_edit() {
    // CanvasStylesTest.colorsAreMissedWhenTheCodeChangedSinceItWasParsed
    let old = parse("classDiagram\nclass A\nstyle A fill:#111\n");
    let code = "classDiagram\n%% typed\nclass A\nstyle A fill:#111\n";
    assert_eq!(
        write(&SourceText::new(code), &old, &[red(target())]),
        Err(SyncError::StaleParse)
    );
    assert_eq!(
        apply(code, &[sized()]).unwrap(),
        "classDiagram\n%% @size A 200 60\n%% typed\nclass A\nstyle A fill:#111\n"
    );
}
