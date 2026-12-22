//! Layout, box and canvas text parity cases.
use oxiuml_sync::{
    Change, Color, ColorChange, DirectivePoint, DirectiveSize, FontSize, StyleChange, SyncError,
    Target, read, write,
};
use oxiuml_syntax::{SourceText, parse};

fn update(code: &str, changes: &[Change]) -> Result<String, SyncError> {
    let mut result = code.to_owned();
    for edit in write(&SourceText::new(code), &parse(code), changes)? {
        edit.apply(&mut result)?;
    }
    Ok(result)
}

fn point(x: i32, y: i32) -> DirectivePoint {
    DirectivePoint { x, y }
}
fn moved(name: &str, x: i32, y: i32) -> Change {
    Change::Moved(name.into(), point(x, y))
}
fn size(width: u32, height: u32) -> DirectiveSize {
    DirectiveSize { width, height }
}
fn resized(name: &str, width: u32, height: u32) -> Change {
    Change::Resized(name.into(), size(width, height))
}
fn font(name: &str, n: i32) -> Change {
    Change::FontChanged(Target::Class(name.into()), FontSize(n))
}

const YAML_LAYOUT_INPUT: &str =
    "---\ntitle: |\n  %% @layout A 900 100\n---\nclassDiagram\nclass A\n";

#[test]
fn ox03_layout_text_in_front_matter_is_not_a_directive() {
    let parsed = parse(YAML_LAYOUT_INPUT);
    assert!(parsed.diagram.is_ok());
    assert!(read(&parsed).layout.is_empty());
}

#[test]
fn ox03_moving_a_class_preserves_front_matter() {
    let updated = update(YAML_LAYOUT_INPUT, &[moved("A", 30, 40)]).unwrap();
    assert_eq!(
        updated,
        "---\ntitle: |\n  %% @layout A 900 100\n---\nclassDiagram\n%% @layout A 30 40\nclass A\n"
    );
}

#[test]
fn ox03_rename_only_migrates_directives_outside_front_matter() {
    let input = format!("{YAML_LAYOUT_INPUT}%% @layout A 30 40\n");
    let updated = update(&input, &[Change::Renamed("A".into(), "B".into())]).unwrap();
    assert_eq!(updated, format!("{YAML_LAYOUT_INPUT}%% @layout B 30 40\n"));
}

#[test]
fn ox03_initialization_block_is_not_a_directive_or_an_insertion_anchor() {
    let init = "%%{init: {\n%% @layout A 900 100\n}}%%\n";
    let input = format!("{init}classDiagram\nclass A\n");
    let parsed = parse(&input);
    assert!(
        parsed.comments.is_empty(),
        "an init block holds no directive comments"
    );
    assert_eq!(
        update(&input, &[moved("A", 30, 40)]).unwrap(),
        format!("{init}classDiagram\n%% @layout A 30 40\nclass A\n")
    );
}

#[test]
fn layout_read() {
    for (comments, expected) in [
        // LayoutCommentsTest.readsCommentsInOrderAndKeepsFirstDuplicate
        (
            "%% @layout A 120 80\n%% @layout A 300 200\n%%@layout B -20 0",
            vec![("A", 120, 80), ("B", -20, 0)],
        ),
        // LayoutCommentsTest.readsIndentedSourceAndWhitespace
        ("\t%%@layout\tA\t-120\t80  ", vec![("A", -120, 80)]),
        // LayoutCommentsTest.ignoresMalformedLinesWithoutHidingLaterValidLine
        (
            "%% @layout gap 40\n%% @layout A 1.5 20\n%% @layout A 10px 20\n%% @layout A 10 20 extra\n%% @layout A ten 20\n%% @layout A 120 80",
            vec![("A", 120, 80)],
        ),
        // LayoutCommentsTest.namesAreCaseSensitiveAndAreNotLabels
        (
            "%% @layout A 10 20\n%% @layout a 30 40\n%% @layout 오리 9 9",
            vec![("A", 10, 20)],
        ),
        // LayoutCommentsTest.ignoresCoordinatesOutsideJavaIntRange
        (
            "%% @layout A 2147483648 0\n%% @layout A 0 -2147483649\n%% @layout A 10 20",
            vec![("A", 10, 20)],
        ),
        ("%% @layout A 2147483648 0", vec![]),
    ] {
        let parsed = parse(&format!(
            "classDiagram\n{comments}\nclass A[\"오리\"]\nclass B"
        ));
        assert_eq!(
            read(&parsed).layout,
            expected
                .into_iter()
                .map(|(n, x, y)| (n.into(), point(x, y)))
                .collect(),
            "{comments}"
        );
    }
}

#[test]
fn layout_writes() {
    for (input, change, output) in [
        // LayoutCommentsTest.updatesOnlyNumbersOfFirstMatchingLine
        (
            "classDiagram\n  %%@layout\tA  120\t80  \n%% @layout A 300 200\nclass A\n",
            moved("A", -10, 50),
            "classDiagram\n  %%@layout\tA  -10\t50  \n%% @layout A 300 200\nclass A\n",
        ),
        // LayoutCommentsTest.insertsAfterLastValidLayoutAndPreservesUnmatchedNames
        (
            "classDiagram\n%% @layout Removed 10 20\n%% ordinary comment\n%% @layout Animal 120 80\n%% @layout gap 40\nclass Dog\n",
            moved("Dog", 500, 300),
            "classDiagram\n%% @layout Removed 10 20\n%% ordinary comment\n%% @layout Animal 120 80\n%% @layout Dog 500 300\n%% @layout gap 40\nclass Dog\n",
        ),
        // LayoutCommentsTest.insertsAfterClassHeaderWhenNoLayoutExists
        (
            "%% introduction\nclassDiagram\n  class A",
            moved("A", 120, 80),
            "%% introduction\nclassDiagram\n%% @layout A 120 80\n  class A",
        ),
        // LayoutCommentsTest.insertsAfterClassV2HeaderWhenNoLayoutExists
        (
            "classDiagram-v2\n  class A\n",
            moved("A", 10, 20),
            "classDiagram-v2\n%% @layout A 10 20\n  class A\n",
        ),
        // LayoutCommentsTest.insertsAfterSequenceHeader
        (
            "sequenceDiagram\nparticipant A\n",
            moved("A", 120, 20),
            "sequenceDiagram\n%% @layout A 120 20\nparticipant A\n",
        ),
        // LayoutCommentsTest.handlesHeaderWithoutFinalNewline
        (
            "classDiagram",
            moved("A", 10, 20),
            "classDiagram\n%% @layout A 10 20",
        ),
        // LayoutCommentsTest.writeKeepsOutOfRangeLineAndUpdatesLaterValidLine
        (
            "classDiagram\n%% @layout A 2147483648 0\n%% @layout A 10 20\n",
            moved("A", 30, 40),
            "classDiagram\n%% @layout A 2147483648 0\n%% @layout A 30 40\n",
        ),
        // CanvasMovesTest.writeAllWithSequenceHeader
        (
            "sequenceDiagram\nAlice->>Bob: hi\n",
            moved("Bob", 300, 20),
            "sequenceDiagram\n%% @layout Bob 300 20\nAlice->>Bob: hi\n",
        ),
        // DiagramDeclarationTest.laterCommentsStillGoAfterTheLastCommentOfTheirKind
        (
            "sequenceDiagram;participant S;participant T\n%% @layout S 20 20\n",
            moved("T", 200, 20),
            "sequenceDiagram;participant S;participant T\n%% @layout S 20 20\n%% @layout T 200 20\n",
        ),
    ] {
        assert_eq!(
            update(input, std::slice::from_ref(&change)).unwrap(),
            output
        );
        assert_eq!(update(output, &[change]).unwrap(), output);
    }
    // LayoutCommentsTest.writeReadRoundTripAndRepeatedWriteAreStable
    let change = [moved("A", -50, 60)];
    let once = update(
        "classDiagram\n%% @layout Other 30 40\nclass A\nclass Other\n",
        &change,
    )
    .unwrap();
    assert_eq!(read(&parse(&once)).layout["A"], point(-50, 60));
    assert_eq!(read(&parse(&once)).layout["Other"], point(30, 40));
    assert!(once.ends_with('\n'));
    assert_eq!(update(&once, &change).unwrap(), once);
}

#[test]
fn errors_and_declarations() {
    for (code, change, error) in [
        // LayoutCommentsTest.rejectsMissingHeaderWhenInsertionIsRequired
        (
            "%% ordinary comment",
            moved("A", 10, 20),
            SyncError::MissingDeclaration,
        ),
        // LayoutCommentsTest.rejectsWhitespaceInName
        (
            "classDiagram",
            moved("A B", 10, 20),
            SyncError::InvalidTarget,
        ),
        // LayoutCommentsTest.rejectsCrLfInput
        (
            "classDiagram\r\n",
            moved("A", 10, 20),
            SyncError::LineEndings,
        ),
        // BoxCommentsTest.addingWithoutAnyAnchorIsRejected
        (
            "class A",
            resized("A", 10, 20),
            SyncError::MissingDeclaration,
        ),
        // BoxCommentsTest.zeroSizeIsRejected
        ("classDiagram", resized("A", 0, 20), SyncError::InvalidValue),
        // BoxCommentsTest.namesWithSpacesAreRejected
        ("classDiagram", font("A B", 18), SyncError::InvalidTarget),
        // BoxCommentsTest.crlfIsRejected
        (
            "classDiagram\r\n%% @size A 1 1",
            resized("A", 10, 20),
            SyncError::LineEndings,
        ),
    ] {
        assert_eq!(update(code, &[change]), Err(error));
    }
    // DiagramDeclarationTest.theFirstContentLineIsTheDeclarationWhenItStartsWithTheKeyword
    for input in [
        "sequenceDiagram",
        "sequenceDiagram;participant S",
        "  sequenceDiagram ;  participant S",
        "sequenceDiagram participant S",
        "sequenceDiagram;",
        "sequenceDiagram%% 주석",
        "\n%% text\n  \nsequenceDiagram;participant S",
        "classDiagram",
        "classDiagram-v2",
        "classDiagram  ",
    ] {
        assert_eq!(
            update(input, &[moved("S", 1, 2)]).unwrap(),
            format!("{input}\n%% @layout S 1 2")
        );
    }
    // DiagramDeclarationTest.otherTextIsNotADeclaration
    for input in [
        "sequenceDiagramX",
        "sequenceDiagram-x",
        "sequenceDiagram_2",
        "classDiagram2",
        "classDiagram-v3",
        "participant S\nsequenceDiagram",
        "%% sequenceDiagram",
        "",
    ] {
        assert_eq!(
            update(input, &[moved("S", 1, 2)]),
            Err(SyncError::MissingDeclaration),
            "{input}"
        );
    }
    // DiagramDeclarationTest.frontMatterBeforeTheDeclarationIsSkipped
    for header in [
        "---\ntitle: Demo\n---\nsequenceDiagram",
        "---\ntitle: Demo\n---\nclassDiagram",
        "---\ntitle: Demo\n--- \t\n\nsequenceDiagram;participant S",
    ] {
        assert_eq!(
            update(header, &[moved("S", 1, 2)]).unwrap(),
            format!("{header}\n%% @layout S 1 2")
        );
    }
    for input in [
        "---\ntitle: Demo\nsequenceDiagram",
        "\n---\ntitle: Demo\n---\nsequenceDiagram",
    ] {
        assert_eq!(
            update(input, &[moved("S", 1, 2)]),
            Err(SyncError::MissingDeclaration)
        );
    }
}

#[test]
fn box_comments() {
    // BoxCommentsTest.readsSizesAndFontsAndKeepsTheFirstValidLine
    let values = read(&parse(
        "classDiagram\n%% @size A 200 120\n%% @size A 300 300\n%%@size\tB\t90\t40  \n%% @font A 18\n%% @font A 24\nclass A\nclass B",
    ));
    assert_eq!(values.size["A"], size(200, 120));
    assert_eq!(values.size["B"], size(90, 40));
    assert_eq!(values.font[&Target::Class("A".into())], FontSize(18));
    // BoxCommentsTest.malformedLinesAreOrdinaryComments
    let values = read(&parse(
        "classDiagram\n%% @size A 0 40\n%% @size A -10 40\n%% @size A 10.5 40\n%% @size A 10 40 extra\n%% @size A 99999999999 40\n%% @size A 120 80\n%% @font B 0\n%% @font B 12px\n%% @font B 16\n%% @layout A 10 20\nclass A\nclass B",
    ));
    assert_eq!(values.size["A"], size(120, 80));
    assert_eq!(values.layout.len(), 1);
    assert_eq!(values.font[&Target::Class("B".into())], FontSize(16));
    for (code, change, expected) in [
        // BoxCommentsTest.writeSizeChangesOnlyTheNumbersOfTheFirstValidLine
        (
            "classDiagram\n  %% @size A 0 40\n  %%  @size   A\t200  120   \n%% @size A 1 1\nclass A",
            resized("A", 240, 160),
            "classDiagram\n  %% @size A 0 40\n  %%  @size   A\t240  160   \n%% @size A 1 1\nclass A",
        ),
        // BoxCommentsTest.newLinesGoAfterTheSameKindThenAfterOtherBoxCommentsThenAfterTheHeader
        (
            "classDiagram\nclass A",
            resized("A", 100, 50),
            "classDiagram\n%% @size A 100 50\nclass A",
        ),
        (
            "classDiagram\n%% @layout A 0 0\nclass A",
            resized("A", 100, 50),
            "classDiagram\n%% @layout A 0 0\n%% @size A 100 50\nclass A",
        ),
        (
            "classDiagram\n%% @size A 100 50\n%% @layout A 0 0\nclass A",
            resized("B", 80, 30),
            "classDiagram\n%% @size A 100 50\n%% @size B 80 30\n%% @layout A 0 0\nclass A",
        ),
        (
            "classDiagram\n%% @size A 100 50\nclass A",
            font("A", 18),
            "classDiagram\n%% @size A 100 50\n%% @font A 18\nclass A",
        ),
        (
            "sequenceDiagram\nAlice->>Bob: hi",
            Change::FontChanged(Target::Participant("Alice".into()), FontSize(20)),
            "sequenceDiagram\n%% @font Alice 20\nAlice->>Bob: hi",
        ),
        // BoxCommentsTest.writeFontUpdatesAndNullRemovesEveryValidLineOfThatNameOnly
        (
            "classDiagram\n%% @font A 16\n%% @font B 12\n%% @font A 20\n%% @font A x\nclass A",
            font("A", 24),
            "classDiagram\n%% @font A 24\n%% @font B 12\n%% @font A 20\n%% @font A x\nclass A",
        ),
        (
            "classDiagram\n%% @font A 16\n%% @font B 12\n%% @font A 20\n%% @font A x\nclass A",
            font("A", 14),
            "classDiagram\n%% @font B 12\n%% @font A x\nclass A",
        ),
    ] {
        assert_eq!(update(code, &[change]).unwrap(), expected);
    }
    // BoxCommentsTest.writtenValuesReadBackAndRepeatedWritesAreStable
    let changes = [resized("A", 200, 100), font("B", 18)];
    let once = update("classDiagram\nclass A\nclass B\n", &changes).unwrap();
    let values = read(&parse(&once));
    assert_eq!(values.size["A"], size(200, 100));
    assert_eq!(values.font[&Target::Class("B".into())], FontSize(18));
    assert_eq!(update(&once, &changes).unwrap(), once);
}

#[test]
fn canvas_move_text() {
    // CanvasMovesTest.writeAllRecordsEveryMove
    let code = "classDiagram\n%% @layout A 0 0\nclass A\nclass B\n";
    let result = update(code, &[moved("A", 40, 50), moved("B", -10, 70)]).unwrap();
    assert_eq!(
        result,
        "classDiagram\n%% @layout A 40 50\n%% @layout B -10 70\nclass A\nclass B\n"
    );
    // CanvasMovesTest.writeAllWithoutMovesReturnsSource
    assert_eq!(update(code, &[]).unwrap(), code);
    // CanvasMovesTest.canvasToCodeRoundTrip (the diagram crate supplies document pixels)
    let result = update("classDiagram\nclass Animal\n", &[moved("Animal", 250, 100)]).unwrap();
    assert_eq!(read(&parse(&result)).layout["Animal"], point(250, 100));
}

#[test]
fn ox04_a_batch_writes_the_same_text_as_separate_changes() {
    let code = "---\ntitle: x\n---\nclassDiagram\n%% @layout B 1 2\nclass A\nclass B\nclass 동물\nA --> B\n%% @font A 18\n";
    let color = |value| StyleChange {
        fill: ColorChange::Set(Color::parse(value).unwrap()),
        stroke: ColorChange::Keep,
    };
    let changes = [
        moved("A", 10, 20),
        moved("B", 30, 40),
        resized("동물", 50, 60),
        Change::Restyled(Target::Class("A".into()), color("red")),
        moved("동물", -7, 8),
        Change::Restyled(Target::Class("B".into()), color("blue")),
        font("A", 14),
        Change::Restyled(Target::Class("동물".into()), color("green")),
        Change::Restyled(Target::Class("A".into()), color("yellow")),
        moved("A", 11, 21),
    ];
    let separate = changes.iter().fold(code.to_owned(), |code, change| {
        update(&code, std::slice::from_ref(change)).unwrap()
    });
    assert_eq!(update(code, &changes).unwrap(), separate);
}
