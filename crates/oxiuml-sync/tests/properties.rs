//! Round trips over arbitrary document positions and surrounding comments.
use oxiuml_sync::{
    Change, Color, ColorChange, DirectivePoint, DirectiveSize, FontSize, StatementTarget,
    StyleChange, Target, read, write,
};
use oxiuml_syntax::{SourceText, parse};
use proptest::prelude::*;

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

proptest! {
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
