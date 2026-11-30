use std::fmt::Write as _;

use oxiuml_diagram::{Layout, TextMeasure, layout};
use oxiuml_sync::{DirectivePoint, Directives};
use oxiuml_syntax::parse;

// 250 classes in a 10 x 25 grid; each class has one outgoing relation.
pub(crate) fn scene_500(measure: &impl TextMeasure) -> Layout {
    let mut source = String::from("classDiagram\n");
    let mut directives = Directives::default();
    for i in 0..250 {
        writeln!(source, "class Node{i} {{\n  +int value\n  +read() int\n}}").unwrap();
        let next = if i % 10 < 9 { i + 1 } else { (i + 10) % 250 };
        writeln!(source, "Node{i} --> Node{next} : reads").unwrap();
        directives.layout.insert(
            format!("Node{i}").as_str().into(),
            DirectivePoint {
                x: (i % 10) * 200,
                y: (i / 10) * 110,
            },
        );
    }
    let result = layout(&parse(&source).diagram.unwrap(), &directives, None, measure);
    assert_eq!(result.elements().len(), 500);
    result
}
