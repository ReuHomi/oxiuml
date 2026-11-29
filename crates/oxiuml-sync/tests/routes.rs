//! Class relation directives and tracking.
use oxiuml_sync::{
    Anchor, Change, Color, ColorChange, DirectivePoint, FontSize, RelationId, Route, Side,
    StyleChange, Target, TextEdit, read, relation_ids, renames, write,
};
use oxiuml_syntax::{Diagram, SourceText, parse};

const BASE: &str = "classDiagram\nAnimal <|-- Dog\n";
const ID: &str = "Animal Dog extension none solid 0";

fn update(code: &str, changes: &[Change]) -> String {
    let mut output = code.to_owned();
    for edit in write(&SourceText::new(code), &parse(code), changes).unwrap() {
        edit.apply(&mut output).unwrap();
    }
    output
}

fn ids(code: &str) -> Vec<RelationId> {
    let Diagram::Class(diagram) = parse(code).diagram.unwrap() else {
        panic!("not a class diagram")
    };
    relation_ids(&diagram.relations).into_values().collect()
}

fn pt(x: i32, y: i32) -> DirectivePoint {
    DirectivePoint { x, y }
}
fn anchor(side: Side, offset: i32) -> Anchor {
    Anchor { side, offset }
}
fn bent() -> Route {
    Route {
        from: anchor(Side::Bottom, 60),
        bends: vec![pt(300, 200), pt(300, -20)],
        to: anchor(Side::Top, 40),
    }
}
fn straight() -> Route {
    Route {
        from: anchor(Side::Right, 10),
        bends: vec![],
        to: anchor(Side::Left, 5),
    }
}

#[test]
fn relation_id_order() {
    // RouteCommentsTest.relationIdsAreTheBundleKeyAndTheOrdinalInCodeOrder
    let code = "classDiagram\nA --> B\nA ..> B\nA --> B : different label\nB <-- A\nIFoo ()-- C\nA --> B\n";
    let ids = ids(code);
    assert_eq!(
        ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "A B none dependency solid 0",
            "A B none dependency dotted 0",
            "A B none dependency solid 1",
            "B A dependency none solid 0",
            "A B none dependency solid 2"
        ]
    );
    // RouteCommentsTest.idsMustHaveSixFields: a five-field comment is not a typed ID.
    let code = format!("{BASE}%% @route Animal Dog extension none solid top:1 top:2\n");
    assert!(read(&parse(&code)).route.is_empty());
}

#[test]
fn write_and_reset_routes() {
    let id = ids(BASE).remove(0);
    for (route, text) in [
        // RouteCommentsTest.writeThenReadGivesTheSameRoute
        (bent(), "bottom:60 300,200 300,-20 top:40"),
        // RouteCommentsTest.aRouteWithoutBendsKeepsMovedEndpoints
        (straight(), "right:10 left:5"),
    ] {
        let code = update(BASE, &[Change::Rerouted(id.clone(), route.clone())]);
        assert_eq!(
            code,
            format!("classDiagram\n%% @route {ID} {text}\nAnimal <|-- Dog\n")
        );
        assert_eq!(read(&parse(&code)).route[&id], route);
    }
    // RouteCommentsTest.anExistingLineKeepsItsIndentAndOnlyTheFirstValidLineChanges
    let code =
        format!("{BASE}  %%  @route   {ID} top:0 top:0\n%% @route {ID} left:1 left:1\nclass A");
    assert_eq!(
        update(&code, &[Change::Rerouted(id.clone(), bent())]),
        code.replacen("top:0 top:0", "bottom:60 300,200 300,-20 top:40", 1)
    );
    // RouteCommentsTest.nullRemovesEveryValidLineOfThatRelationOnly
    let code = format!(
        "{BASE}%% @route {ID} top:0 top:0\n%% @route Animal Dog extension none solid 1 top:0 top:0\n%% @route {ID} left:1 left:1\n%% @route {ID} middle:1 top:0\nclass A"
    );
    let output = update(&code, &[Change::RouteReset(id.clone())]);
    assert_eq!(
        output,
        format!(
            "{BASE}%% @route Animal Dog extension none solid 1 top:0 top:0\n%% @route {ID} middle:1 top:0\nclass A"
        )
    );
    assert!(read(&parse(&output)).route.is_empty());
    // CommentSpaceTest.anIndentedRouteLineIsReplaced; UnicodeIndentBridgeTest.anIndentedRouteLineIsUpdatedOnce
    let code = format!("{BASE}\u{a0}%% @route {ID} top:0 top:0\n");
    let output = update(&code, &[Change::Rerouted(id.clone(), straight())]);
    assert_eq!(output, code.replace("top:0 top:0", "right:10 left:5"));
    assert_eq!(read(&parse(&output)).route[&id], straight());
    assert_eq!(update(&output, &[Change::RouteReset(id)]), BASE);
}

#[test]
fn route_insertion_and_invalid_lines() {
    let id = ids(BASE).remove(0);
    for invalid in [
        "top:10",
        "middle:10 top:10",
        "top:-1 top:10",
        "top:10 1.5,2 top:10",
        "top:10 99999999999,2 top:10",
    ] {
        // RouteCommentsTest.malformedLinesAreOrdinaryComments
        let code = format!(
            "{BASE}%% @route {ID} {invalid}\n%% @route Animal Dog extension none solid x top:10 top:10\n%% @route {ID} top:1 5,5 top:2\n"
        );
        assert_eq!(
            read(&parse(&code)).route[&id].to_string(),
            "top:1 5,5 top:2"
        );
    }
    // RouteCommentsTest.newLinesGoAfterOtherRoutesThenAfterBoxCommentsThenAfterTheHeader
    let code = "classDiagram\n%% @layout A 0 0\n%% @size A 100 50\nAnimal <|-- Dog\nA -- B\n";
    let other = ids(code).remove(1);
    let output = update(
        code,
        &[
            Change::Rerouted(id.clone(), bent()),
            Change::Rerouted(other.clone(), straight()),
        ],
    );
    assert!(output.contains(&format!(
        "%% @size A 100 50\n%% @route {ID} {}\n%% @route {other} {}",
        bent(),
        straight()
    )));
    // RouteCommentsTest.writeAllDoesSeveralAtOnceAndOtherBoxCommentsAreNotRoutes
    let output = update(
        &output,
        &[
            Change::RouteReset(other),
            Change::Rerouted(id.clone(), straight()),
        ],
    );
    let read = read(&parse(&output));
    assert_eq!(read.route.len(), 1);
    assert_eq!(read.layout.len(), 1);
    assert_eq!(read.size.len(), 1);
    // DiagramDeclarationTest.aRouteStillGoesAfterTheClassDeclaration
    let code = "%% 그림 설명\n\nclassDiagram  \nAnimal <|-- Dog\n";
    assert!(
        update(code, &[Change::Rerouted(id, straight())])
            .starts_with("%% 그림 설명\n\nclassDiagram  \n%% @route")
    );
}

#[test]
fn relation_font_and_color() {
    let id = ids(BASE).remove(0);
    let target = Target::Relation(id.clone());
    let patch = StyleChange {
        fill: ColorChange::Keep,
        stroke: ColorChange::Set(Color::parse("#333").unwrap()),
    };
    let written = update(
        BASE,
        &[
            Change::FontChanged(target.clone(), FontSize(18)),
            Change::Restyled(target.clone(), patch),
        ],
    );
    assert!(written.contains(&format!("%% @font {ID} 18\n%% @style {ID} stroke:#333333")));
    let directives = read(&parse(&written));
    assert_eq!(directives.font[&target], FontSize(18));
    assert_eq!(
        directives.style[&target].stroke.as_ref().unwrap().as_str(),
        "#333333"
    );
    assert_eq!(
        update(
            &written,
            &[
                Change::FontChanged(target.clone(), FontSize::default()),
                Change::Restyled(
                    target,
                    StyleChange {
                        fill: ColorChange::Keep,
                        stroke: ColorChange::Reset
                    }
                )
            ]
        ),
        BASE
    );
}

fn text_edit(code: &str, before: &str, after: &str) -> Change {
    let start = code.find(before).unwrap();
    Change::TextEdited(TextEdit {
        range: start..start + before.len(),
        text: after.into(),
    })
}

#[test]
fn reverse_route_only_if_replacement_is_unambiguous() {
    let code = format!("{BASE}%% @route {ID} bottom:54 190,120 200,130 top:41\n");
    let output = update(
        &code,
        &[text_edit(&code, "Animal <|-- Dog", "Dog --|> Animal")],
    );
    assert_eq!(
        output,
        "classDiagram\nDog --|> Animal\n%% @route Dog Animal none extension solid 0 top:41 200,130 190,120 bottom:54\n"
    );
    let output = update(
        &code,
        &[text_edit(
            &code,
            "Animal <|-- Dog",
            "Dog --|> Animal\nDog ..> Animal",
        )],
    );
    assert!(output.ends_with(&format!(
        "%% @route {ID} bottom:54 190,120 200,130 top:41\n"
    )));
}

#[test]
fn attached_style_follows_a_uniquely_moved_statement() {
    let code = "sequenceDiagram\nparticipant A\n  %% @style fill:yellow\n  Note right of A: Ready\n  A->>A: Wait\n";
    let moved = update(
        code,
        &[text_edit(
            code,
            "  Note right of A: Ready\n  A->>A: Wait",
            "  A->>A: Wait\n  Note right of A: Ready",
        )],
    );
    assert_eq!(
        moved,
        "sequenceDiagram\nparticipant A\n  A->>A: Wait\n  %% @style fill:yellow\n  Note right of A: Ready\n"
    );
    let detached = update(
        code,
        &[text_edit(
            code,
            "  Note right of A: Ready",
            "\n  Note right of A: Ready",
        )],
    );
    assert!(read(&parse(&detached)).style.is_empty());
}

#[test]
fn rename_updates_supported_targets_but_not_unrelated_text() {
    let code = "classDiagram\nclass Cat\n%% @layout Cat 20 40\n%% @size Cat 30 50\n%% @font Cat 18\nstyle Cat stroke:blue\n%% Cat is prose\n";
    let expected = code.replacen("Cat", "Pet", 5);
    assert_eq!(
        renames(&parse(code), &parse(&expected)),
        vec![("Cat".into(), "Pet".into())]
    );
    assert_eq!(
        update(code, &[text_edit(code, "class Cat", "class Pet")]),
        expected
    );
    let code = "sequenceDiagram\nparticipant Dog\n%% @style Dog fill:blue\n%% @style lifeline:Dog stroke:red\n";
    assert_eq!(
        update(
            code,
            &[text_edit(code, "participant Dog", "participant Pet")]
        ),
        code.replace("Dog", "Pet")
    );
    let code = "classDiagram\nclass Cat\nclass Dog\nCat -- Dog\n%% @route Cat Dog none none solid 0 right:10 left:10\n%% @style Cat Dog none none solid 0 stroke:blue\n%% @font Cat Dog none none solid 0 17\n";
    // One code operation can change the declaration and all relation uses together.
    let result = update(
        code,
        &[text_edit(
            code,
            "class Cat\nclass Dog\nCat -- Dog",
            "class Pet\nclass Dog\nPet -- Dog",
        )],
    );
    assert_eq!(result, code.replace("Cat", "Pet"));
}
