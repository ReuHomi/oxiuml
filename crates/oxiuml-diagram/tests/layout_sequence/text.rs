use super::*;

#[test]
fn header_sizes_and_font() {
    // ManualHeaderSizeAndFontTest.withoutSizesAndFontsTheResultIsUnchanged,
    // aManualHeaderSizeIsRoundedToTheGridAndAllHeadersShareTheTallestHeight,
    // aSmallerManualSizeStillFitsTheName, aFontSizeGoesIntoTheHeaderPanelBeforeTheGroupLine;
    // SequenceDiagramConverterTest.initialLayoutKeepsWideHeadersTwentyPixelsApart;
    // TextAndArrowTest.headerSizeRule, headerTextUsesLabelOrName.
    let l = convert(
        "sequenceDiagram\nparticipant A as xxxxxxxxxxxxxxxxxxxx\nparticipant B as yyyyyyyyyyyyyyyyyyyy",
    );
    assert_eq!(
        part(&l, "B").bounds.origin.x,
        right(part(&l, "A").bounds) + 20
    );
    let l = convert("sequenceDiagram\nparticipant A\nactor B as Bob");
    assert_bounds(part(&l, "A"), [20, 20, 80, 50]);
    assert_bounds(part(&l, "B"), [160, 20, 120, 50]);
    assert_eq!(panel(part(&l, "B")), "<<actor>>\nBob\ngroup=seq-B");
    let m = parse("sequenceDiagram\nparticipant A as xxxxxxxxxx\nparticipant B")
        .diagram
        .unwrap();
    let natural = draw(&m);
    let mut d = Directives::default();
    assert_eq!(
        natural.elements(),
        layout(&m, &d, None, &FixedMeasure).elements()
    );
    d.size.insert(
        "A".into(),
        oxiuml_sync::DirectiveSize {
            width: 201,
            height: 101,
        },
    );
    let l = layout(&m, &d, None, &FixedMeasure);
    assert_bounds(part(&l, "A"), [20, 20, 220, 110]);
    assert_eq!(part(&l, "B").bounds.size.height, 110);
    d.size.insert(
        "A".into(),
        oxiuml_sync::DirectiveSize {
            width: 1,
            height: 1,
        },
    );
    assert_eq!(
        natural.elements(),
        layout(&m, &d, None, &FixedMeasure).elements()
    );
    d.font.insert(
        oxiuml_sync::Target::Participant("A".into()),
        oxiuml_sync::FontSize(28),
    );
    let l = layout(&m, &d, None, &FixedMeasure);
    assert_eq!(panel(part(&l, "A")), "xxxxxxxxxx\nfontsize=28\ngroup=seq-A");
    assert_bounds(part(&l, "A"), [20, 20, 220, 50]);
}

#[test]
fn arrow_table_and_literal_text() {
    // TextAndArrowTest.lineTypeTable, emptyMessageTextHasOnlyLtLine,
    // escapeBlocksUmletSettingsAndFormats, escapeKeepsPlainTextAndLineCount.
    for (arrow, lt) in [
        (LineType::Solid, "->>>"),
        (LineType::Dotted, ".>>>"),
        (LineType::SolidOpen, "-"),
        (LineType::DottedOpen, "."),
        (LineType::SolidCross, "-x"),
        (LineType::DottedCross, ".x"),
        (LineType::SolidPoint, "->"),
        (LineType::DottedPoint, ".>"),
        (LineType::BidirectionalSolid, "<<<->>>"),
        (LineType::BidirectionalDotted, "<<<.>>>"),
        (LineType::Other(33), "-"),
    ] {
        let s = Statement::Message {
            from: "A".into(),
            to: Some("B".into()),
            line_type: arrow,
            text: String::new(),
            range: span(),
        };
        assert_eq!(
            panel(msg(&draw(&model(&["A", "B"], vec![s])), 0)),
            format!("lt={lt}")
        );
    }
    for (source, expected) in [
        ("bg=red", " bg=red"),
        ("lt=-", " lt=-"),
        ("//주석 아님", " //주석 아님"),
        ("--", " --"),
        ("*굵게 아님*", "*굵게 아님* "),
        ("_밑줄 아님_", "_밑줄 아님_ "),
        ("/기울임 아님/", "/기울임 아님/ "),
        ("<<요청>>", "\\<<요청\\>>"),
        ("안녕", "안녕"),
        ("a = b", "a = b"),
        ("*", "*"),
        ("첫 줄\r\nbg=x", "첫 줄\n bg=x"),
    ] {
        let l = draw(&model(&["A", "B"], vec![message("A", "B", source)]));
        let e = msg(&l, 0);
        assert_eq!(panel(e), format!("lt=->>>\n{expected}"));
        assert!(e.panel.bg.is_none());
    }
}

// P5: UmletParseTest.everyLineTypeParses, headersAndBodiesParse,
// selectingParticipantHeadSelectsBodyAndActivation, settingLikeNameDoesNotColor,
// example07NewElementsParseWithExpectedLayers; UmletStickingTest.messageEndsStickToBodiesAndFollowThem.
// Only the converter geometry portion of example07MessagesStayOnBodiesWithNewElementsPresent is ported.
