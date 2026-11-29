//! UTF-16 range invariants, tested independently against UTF-8 and UTF-16 input slices.

use oxiuml_syntax::{Diagram, Parsed, Pos, SourceText, Span, Utf16Offset, parse};
use proptest::prelude::*;
use std::{fs, path::Path};

fn reported_spans(parsed: &Parsed) -> Vec<Span> {
    let mut spans: Vec<_> = parsed.comments.iter().map(|comment| comment.span).collect();
    match &parsed.diagram {
        Ok(Diagram::Class(diagram)) => {
            for class in &diagram.classes {
                spans.extend(class.range.head);
                spans.extend(class.range.statement);
                spans.extend(class.members.iter().map(|member| member.range));
            }
            spans.extend(diagram.relations.iter().map(|relation| relation.range));
            spans.extend(diagram.namespaces.iter().map(|namespace| namespace.range));
            spans.extend(diagram.styles.iter().map(|style| style.range));
            spans.extend(diagram.unsupported.iter().map(|feature| feature.range));
        }
        Ok(Diagram::Sequence(diagram)) => {
            spans.extend(
                diagram
                    .participants
                    .iter()
                    .map(|participant| participant.range),
            );
            spans.extend(
                diagram
                    .statements
                    .iter()
                    .map(oxiuml_syntax::Statement::span),
            );
            spans.extend(diagram.unsupported.iter().map(|feature| feature.range));
        }
        Err(diagnostics) => {
            spans.extend(diagnostics.iter().filter_map(|diagnostic| diagnostic.span));
        }
    }
    spans
}

#[test]
fn all_fixture_spans_select_original_trimmed_utf16() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for directory in [
        "docs/design/ref/parse",
        "_ref/easy-uml/docs/contracts/examples",
    ] {
        for path in fs::read_dir(base.join(directory))
            .unwrap()
            .map(|e| e.unwrap().path())
        {
            if path.extension().is_none_or(|ext| ext != "mmd") {
                continue;
            }
            let source = SourceText::new(fs::read_to_string(&path).unwrap());
            let units: Vec<_> = source.as_str().encode_utf16().collect();
            let line_starts: Vec<_> = std::iter::once(0)
                .chain(
                    units
                        .iter()
                        .enumerate()
                        .filter(|&(_, &unit)| unit == u16::from(b'\n'))
                        .map(|(i, _)| i + 1),
                )
                .collect();
            for span in reported_spans(&parse(source.as_str())) {
                let expected =
                    String::from_utf16(&units[span.start.offset.0..span.end.offset.0]).unwrap();
                assert!(!expected.is_empty(), "{}: {span:?}", path.display());
                assert_eq!(expected.trim(), expected, "{}: {span:?}", path.display());
                assert_eq!(
                    source.slice(span),
                    Some(expected.as_str()),
                    "{}: {span:?}",
                    path.display()
                );
                for pos in [span.start, span.end] {
                    assert_eq!(
                        pos.offset.0,
                        line_starts[pos.line - 1] + pos.col,
                        "{}: {pos:?}",
                        path.display()
                    );
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn arbitrary_utf8_span_round_trip(
        chars in prop::collection::vec(prop_oneof![Just('\n'), Just('🐋'), any::<char>()], 0..128),
        ends in any::<(usize, usize)>(),
    ) {
        let text: String = chars.into_iter().collect();
        let boundaries: Vec<_> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        let (a, b) = (boundaries[ends.0 % boundaries.len()], boundaries[ends.1 % boundaries.len()]);
        let (start, end) = (a.min(b), a.max(b));
        let source = SourceText::new(&text);
        let span = source.span(start..end).unwrap();
        prop_assert_eq!(source.slice(span), Some(&text[start..end]));
        for (byte, pos) in [(start, span.start), (end, span.end)] {
            let prefix = &text[..byte];
            let col = prefix.rsplit('\n').next().unwrap().encode_utf16().count();
            prop_assert_eq!(pos, Pos {
                line: prefix.split('\n').count(), col, offset: Utf16Offset(prefix.encode_utf16().count()),
            });
            prop_assert_eq!(source.byte_offset(pos.offset), Some(byte));
        }
    }

    #[test]
    fn every_generated_parser_span_slices_its_own_source(
        payload in "[a-z0-9ᄋ한글🐋🚀\u{e000}]{0,32}",
        indent in "[ \t]{0,8}",
        sequence in any::<bool>(),
    ) {
        let comment = format!("%% comment {payload}#35;");
        let declaration;
        let second;
        let third;
        let text = if sequence {
            declaration = format!("participant A as alias {payload}#35;");
            second = "participant B".to_owned();
            third = format!("A->>B: {payload}#35;");
            format!("sequenceDiagram\n{indent}{comment}\n{indent}{declaration}\n{indent}{second}\n{indent}{third}\n")
        } else {
            declaration = format!("class A[\"{payload}#35;\"]");
            second = format!("A : +read({payload}#35;)");
            third = format!("A --> B : {payload}#35;");
            format!("classDiagram\n{indent}{comment}\n{indent}{declaration}\n{indent}{second}\n{indent}{third}\n")
        };
        let parsed = parse(&text);
        prop_assert!(parsed.diagram.is_ok(), "{parsed:?}");
        let source = SourceText::new(text);
        let spans = reported_spans(&parsed);
        let raw: Vec<_> = spans.iter().map(|span| source.slice(*span).unwrap()).collect();
        let expected = [comment.as_str(), &declaration, if sequence { &second } else { &declaration },
            if sequence { &third } else { &second }];
        if sequence {
            prop_assert_eq!(raw, expected);
        } else {
            prop_assert_eq!(&raw[..4], expected);
            prop_assert_eq!(raw[4], &third);
            prop_assert_eq!(raw.len(), 5);
        }
    }
}
