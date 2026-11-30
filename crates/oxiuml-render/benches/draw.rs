//! Display-list construction for a large diagram.

#[path = "../../oxiuml-diagram/benches/scene/mod.rs"]
mod scene;

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use oxiuml_render::{Fonts, RenderMeasure, Theme, draw_layout};

fn draw_scene(c: &mut Criterion) {
    let fonts = Fonts::load().unwrap();
    let measure = RenderMeasure::new(&fonts);
    let layout = scene::scene_500(&measure);
    let theme = Theme::light();
    c.bench_function("draw/layout_500", |b| {
        b.iter(|| draw_layout(black_box(layout.elements()), &theme, &measure));
    });
}

criterion_group!(benches, draw_scene);
criterion_main!(benches);
