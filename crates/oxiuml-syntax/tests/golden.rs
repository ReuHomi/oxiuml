use eu_core::parse::parse;
use serde_json::Value;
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
    assert!(inputs.len() >= 11, "expected all eleven contract examples");

    let mut differences = Vec::new();
    for input in inputs {
        let name = input.file_stem().unwrap().to_string_lossy();
        let source = fs::read_to_string(&input).unwrap();
        let actual = serde_json::to_value(parse(&source)).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(input.with_extension("json")).unwrap())
                .unwrap();
        if actual == expected {
            eprintln!("PASS {name}");
        } else {
            differences.push(format!(
                "{name}:\nexpected: {expected:#}\nactual: {actual:#}"
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n\n"));
}

#[test]
fn ranges_use_raw_utf16_with_frontmatter_and_astral_text() {
    let source = "---\ntitle: test\n---\nsequenceDiagram\n  %% 🚀 note\n  A->>B: 🌏 #9829;\n";
    let value = serde_json::to_value(parse(source)).unwrap();
    assert_eq!(value["ok"], true, "{value:#}");
    let statement = &value["statements"][0];
    assert_eq!(statement["text"], "🌏 #9829;");
    assert_eq!(
        statement["range"],
        serde_json::json!({
            "start": {"line": 6, "col": 2, "offset": source[..source.find("A->>").unwrap()].encode_utf16().count()},
            "end": {"line": 6, "col": 18, "offset": source.trim_end().encode_utf16().count()}
        })
    );
}
