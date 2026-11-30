//! Rasterization and PNG file export for a large diagram.

#[path = "../../oxiuml-diagram/benches/scene/mod.rs"]
mod scene;

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use oxiuml_diagram::Element;
use oxiuml_render::{ContentRect, Fonts, RenderMeasure, Theme, draw_layout, rasterize};

fn content_rect(elements: &[Element]) -> ContentRect {
    let [left, top, right, bottom] = elements.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |[left, top, right, bottom], element| {
            let bounds = element.bounds;
            let x = f64::from(bounds.origin.x);
            let y = f64::from(bounds.origin.y);
            [
                left.min(x),
                top.min(y),
                right.max(x + f64::from(bounds.size.width)),
                bottom.max(y + f64::from(bounds.size.height)),
            ]
        },
    );
    ContentRect::new(left, top, right - left, bottom - top)
}

fn export_scene(c: &mut Criterion) {
    let fonts = Fonts::load().unwrap();
    let measure = RenderMeasure::new(&fonts);
    let layout = scene::scene_500(&measure);
    let theme = Theme::light();
    let display = draw_layout(layout.elements(), &theme, &measure);
    let bounds = content_rect(layout.elements());
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("diagram.png");
    c.bench_function("export/rasterize_500", |b| {
        b.iter(|| rasterize(black_box(&display), bounds, 1.0, &fonts).unwrap());
    });
    c.bench_function("export/png_500", |b| {
        b.iter(|| {
            let elements = black_box(layout.elements());
            let display = draw_layout(elements, &theme, &measure);
            let image = rasterize(&display, content_rect(elements), 1.0, &fonts).unwrap();
            image.write_png(&path).unwrap();
        });
    });
}

criterion_group!(benches, export_scene);
criterion_main!(benches);
