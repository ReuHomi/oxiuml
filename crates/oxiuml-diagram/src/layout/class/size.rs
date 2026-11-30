use crate::{
    ElementKey, Layout,
    geom::Size,
    measure::{FontSpec, TextMeasure},
    panel::{Line, Panel},
};
use oxiuml_sync::DirectiveSize;

use super::super::common::{capped, ceil, count};
use crate::geom::Doc;

pub(super) fn size(
    panel: &Panel,
    manual: Option<&DirectiveSize>,
    measure: &impl TextMeasure,
    key: &ElementKey,
    result: &mut Layout,
) -> Size<Doc> {
    let font = FontSpec {
        size: panel.font_size.unwrap_or_default(),
        ..FontSpec::default()
    };
    let mut text_lines = 0usize;
    let mut separators = 0usize;
    let mut width = 0.0;
    for line in &panel.lines {
        match line {
            Line::Text { text, format } => {
                text_lines += 1;
                width = f64::max(
                    width,
                    measure.layout_advance(
                        text,
                        FontSpec {
                            bold: format.bold,
                            italic: format.italic,
                            ..font
                        },
                    ),
                );
            }
            Line::Separator(_) => separators += 1,
        }
    }
    let height = count(text_lines) * (measure.layout_line_height(font) + 3.0)
        + 5.0 * count(separators)
        + 7.0;
    let mut size = Size::<Doc>::new(ceil(width + 20.0, 10).max(80), ceil(height, 10).max(30));
    if let Some(manual) = manual {
        size.width = size.width.max(ceil(f64::from(manual.width), 10));
        size.height = size.height.max(ceil(f64::from(manual.height), 10));
    }
    capped(size, key, result)
}
