//! Full JSON comparison against the Mermaid 12.0 bridge reference files.
#![cfg(feature = "serde")]

use oxiuml_syntax::parse;
use serde_json::Value;
use std::{fs, path::Path};

#[test]
fn parse_official_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/ref/parse");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 76);
    let mut failures = Vec::new();
    for path in files {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let source = fs::read_to_string(&path).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(path.with_extension("json")).unwrap())
                .unwrap();
        let parsed = parse(&source);
        let actual = match parsed.schema1() {
            Ok(schema) => serde_json::to_value(schema).unwrap(),
            Err(errors) => {
                failures.push(format!("{name}: {errors:?}"));
                continue;
            }
        };
        compare(name, &expected, &actual, &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn compare(path: &str, expected: &Value, actual: &Value, failures: &mut Vec<String>) {
    if expected == actual {
        return;
    }
    match (expected, actual) {
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}/{i}"), a, b, failures);
            }
        }
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            for (key, value) in a {
                compare(&format!("{path}/{key}"), value, &b[key], failures);
            }
        }
        _ => failures.push(format!("{path}: expected {expected}, actual {actual}")),
    }
}
