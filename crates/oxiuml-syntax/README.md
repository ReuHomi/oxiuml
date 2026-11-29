# oxiuml-syntax

`parse(&str) -> Parsed` parses Mermaid class and sequence diagrams. It returns a typed `Diagram` or data-only `Diagnostic`s and always keeps the comment list. With the default `serde` feature, `parsed.schema1()` supplies the schema-1 success object for serialization. The caller owns error wording.

Merman 0.11.0 checks grammar and supplies semantic records. Only `parse::adapter` uses its types and token names. A separate scanner locates schema-1 declarations, statements and comments in the original input. Preparation masks front matter and protects entity spelling with unused private-use characters; the public `SourceText` converts between byte indices and UTF-16 locations.

All 11 contract fixtures and 76 full bridge references match. See [KNOWN_DIFFS.md](KNOWN_DIFFS.md) for compatibility notes.
