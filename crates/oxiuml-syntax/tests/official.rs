use eu_core::parse::{Outcome, parse};
use std::{collections::HashSet, fs, path::Path};

// Acceptance only: the reference bridge additionally compares counts with Mermaid.js.
#[test]
fn parse_official_examples() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../_ref/easy-uml/mermaid-bridge/test/fixtures");
    let mut failures = Vec::new();
    for header in ["classDiagram", "sequenceDiagram"] {
        let file = path.join(format!("{header}.md"));
        let markdown = fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        let mut seen = HashSet::new();
        let (mut start, mut block) = (0, None);
        for (i, line) in markdown.split_inclusive('\n').enumerate() {
            let fence = line.trim_end_matches('\n');
            if matches!(fence, "```mermaid" | "```mermaid-example") {
                block = Some((i + 2, start + line.len()));
            }
            if fence == "```"
                && let Some((line_num, begin)) = block.take()
            {
                let code = &markdown[begin..start];
                if code.contains(header)
                    && seen.insert(code)
                    && let Outcome::Failure { errors, .. } = parse(code).outcome
                {
                    failures.push(format!("{}:{line_num}: {errors:?}", file.display()));
                }
            }
            start += line.len();
        }
        assert_eq!(
            seen.len(),
            38,
            "{}: fixture extraction changed",
            file.display()
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
