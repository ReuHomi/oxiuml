//! Shared file export for the CLI and the current GUI canvas.

use std::{io, path::Path};

use oxiuml_diagram::Element;
use oxiuml_render::{ContentRect, Fonts, RenderMeasure, Theme};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Format {
    Png,
    Jpg,
    Svg,
    Pdf,
}

impl Format {
    pub(crate) fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpg),
            "svg" => Some(Self::Svg),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    #[cfg(feature = "gui")]
    pub(crate) fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Png => &["png"],
            Self::Jpg => &["jpg", "jpeg"],
            Self::Svg => &["svg"],
            Self::Pdf => &["pdf"],
        }
    }

    #[cfg(feature = "gui")]
    pub(crate) fn filter(self) -> crate::i18n::Label {
        use crate::i18n::Label;
        match self {
            Self::Png => Label::PngFilter,
            Self::Jpg => Label::JpgFilter,
            Self::Svg => Label::SvgFilter,
            Self::Pdf => Label::PdfFilter,
        }
    }
}

pub(crate) fn valid_scale(scale: f64) -> bool {
    scale.is_finite() && scale > 0.0
}

pub(crate) fn export(
    elements: &[Element],
    format: Format,
    scale: f64,
    fonts: &Fonts,
    output: &Path,
) -> io::Result<()> {
    use std::io::Write;

    if elements.is_empty() {
        return Err(io::Error::other("There is no diagram to export."));
    }
    let [left, top, right, bottom] = elements.iter().fold(
        [f64::INFINITY, f64::INFINITY, -20.0, -20.0],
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
    let content = ContentRect::new(left, top, right - left, bottom - top);
    let display = oxiuml_render::draw_layout(elements, &Theme::light(), &RenderMeasure::new(fonts));
    match format {
        Format::Svg => {
            let svg = oxiuml_render::export_svg(&display, content, scale);
            if output == Path::new("-") {
                io::stdout().lock().write_all(svg.as_bytes())
            } else {
                crate::storage::replace(output, svg.as_bytes())
            }
        }
        Format::Pdf => {
            let pdf = oxiuml_render::export_pdf(&display, content, scale, fonts)
                .map_err(io::Error::other)?;
            crate::storage::replace(output, &pdf)
        }
        Format::Png | Format::Jpg => {
            let pixels =
                ((content.width + 40.0) * scale).ceil() * ((content.height + 40.0) * scale).ceil();
            if pixels > 80_000_000.0 {
                return Err(io::Error::from(io::ErrorKind::FileTooLarge));
            }
            let image = oxiuml_render::rasterize(&display, content, scale, fonts)
                .map_err(io::Error::other)?;
            let output = crate::storage::destination(output);
            let temp = crate::storage::temporary(&output)?.into_temp_path();
            match format {
                Format::Png => image.write_png(&temp),
                _ => image.write_jpg(&temp),
            }
            .map_err(io::Error::other)?;
            #[cfg(unix)]
            crate::storage::keep_permissions(&temp, &output)?;
            temp.persist(&output).map_err(|error| error.error)
        }
    }
}
