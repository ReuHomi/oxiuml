use crate::{ContentRect, DisplayList, FontSpec, Fonts, Paint, Point, Rect, Rgba, Shape};

use super::{PdfError, export_pdf};

#[test]
fn pdf_has_scaled_point_page_size_and_subset_font_objects() {
    let fonts = Fonts::load().expect("system fonts are installed for PDF tests");
    let mut list = DisplayList::new();
    list.push(Shape::Rect {
        rect: Rect::new(5.0, 8.0, 30.0, 20.0),
        paint: Paint {
            stroke: None,
            fill: Some(Rgba::with_alpha(30, 120, 200, 160)),
        },
    });
    list.push(Shape::TextRun {
        pos: Point::new(8.0, 32.0),
        text: "loop [매 초]".to_owned(),
        font: FontSpec::default(),
        color: Rgba::rgb(0, 0, 0),
    });

    let pdf = export_pdf(&list, ContentRect::new(0.0, 0.0, 100.0, 60.0), 2.0, &fonts)
        .expect("valid display list exports");
    assert!(pdf.starts_with(b"%PDF"));
    assert!(pdf.len() > 500);

    let source = String::from_utf8_lossy(&pdf);
    assert!(source.contains("/MediaBox[0 0 210 150]"), "{source}");
    assert!(
        source.contains("/FontFile2") || source.contains("/FontFile3"),
        "the PDF must embed a subset font object"
    );
    assert!(source.contains("/Type/Font"));
}

#[test]
fn pdf_rejects_empty_lists_and_invalid_bounds() {
    let fonts = Fonts::load().expect("system fonts are installed for PDF tests");
    assert!(matches!(
        export_pdf(
            &DisplayList::new(),
            ContentRect::new(0.0, 0.0, 1.0, 1.0),
            1.0,
            &fonts
        ),
        Err(PdfError::EmptyDisplayList)
    ));
    let mut list = DisplayList::new();
    list.push(Shape::Rect {
        rect: Rect::new(0.0, 0.0, 1.0, 1.0),
        paint: Paint::default(),
    });
    assert!(matches!(
        export_pdf(
            &list,
            ContentRect::new(0.0, 0.0, f64::NAN, 1.0),
            1.0,
            &fonts
        ),
        Err(PdfError::InvalidBounds)
    ));
}
