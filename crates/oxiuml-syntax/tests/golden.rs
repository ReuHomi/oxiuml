//! Schema-1 contract cases, including errors from the original Jison grammar.
#![cfg(feature = "serde")]

use oxiuml_syntax::{Diagnostic, DiagnosticKind, TokenClass, parse};
use serde_json::{Value, json};
use std::{fs, path::Path};

#[test]
fn schema_1_goldens() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_ref/easy-uml/docs/contracts/examples");
    let mut inputs: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
        .collect();
    inputs.sort();
    assert_eq!(inputs.len(), 11);
    for input in inputs {
        let source = fs::read_to_string(&input).unwrap();
        let parsed = parse(&source);
        let actual = match parsed.schema1() {
            Ok(schema) => serde_json::to_value(schema).unwrap(),
            Err(errors) => {
                json!({"schema": 1, "ok": false, "errors": errors.iter().map(jison_error).collect::<Vec<_>>() })
            }
        };
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(input.with_extension("json")).unwrap())
                .unwrap();
        assert_eq!(actual, expected, "{}", input.display());
    }
}

fn jison_error(error: &Diagnostic) -> Value {
    let message = match error.kind {
        DiagnosticKind::UnsupportedDiagram => "지원하지 않는 다이어그램 종류".to_owned(),
        DiagnosticKind::InvalidLineEnding => "줄바꿈은 \\n만 허용한다".to_owned(),
        DiagnosticKind::EntityMarkersExhausted => {
            "U+E000..U+F8FF에서 엔티티 표시 문자 두 개를 찾지 못했다".to_owned()
        }
        DiagnosticKind::Syntax => {
            format!("Parse error on line {}:", error.span.unwrap().start.line)
        }
        DiagnosticKind::Semantic | DiagnosticKind::Backend | DiagnosticKind::SourceAlignment => {
            panic!("unexpected diagnostic {error:?}")
        }
    };
    json!({"message": message, "range": error.span,
        "expected": error.expected.iter().copied().map(jison_token).collect::<Vec<_>>(),
        "found": error.found.map(jison_token) })
}

fn jison_token(class: TokenClass) -> &'static str {
    match class {
        TokenClass::Line => "LINE",
        TokenClass::DottedLine => "DOTTED_LINE",
        TokenClass::Minus => "MINUS",
        TokenClass::ClassDiagram => "classDiagram",
        TokenClass::SequenceDiagram => "sequenceDiagram",
        // These localized categories group several Jison terminals. The contract errors do not use them.
        _ => panic!("no fixture spelling for {class:?}"),
    }
}
