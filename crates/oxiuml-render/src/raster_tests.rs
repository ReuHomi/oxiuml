use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::{
    DashPattern, FontSpec, LineCap, LineJoin, Paint, PathSegment, Point, Rgba, Shape, Stroke,
};

fn line_paint(dash: Option<DashPattern>) -> Paint {
    Paint {
        stroke: Some(Stroke {
            color: Rgba::rgb(0, 0, 0),
            width: 1.0,
            dash,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter: 10.0,
        }),
        fill: None,
    }
}

fn is_dark(image: &RasterImage, x: u32, y: u32) -> bool {
    let index = ((y * image.width() + x) * 4) as usize;
    image.pixels()[index] < 240
        || image.pixels()[index + 1] < 240
        || image.pixels()[index + 2] < 240
}

#[test]
fn one_pixel_line_uses_java2d_half_pixel_row() {
    let fonts = Fonts::load().expect("system fonts are installed for raster tests");
    let mut list = DisplayList::new();
    list.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(0.0, 5.0)),
            PathSegment::LineTo(Point::new(16.0, 5.0)),
        ],
        closed: false,
        paint: line_paint(None),
    });
    let image = rasterize(&list, ContentRect::new(0.0, 0.0, 20.0, 12.0), 1.0, &fonts).unwrap();
    let rows: Vec<_> = (0..image.height())
        .filter(|y| (0..image.width()).any(|x| is_dark(&image, x, *y)))
        .collect();
    // Java2D puts a 1 px stroke on y+0.5; that center covers one row only.
    assert_eq!(rows, vec![25]);
}

#[test]
fn dash_pattern_length_and_phase_restart_per_path_segment() {
    let fonts = Fonts::load().expect("system fonts are installed for raster tests");
    let mut list = DisplayList::new();
    list.push(Shape::Path {
        segments: vec![
            PathSegment::MoveTo(Point::new(0.0, 0.0)),
            PathSegment::LineTo(Point::new(20.0, 0.0)),
            PathSegment::LineTo(Point::new(20.0, 20.0)),
        ],
        closed: false,
        paint: line_paint(Some(DashPattern::new(vec![8.0, 5.0]))),
    });
    let image = rasterize(&list, ContentRect::new(0.0, 0.0, 25.0, 25.0), 1.0, &fonts).unwrap();
    assert!(
        is_dark(&image, 22, 20),
        "first horizontal dash should be on"
    );
    assert!(
        !is_dark(&image, 30, 20),
        "the 5 px off interval should be clear"
    );
    assert!(
        is_dark(&image, 40, 22),
        "the vertical segment must restart its dash phase"
    );
    assert!(
        !is_dark(&image, 40, 30),
        "the vertical 5 px gap should be clear"
    );
}

#[test]
fn text_run_renders_non_empty_glyph_outlines() {
    let Ok(fonts) = Fonts::load() else {
        eprintln!("skipping text raster check: no usable system font");
        return;
    };
    let mut list = DisplayList::new();
    list.push(Shape::TextRun {
        pos: Point::new(2.0, 20.0),
        text: "Hello 한글".to_owned(),
        font: FontSpec::default(),
        color: Rgba::rgb(0, 0, 0),
    });
    let image = rasterize(&list, ContentRect::new(0.0, 0.0, 90.0, 35.0), 1.0, &fonts).unwrap();
    assert!(
        image
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] < 240)
    );
}

#[test]
fn png_and_jpg_round_trip_with_padding_and_scale() {
    let fonts = Fonts::load().expect("system fonts are installed for raster tests");
    let mut list = DisplayList::new();
    list.push(Shape::Rect {
        rect: crate::Rect::new(0.0, 0.0, 30.0, 20.0),
        paint: Paint {
            stroke: None,
            fill: Some(Rgba::rgb(20, 80, 180)),
        },
    });
    let image = rasterize(&list, ContentRect::new(0.0, 0.0, 30.0, 20.0), 2.0, &fonts).unwrap();
    assert_eq!((image.width(), image.height()), (140, 120));

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("oxiuml-render-{}-{stamp}", std::process::id()));
    let png = base.with_extension("png");
    let jpg = base.with_extension("jpg");
    image.write_png(&png).unwrap();
    image.write_jpg(&jpg).unwrap();
    assert_eq!(image::image_dimensions(&png).unwrap(), (140, 120));
    assert_eq!(image::image_dimensions(&jpg).unwrap(), (140, 120));
    std::fs::remove_file(png).unwrap();
    std::fs::remove_file(jpg).unwrap();
}
