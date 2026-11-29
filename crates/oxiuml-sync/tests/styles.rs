//! Original color behavior, extension writes, and parser bridge parity.
use oxiuml_sync::{
    Change, Color, ColorChange, DirectivePoint, DirectiveSize, FontSize, StatementTarget,
    StyleChange, SyncError, Target, read, write,
};
use oxiuml_syntax::{SourceText, parse};

fn edited(code: &str, changes: &[Change]) -> Result<String, SyncError> {
    let mut result = code.to_owned();
    for edit in write(&SourceText::new(code), &parse(code), changes)? {
        edit.apply(&mut result)?;
    }
    Ok(result)
}
fn set(value: &str) -> ColorChange {
    ColorChange::Set(Color::parse(value).unwrap())
}
fn patch(fill: ColorChange, stroke: ColorChange) -> StyleChange {
    StyleChange { fill, stroke }
}
fn fill(target: Target, color: &str) -> Change {
    Change::Restyled(target, patch(set(color), ColorChange::Keep))
}
fn class(name: &str) -> Target {
    Target::Class(name.into())
}
fn head(name: &str) -> Target {
    Target::Participant(name.into())
}
fn stmt(target: StatementTarget) -> Target {
    Target::Statement(target)
}
fn reset(target: Target) -> Change {
    Change::Restyled(target, patch(ColorChange::Reset, ColorChange::Keep))
}
fn colors(code: &str, target: &Target) -> (Option<String>, Option<String>) {
    let parsed = parse(code);
    assert!(parsed.diagram.is_ok(), "{code}\n{:?}", parsed.diagram);
    let s = read(&parsed).style.remove(target).unwrap_or_default();
    (
        s.fill.map(|c| c.to_string()),
        s.stroke.map(|c| c.to_string()),
    )
}
fn expected(a: Option<&str>, b: Option<&str>) -> (Option<String>, Option<String>) {
    (a.map(str::to_owned), b.map(str::to_owned))
}

#[test]
fn color_names() {
    // ClassStylesTest.umletColorsBecomeCssColors; SequenceStylesTest.colorValuesBecomeUmletColors
    // SequenceStylesTest.onlyColorsUmletReadsAreValid; ClassStylesTest.valuesThatWouldBreakTheStyleLineAreRejected
    for (raw, css) in [
        ("RED", "red"),
        ("DARK_GRAY", "darkgray"),
        ("light_gray", "lightgray"),
        ("TRANSPARENT", "transparent"),
        ("#FF99FF", "#ff99ff"),
        (" #F9F ", "#ff99ff"),
        ("0xff00ff", "0xff00ff"),
        ("none", "none"),
    ] {
        assert_eq!(Color::parse(raw).unwrap().as_str(), css);
    }
    for raw in [
        "notacolor",
        "purple",
        "#gggggg",
        "#fffffffff",
        "",
        " ",
        "rgb(1,2,3)",
    ] {
        assert!(Color::parse(raw).is_none(), "{raw}");
    }
}

#[test]
fn class_style_rewrite() {
    let base = "classDiagram\nclass Dog\n";
    for (source, change, output) in [
        // ClassStylesTest.withPropertyReplacesAddsAndRemovesKeepingOtherItems
        (
            "style Dog fill:#f9f,stroke:#333",
            fill(class("Dog"), "red"),
            "style Dog fill:red,stroke:#333",
        ),
        (
            "style Dog fill:#f9f,stroke-width:4px",
            Change::Restyled(class("Dog"), patch(ColorChange::Keep, set("blue"))),
            "style Dog fill:#f9f,stroke-width:4px,stroke:blue",
        ),
        (
            "style Dog fill:#f9f,stroke-width:4px,fill:#000",
            reset(class("Dog")),
            "style Dog stroke-width:4px",
        ),
        (
            "style Dog fill:#f9f,fill:#000",
            fill(class("Dog"), "red"),
            "style Dog fill:red",
        ),
        // ClassStylesTest.theLastStyleLineOfTheClassIsChangedInPlace
        (
            "style Dog fill:red\nstyle Dog fill:#f9f,stroke:#333,stroke-width:4px\nclass Cat",
            fill(class("Dog"), "blue"),
            "style Dog fill:red\nstyle Dog fill:blue,stroke:#333,stroke-width:4px\nclass Cat",
        ),
        // ClassStylesTest.aLaterClassDefThatWouldHideTheChangeGetsANewStyleLineAfterIt
        (
            "  style Dog fill:#f9f\n  cssClass \"Dog\" warm\n  classDef warm fill:#fdd\n  class Cat",
            fill(class("Dog"), "red"),
            "  style Dog fill:#f9f\n  cssClass \"Dog\" warm\n  classDef warm fill:#fdd\n  style Dog fill:red\n  class Cat",
        ),
        // ClassStylesTest.classDefBeforeTheTagDoesNotHideTheStyleLine
        (
            "style Dog fill:#f9f\nclassDef warm fill:#fdd\ncssClass \"Dog,Duck\" warm",
            fill(class("Dog"), "green"),
            "style Dog fill:green\nclassDef warm fill:#fdd\ncssClass \"Dog,Duck\" warm",
        ),
        // ClassStylesTest.backToDefaultRemovesThePropertyAndEmptyStyleLines
        (
            "style Dog fill:#f9f\nstyle Dog stroke:#333,fill:#000\nclass Cat",
            reset(class("Dog")),
            "style Dog stroke:#333\nclass Cat",
        ),
        // ClassStylesTest.backToDefaultCannotUndoAClassDefColor
        (
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd",
            reset(class("Dog")),
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd",
        ),
        // ClassStylesTest.settingAColorAndDroppingTheOtherOneWorkTogether
        (
            "style Dog stroke:#333\nclassDef x fill:#fff",
            Change::Restyled(class("Dog"), patch(set("yellow"), ColorChange::Reset)),
            "style Dog fill:yellow\nclassDef x fill:#fff",
        ),
    ] {
        assert_eq!(
            edited(&format!("{base}{source}"), &[change]).unwrap(),
            format!("{base}{output}")
        );
    }
    // ClassStylesTest.withoutStyleLinesANewLineIsAddedAfterTheLastLine
    let code = "classDiagram\n  class Animal\n  class Dog\n";
    assert_eq!(
        edited(code, &[fill(class("Dog"), "red")]).unwrap(),
        format!("{code}  style Dog fill:red\n")
    );
    // ClassStylesTest.cssGrayNamesReadBackAsUmletColors
    let gray = edited(base, &[fill(class("Dog"), "DARK_GRAY")]).unwrap();
    assert!(gray.contains("style Dog fill:darkgray"));
    assert_eq!(
        colors(&gray, &class("Dog")),
        expected(Some("darkgray"), None)
    );
    // ClassStylesTest.staleRangesAreRejected
    let stale = SourceText::new("classDiagram\n%% x\nclass Dog\nstyle Dog fill:#f9f\n");
    let old = parse("classDiagram\nclass Dog\nstyle Dog fill:#f9f\n");
    assert_eq!(
        write(&stale, &old, &[fill(class("Dog"), "red")]),
        Err(SyncError::StaleParse)
    );
}

#[test]
fn class_bridge() {
    // ClassStylesTest.aNameTheStyleLineCannotTargetIsNotWritten (fixed by #111)
    // ClassStylesBridgeTest.aColorForANameTheGrammarCannotTargetLeavesTheCodeParseable
    for name in [
        "동물",
        "Café",
        "A동물",
        "pkg.Dog",
        "class",
        "style",
        "namespace",
        "classDef",
        "call",
    ] {
        let literal = format!("classDiagram\nclass {name}\nclass B\nstyle B fill:red\n");
        // Merman reserves some declaration words that the Java bridge accepted bare.
        let code = if parse(&literal).diagram.is_ok() {
            literal
        } else {
            format!("classDiagram\nclass `{name}`\nclass B\nstyle B fill:red\n")
        };
        let out = edited(&code, &[fill(class(name), "blue")]).unwrap();
        assert!(out.contains(&format!("%% @style {name} fill:blue")));
        assert_eq!(colors(&out, &class(name)), expected(Some("blue"), None));
    }
    // ClassStylesBridgeTest.aColorForAnAsciiNameIsStillWritten
    // ClassStylesTest.onlyAsciiWordsThatAreNotKeywordsAreStyleTargets
    for name in ["A", "A1", "_a", "123", "classes", "styleX", "end"] {
        let code = format!("classDiagram\nclass {name}\n");
        let out =
            edited(&code, &[fill(class(name), "red")]).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(out, format!("{code}style {name} fill:red\n"));
        assert!(parse(&out).diagram.is_ok(), "{out}");
    }
    // ClassStylesTest.adjacentStyleLinesAtTheEndAreRemovedTogether
    // ClassStylesTest.onlyLinesSeparatedByOneNewlineAreJoined
    // ClassStylesBridgeTest.adjacentStyleLinesAtTheEndAreRemoved
    let base = "classDiagram\nclass A";
    for (tail, after) in [
        ("\nstyle A fill:red\nstyle A fill:blue", ""),
        ("\nstyle A fill:red\nstyle A fill:blue\n", "\n"),
        (
            "\nstyle A fill:red\nstyle A fill:blue\nstyle A fill:green",
            "",
        ),
        ("\nstyle A fill:red", ""),
        (
            "\nstyle A fill:red\nstyle A stroke:#333,fill:blue",
            "\nstyle A stroke:#333",
        ),
        ("\nstyle A fill:red\n\nstyle A fill:blue", "\n"),
        (
            "\nstyle A fill:red\nstyle A fill:blue\nclass B",
            "\nclass B",
        ),
    ] {
        let out = edited(&format!("{base}{tail}"), &[reset(class("A"))]).unwrap();
        assert_eq!(out, format!("{base}{after}"));
        assert!(parse(&out).diagram.is_ok());
    }
    // ClassStylesTest.aDeletedAnchorLineIsReplacedByTheNewStyleLine
    let code = "classDiagram\nclass A\nclass B\nstyle A fill:#111\ncssClass \"A\" w\nclassDef w fill:#fdd\nstyle B fill:#222\n";
    let out = edited(code, &[fill(class("A"), "red"), reset(class("B"))]).unwrap();
    assert_eq!(out, code.replace("style B fill:#222", "style A fill:red"));
    // ClassStylesTest.severalClassesAtOnceKeepOtherClassesAndLines
    let code =
        "classDiagram\n  class A\n  class B\n  class C\n  style A fill:#111\n  style C fill:#333\n";
    let out = edited(code, &[fill(class("A"), "red"), fill(class("B"), "blue")]).unwrap();
    assert_eq!(
        out,
        format!("{}  style B fill:blue\n", code.replace("#111", "red"))
    );
}

const SEQUENCE: &str = "sequenceDiagram\n  participant A as 앱\n  participant S as 서버\n  A->>+S: 요청\n  Note right of S: 메모\n";
const NOTE: StatementTarget = StatementTarget::Note(2);

#[test]
fn legacy_sequence_colors() {
    for (comments, target, fill, stroke) in [
        // SequenceStylesTest.readingAndWritingTheSameLineGivesTheSameText
        // SequenceStylesTest.commentsAndSourceReadTheSame
        (
            "  %% @style S fill:#f3dfaf,stroke:#333333",
            head("S"),
            Some("#f3dfaf"),
            Some("#333333"),
        ),
        // SequenceStylesTest.theFirstValidLineOfATargetWinsAndInvalidLinesAreIgnored
        (
            "%% @style S\n%% @style S stroke-width:2px\n%% @style S fill:red\n%% @style S fill:blue\n%% @style\n%% @style S fill:",
            head("S"),
            Some("red"),
            None,
        ),
        // SequenceStylesTest.aLineWithAnInvalidColorDoesNotHideALaterValidLine
        // SequenceStylesBridgeTest.anInvalidFirstLineDoesNotHideTheValidLine
        (
            "%% @style S fill:notacolor\n%% @style S fill:yellow",
            head("S"),
            Some("yellow"),
            None,
        ),
        // SequenceStylesBridgeTest.mixedAndIndentedLinesReadTheSameBothWays
        (
            "  %% @style S fill:notacolor,stroke:#333\n  %% @style S fill:blue",
            head("S"),
            None,
            Some("#333333"),
        ),
        (
            "  %% @style message:0 stroke:nope\n  %% @style message:0 stroke:red",
            stmt(StatementTarget::Message(0)),
            None,
            Some("red"),
        ),
        (
            "%% @style S fill:purple\n%% @style S fill:#abc",
            head("S"),
            Some("#aabbcc"),
            None,
        ),
        // SequenceStylesTest.aspectsThatDoNotApplyAreIgnored
        (
            "%% @style message:0 fill:red,stroke:blue",
            stmt(StatementTarget::Message(0)),
            None,
            Some("blue"),
        ),
        (
            "%% @style message:0 fill:red",
            stmt(StatementTarget::Message(0)),
            None,
            None,
        ),
        ("%% @style note:2 fill:red", stmt(NOTE), Some("red"), None),
    ] {
        let code = format!("{SEQUENCE}{comments}\n");
        assert_eq!(colors(&code, &target), expected(fill, stroke));
    }
}

#[test]
fn sequence_write() {
    // SequenceStylesTest.newLinesGoAfterTheLastStyleThenLayoutSizeFontThenTheDeclaration
    let out = edited(SEQUENCE, &[fill(head("S"), "red")]).unwrap();
    assert_eq!(
        out,
        SEQUENCE.replacen(
            "sequenceDiagram\n",
            "sequenceDiagram\n%% @style S fill:red\n",
            1
        )
    );
    assert_eq!(edited(&out, &[fill(head("S"), "red")]).unwrap(), out);
    let out = edited(&out, &[fill(stmt(NOTE), "yellow")]).unwrap();
    assert!(out.contains("  %% @style fill:yellow\n  Note right of S"));
    let layouts = "sequenceDiagram\n%% @layout A 10 20\n%% @size A 100 40\n%% @font A 18\nparticipant A\nparticipant S\n";
    assert!(
        edited(layouts, &[fill(head("S"), "red")])
            .unwrap()
            .contains("%% @font A 18\n%% @style S fill:red\n")
    );
    // SequenceStylesTest.writingSkipsLinesWithInvalidColors
    let code = format!("{SEQUENCE}%% @style S fill:notacolor\n%% @style S fill:yellow\n");
    assert_eq!(
        edited(&code, &[fill(head("S"), "GREEN")]).unwrap(),
        code.replace("fill:yellow", "fill:green")
    );
    assert_eq!(edited(&code, &[reset(head("S"))]).unwrap(), SEQUENCE);
    // SequenceStylesTest.anExistingLineIsChangedInPlaceKeepingIndentAndOtherProperties
    let code = "sequenceDiagram\n    %% @style S fill:red,stroke-width:3px\nparticipant S\n";
    let out = edited(
        code,
        &[Change::Restyled(
            head("S"),
            patch(set("#ABCDEF"), set("blue")),
        )],
    )
    .unwrap();
    assert_eq!(
        out,
        code.replace(
            "fill:red,stroke-width:3px",
            "fill:#abcdef,stroke-width:3px,stroke:blue"
        )
    );
    // SequenceStylesTest.resettingARemovesThePropertyAndTheLineWhenNothingIsLeft
    let out = edited(
        &out,
        &[
            reset(head("S")),
            Change::Restyled(head("S"), patch(ColorChange::Keep, ColorChange::Reset)),
        ],
    )
    .unwrap();
    assert!(out.contains("    %% @style S stroke-width:3px\n"));
    // SequenceStylesTest.resettingRemovesThePropertyFromEveryLineOfTheTarget
    let code = format!("{SEQUENCE}%% @style S fill:red\n%% @style S fill:blue,stroke:green\n");
    assert_eq!(
        edited(&code, &[reset(head("S"))]).unwrap(),
        format!("{SEQUENCE}%% @style S stroke:green\n")
    );
    // SequenceStylesTest.resettingSomethingNeverWrittenChangesNothing
    let code = format!("{SEQUENCE}%% @style S\n");
    assert_eq!(edited(&code, &[reset(head("S"))]).unwrap(), code);
    // SequenceStylesTest.otherLinesAreNeverTouched
    let code = "%% 앞 주석\nsequenceDiagram\n  %% @layout S 10 20\n  %% @style X fill:red\n  S->>A: 안녕 %% 뒤 주석\n%% @style S fill:red\n\n";
    assert_eq!(
        edited(code, &[fill(head("S"), "blue")]).unwrap(),
        code.replace("%% @style S fill:red", "%% @style S fill:blue")
    );
    // SequenceStylesTest.umletColorNamesAreWrittenAsCssNamesAndReadBack
    let out = edited(
        SEQUENCE,
        &[Change::Restyled(
            head("S"),
            patch(set("DARK_GRAY"), set("RED")),
        )],
    )
    .unwrap();
    assert!(out.contains("%% @style S fill:darkgray,stroke:red\n"));
    assert_eq!(
        colors(&out, &head("S")),
        expected(Some("darkgray"), Some("red"))
    );
    // SequenceStylesTest.valuesThatCannotBeWrittenAndAspectsThatDoNotApplyAreMissed
    assert_eq!(
        edited(SEQUENCE, &[fill(stmt(StatementTarget::Message(0)), "red")]),
        Err(SyncError::InvalidTarget)
    );
    assert_eq!(
        edited(SEQUENCE, &[fill(head("S"), "0xff00ff")]),
        Err(SyncError::InvalidValue)
    );
    // SequenceStylesTest.aNewLineNeedsADeclarationLine; SequenceStylesTest.targetsWithSpacesAreRejected
    // SequenceStylesTest.sourceMustUseLf
    assert!(edited("participant S\n", &[fill(head("S"), "red")]).is_err());
    assert_eq!(
        edited(SEQUENCE, &[fill(head("A B"), "red")]),
        Err(SyncError::InvalidTarget)
    );
    assert_eq!(
        edited("sequenceDiagram\r\n", &[fill(head("S"), "red")]),
        Err(SyncError::LineEndings)
    );
}

#[test]
fn attached_style_precedence_and_reset() {
    let code = "sequenceDiagram\nparticipant A\n%% @style note:0 fill:red,stroke:green\n  %% @style fill:yellow\n  Note right of A: Ready\n";
    let target = stmt(StatementTarget::Note(0));
    assert_eq!(
        colors(code, &target),
        expected(Some("yellow"), Some("green"))
    );
    let reset_out = edited(code, &[reset(target.clone())]).unwrap();
    assert_eq!(colors(&reset_out, &target), expected(None, Some("green")));
    let out = edited(&reset_out, &[fill(target.clone(), "blue")]).unwrap();
    assert!(out.contains("  %% @style fill:blue\n  Note right of A"));
    assert_eq!(colors(&out, &target), expected(Some("blue"), Some("green")));
    assert_eq!(edited(&out, &[fill(target.clone(), "blue")]).unwrap(), out);
    for intervening in ["\n", "%% ordinary\n"] {
        let source = code
            .replace("fill:yellow\n", "fill:yellow\n{gap}")
            .replace("{gap}", intervening);
        assert_eq!(
            colors(&source, &target),
            expected(Some("red"), Some("green"))
        );
    }
}

#[test]
fn canvas_styles_can_be_written_together() {
    // CanvasStylesTest.sizeColorAndFontAreWrittenAndReadBack
    let code = "classDiagram\nclass A\nclass B\n";
    let p = class("A");
    let out = edited(
        code,
        &[
            Change::Resized(
                "A".into(),
                DirectiveSize {
                    width: 160,
                    height: 90,
                },
            ),
            Change::FontChanged(p.clone(), FontSize(18)),
            Change::Restyled(p.clone(), patch(set("YELLOW"), set("#336699"))),
        ],
    )
    .unwrap();
    assert_eq!(
        out,
        "classDiagram\n%% @size A 160 90\n%% @font A 18\nclass A\nclass B\nstyle A fill:yellow,stroke:#336699\n"
    );
    // CanvasStylesTest.defaultFontRemovesTheLineAndDefaultColorRemovesTheProperty
    let code = "classDiagram\n%% @font A 18\nclass A\nstyle A fill:red\n";
    assert_eq!(
        edited(
            code,
            &[
                Change::FontChanged(p.clone(), FontSize::default()),
                reset(p)
            ]
        )
        .unwrap(),
        "classDiagram\nclass A\n"
    );
    // CanvasStylesTest.participantsHaveNoColorsSoOnlySizeAndFontAreWritten
    // SequenceStylesTest.canvasEditsForASequenceGoIntoStyleCommentsAndSizesAndFontsStillWork
    let p = head("S");
    let changes = [
        Change::Resized(
            "S".into(),
            DirectiveSize {
                width: 120,
                height: 30,
            },
        ),
        Change::FontChanged(p.clone(), FontSize(18)),
        fill(p.clone(), "#f3dfaf"),
        Change::Restyled(stmt(NOTE), patch(ColorChange::Keep, set("red"))),
    ];
    let out = edited(SEQUENCE, &changes).unwrap();
    let values = read(&parse(&out));
    assert_eq!(values.size["S"].width, 120);
    assert_eq!(values.font[&p], FontSize(18));
    assert_eq!(colors(&out, &p), expected(Some("#f3dfaf"), None));
    assert_eq!(colors(&out, &stmt(NOTE)), expected(None, Some("red")));
}

#[test]
fn inline_and_unicode_bridge() {
    // DiagramDeclarationTest.writersPutTheFirstCommentAfterAnInlineDeclaration
    // InlineDeclarationBridgeTest.commentsAfterAnInlineDeclarationAreReadBack
    for code in [
        "sequenceDiagram;participant S",
        "  sequenceDiagram ; participant S;S->>S: hi\n",
        "sequenceDiagram participant S",
    ] {
        let target = head("S");
        let p = DirectivePoint { x: 140, y: 80 };
        let s = DirectiveSize {
            width: 200,
            height: 60,
        };
        let out = edited(
            code,
            &[
                fill(target.clone(), "red"),
                Change::Moved("S".into(), p),
                Change::Resized("S".into(), s),
                Change::FontChanged(target.clone(), FontSize(20)),
            ],
        )
        .unwrap();
        assert!(out.starts_with(code.trim_end_matches('\n')));
        assert_eq!(colors(&out, &target), expected(Some("red"), None));
        let d = read(&parse(&out));
        assert_eq!(d.layout["S"], p);
        assert_eq!(d.size["S"], s);
        assert_eq!(d.font[&target], FontSize(20));
    }
    // InlineDeclarationBridgeTest.aNoteThatSaysSequenceDiagramIsNotTheDeclaration
    let code = "sequenceDiagram;participant S\nnote over S: sequenceDiagram\n";
    assert_eq!(
        edited(
            code,
            &[Change::Moved("S".into(), DirectivePoint { x: 140, y: 80 })]
        )
        .unwrap(),
        "sequenceDiagram;participant S\n%% @layout S 140 80\nnote over S: sequenceDiagram\n"
    );
    // CommentSpaceTest.anIndentedSequenceStyleLineIsChangedAndRemoved
    // UnicodeIndentBridgeTest.anIndentedSequenceStyleLineIsUpdatedOnce
    let code = "sequenceDiagram\n\u{a0}\u{a0}%% @style S fill:red\u{a0}\nparticipant S\n";
    let target = head("S");
    let out = edited(code, &[fill(target.clone(), "blue")]).unwrap();
    assert_eq!(out, code.replace("fill:red", "fill:blue"));
    assert_eq!(colors(&out, &target), expected(Some("blue"), None));
    assert_eq!(
        edited(&out, &[reset(target)]).unwrap(),
        "sequenceDiagram\nparticipant S\n"
    );
}
