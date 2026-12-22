//! Round trips over arbitrary document positions and surrounding comments.
use oxiuml_sync::{
    Change, Color, ColorChange, DirectivePoint, DirectiveSize, FontSize, StatementTarget,
    StyleChange, Target, TextEdit, read, write,
};
use oxiuml_syntax::{Diagram, SourceText, Span, parse};
use proptest::{prelude::*, sample::select};
use std::{fs, path::Path};

fn changed(input: &str, change: &Change) -> String {
    let mut text = input.to_owned();
    for edit in write(
        &SourceText::new(input),
        &parse(input),
        std::slice::from_ref(change),
    )
    .unwrap()
    {
        edit.apply(&mut text).unwrap();
    }
    text
}

/// The checked-in reference diagrams, as a corpus for mutations.
fn reference_sources() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/ref/parse");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
        .collect();
    files.sort();
    assert_ne!(files, [] as [std::path::PathBuf; 0]);
    files
        .iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .collect()
}

/// Text that is easy to misread as one byte, one token or one line.
fn fragment() -> impl Strategy<Value = &'static str> {
    select(vec![
        "\u{3000}", "\u{a0}", "\t", "\n", " ", "가", "😀", ";", ":", ",", "`", "\"", "~", "{", "}",
        "#35;", "%%", "%%{", "---\n",
    ])
}

/// Replace some spaces and insert some fragments, at positions in the range `0..=1`.
fn mutate(source: &str, spaces: &[(f64, &str)], inserts: &[(f64, &str)]) -> String {
    let mut chars: Vec<String> = source.chars().map(String::from).collect();
    for &(at, space) in spaces {
        let found: Vec<_> = (0..chars.len()).filter(|&i| chars[i] == " ").collect();
        if let Some(&i) = found.get(position(at, found.len())) {
            chars[i] = space.into();
        }
    }
    for &(at, text) in inserts {
        chars.insert(position(at, chars.len()), text.into());
    }
    chars.concat()
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn position(at: f64, len: usize) -> usize {
    (at * len as f64) as usize
}

/// One change of each source-backed type for every box, and a rename of every declaration.
fn edits(source: &SourceText, diagram: &Diagram) -> Vec<Change> {
    let boxes: Vec<(_, Option<Span>, _)> = match diagram {
        Diagram::Class(model) => model
            .classes
            .iter()
            .map(|c| (&c.name, c.range.head, Target::Class(c.name.clone())))
            .collect(),
        Diagram::Sequence(model) => model
            .participants
            .iter()
            .map(|p| {
                let target = Target::Participant(p.name.clone());
                (&p.name, p.declared.then_some(p.range), target)
            })
            .collect(),
    };
    let mut changes = Vec::new();
    for (name, declaration, target) in boxes {
        changes.push(Change::Moved(name.clone(), DirectivePoint { x: 7, y: -9 }));
        changes.push(Change::FontChanged(target.clone(), FontSize(20)));
        changes.push(Change::Restyled(
            target,
            StyleChange {
                fill: ColorChange::Set(Color::parse("red").unwrap()),
                stroke: ColorChange::Reset,
            },
        ));
        if let Some(start) = declaration.and_then(|span| source.byte_offset(span.start.offset))
            && let Some(at) = source.as_str()[start..].find(name.as_str())
        {
            let range = start + at..start + at + name.as_str().len();
            let text = "새이름".into();
            changes.push(Change::TextEdited(TextEdit { range, text }));
        }
    }
    changes
}

proptest! {
    #[test]
    fn ox17_edits_of_unusual_sources_do_not_panic(
        input in select(reference_sources()),
        spaces in prop::collection::vec((0.0..1.0, select(vec!["\u{3000}", "\u{a0}", "\t", "  "])), 0..8),
        inserts in prop::collection::vec((0.0..1.0, fragment()), 0..3),
    ) {
        let input = mutate(&input, &spaces, &inserts);
        let source = SourceText::new(input.as_str());
        let parsed = parse(&input);
        if let Ok(diagram) = &parsed.diagram {
            for change in edits(&source, diagram) {
                // An edit can be refused, but each planned replacement must apply.
                if let Ok(edits) = write(&source, &parsed, std::slice::from_ref(&change)) {
                    let mut text = input.clone();
                    for edit in edits {
                        prop_assert_eq!(edit.apply(&mut text), Ok(()), "{:?}", change);
                    }
                }
            }
        }
    }

    #[test]
    fn layout_idempotence_and_unrelated_bytes(x in any::<i32>(), y in any::<i32>(), before in "[ a-zA-Z0-9가힣😀]{0,20}", after in "[ a-zA-Z0-9가힣😀]{0,20}", existing in any::<bool>()) {
        let prefix = format!("%% {before}\nclassDiagram\n");
        let suffix = format!("\n  class A[\"그림😀\"]\n%% {after}\n");
        let input = if existing { format!("{prefix}\u{a0}%%@layout\tA   0\t0\u{3000}{suffix}") } else { format!("{}{suffix}",prefix.trim_end_matches('\n')) };
        let point=DirectivePoint { x,y };
        let change=Change::Moved("A".into(),point);
        let once=changed(&input,&change);
        let expected = if existing { format!("{prefix}\u{a0}%%@layout\tA   {x}\t{y}\u{3000}{suffix}") } else { format!("{prefix}%% @layout A {x} {y}{suffix}") };
        prop_assert_eq!(&once, &expected);
        prop_assert_eq!(read(&parse(&once)).layout["A"],point);
        prop_assert_eq!(changed(&once,&change),once);
    }

    #[test]
    fn positive_values_read_back(width in 1u32..=10000, height in 1u32..=10000, n in 1i32..=1000) {
        let input="classDiagram\nclass A\n%% unrelated 😀\n";
        let size=DirectiveSize { width, height };
        let resize=Change::Resized("A".into(),size);
        let target=Target::Class("A".into());
        let font=Change::FontChanged(target.clone(),FontSize(n));
        let out=changed(&changed(input,&resize),&font);
        prop_assert!(out.ends_with("class A\n%% unrelated 😀\n"));
        let values=read(&parse(&out));
        prop_assert_eq!(values.size["A"],size);
        prop_assert_eq!(values.font.get(&target).copied(),(n != 14).then_some(FontSize(n)));
        prop_assert_eq!(changed(&changed(&out,&resize),&font),out);
    }

    #[test]
    fn attached_styles_roundtrip(r in any::<u8>(), g in any::<u8>(), b in any::<u8>(), leading in "[ \t]{0,8}") {
        let color=Color::parse(&format!("#{r:02x}{g:02x}{b:02x}")).unwrap();
        let input=format!("sequenceDiagram\nparticipant A\n{leading}Note right of A: unchanged 😀\n");
        let target=Target::Statement(StatementTarget::Note(0));
        let change=Change::Restyled(target.clone(),StyleChange { fill:ColorChange::Set(color.clone()),stroke:ColorChange::Keep });
        let once=changed(&input,&change);
        prop_assert_eq!(&once,&format!("sequenceDiagram\nparticipant A\n{leading}%% @style fill:{color}\n{leading}Note right of A: unchanged 😀\n"));
        prop_assert_eq!(read(&parse(&once)).style.remove(&target).unwrap().fill,Some(color));
        prop_assert_eq!(changed(&once,&change),once);
    }
}
