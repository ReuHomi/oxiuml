//! Parser throughput for a reference diagram and a generated class diagram.

mod inputs;

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use oxiuml_syntax::{Diagram, parse};

fn parse_diagrams(c: &mut Criterion) {
    let reference = inputs::REFERENCE.replace('\r', "");
    let generated = inputs::classes_50();
    assert!(parse(&reference).diagram.is_ok());
    let Diagram::Class(model) = parse(&generated).diagram.unwrap() else {
        panic!("expected the generated class diagram");
    };
    assert_eq!((model.classes.len(), model.relations.len()), (50, 100));

    c.bench_function("parse/reference", |b| {
        b.iter(|| parse(black_box(&reference)));
    });
    c.bench_function("parse/classes_50", |b| {
        b.iter(|| parse(black_box(&generated)));
    });
}

criterion_group!(benches, parse_diagrams);
criterion_main!(benches);
