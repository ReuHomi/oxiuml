//! Layout and in-progress pointer drag costs.

#[path = "../../oxiuml-syntax/benches/inputs/mod.rs"]
mod inputs;
mod scene;

use std::{hint::black_box, mem};

use criterion::{Criterion, criterion_group, criterion_main};
use oxiuml_diagram::{
    FixedMeasure,
    apply::{Canvas, apply},
    geom::{Point, View},
    interact::{
        self, Effect, Gesture, InputEvent, Modifiers, PointerButton, PointerEvent, PointerKind,
    },
    layout,
};
use oxiuml_render::{Fonts, RenderMeasure};
use oxiuml_sync::read;
use oxiuml_syntax::parse;

fn layout_diagrams(c: &mut Criterion) {
    let fonts = Fonts::load().unwrap();
    let measure = RenderMeasure::new(&fonts);
    let reference = inputs::REFERENCE.replace('\r', "");
    let generated = inputs::classes_50();
    let mut group = c.benchmark_group("layout");
    for (name, source) in [
        ("reference", reference.as_str()),
        ("classes_50", &generated),
    ] {
        let parsed = parse(source);
        let directives = read(&parsed);
        let diagram = parsed.diagram.unwrap();
        group.bench_function(format!("{name}/fixed"), |b| {
            b.iter(|| {
                layout(
                    black_box(&diagram),
                    black_box(&directives),
                    None,
                    &FixedMeasure,
                )
            });
        });
        group.bench_function(format!("{name}/render"), |b| {
            b.iter(|| layout(black_box(&diagram), black_box(&directives), None, &measure));
        });
    }
    group.finish();

    c.bench_function("pipeline/parse_layout_50", |b| {
        b.iter(|| {
            let parsed = parse(black_box(&generated));
            let directives = read(&parsed);
            layout(&parsed.diagram.unwrap(), &directives, None, &measure)
        });
    });
}

fn pointer(kind: PointerKind, x: f32, y: f32) -> InputEvent {
    InputEvent::Pointer(PointerEvent {
        pos: Point::new(x, y),
        kind,
        button: PointerButton::Left,
        modifiers: Modifiers::default(),
    })
}

fn drag(c: &mut Criterion) {
    let fonts = Fonts::load().unwrap();
    let layout = scene::scene_500(&RenderMeasure::new(&fonts));
    let bounds = layout.elements()[124].bounds;
    let view = View::default();
    let start = view.to_screen(Point::new(
        bounds.origin.x + bounds.size.width / 2,
        bounds.origin.y + bounds.size.height / 2,
    ));
    let (mut canvas, _) = apply(&Canvas::default(), layout);
    let down = pointer(PointerKind::Down, start.x, start.y);
    let mut first = pointer(PointerKind::Move, start.x + 10.0, start.y);
    let mut next = pointer(PointerKind::Move, start.x + 20.0, start.y);
    let (pressed, effects) = interact::handle(Gesture::Idle, &down, &canvas.scene(), &view);
    for effect in &effects {
        canvas.edit(effect);
    }
    let (mut gesture, effects) = interact::handle(pressed, &first, &canvas.scene(), &view);
    assert!(matches!(gesture, Gesture::DragElements { .. }));
    assert_eq!(effects, []);
    let (_, effects) = interact::handle(gesture.clone(), &next, &canvas.scene(), &view);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::MoveElements { .. }))
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::MoveRelationPoint { .. }))
    );

    c.bench_function("drag/handle_apply_500", |b| {
        b.iter(|| {
            let (active, effects) = interact::handle(
                mem::take(&mut gesture),
                black_box(&next),
                &canvas.scene(),
                &view,
            );
            for effect in &effects {
                canvas.edit(effect);
            }
            gesture = active;
            // Move the box one grid cell back and forth instead of cloning the canvas.
            mem::swap(&mut first, &mut next);
        });
    });
}

criterion_group!(benches, layout_diagrams, drag);
criterion_main!(benches);
