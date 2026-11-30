use std::fmt::Write as _;

// The largest .mmd across the parser and visual reference inputs by byte count.
pub(crate) const REFERENCE: &str =
    include_str!("../../../../tools/refcapture/extra/sequence-all.mmd");

pub(crate) fn classes_50() -> String {
    let mut source = String::from("classDiagram\n");
    for i in 0..50 {
        writeln!(source, "class C{i} {{\n  +int value\n  +read() int\n}}").unwrap();
        writeln!(source, "C{i} --> C{} : reads", (i + 1) % 50).unwrap();
        writeln!(source, "C{i} ..> C{} : uses", (i + 5) % 50).unwrap();
    }
    source
}
