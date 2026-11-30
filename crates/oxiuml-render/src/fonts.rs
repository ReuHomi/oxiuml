//! Operating-system font discovery and per-character fallback.

use std::path::{Path, PathBuf};

use ab_glyph::{Font, FontArc};
use thiserror::Error;

/// A loaded font set in Java logical `SansSerif` fallback order.
#[derive(Debug, Clone)]
pub struct Fonts {
    families: Vec<FontFamily>,
}

/// A failure to locate or parse any usable system font.
#[derive(Debug, Error)]
pub enum FontLoadError {
    /// No candidate font file was present or readable.
    #[error("no usable system font was found (searched {searched} candidate files)")]
    NoUsableFont {
        /// Number of candidate file paths checked.
        searched: usize,
    },
}

#[derive(Debug, Clone)]
struct FontFamily {
    name: &'static str,
    regular: Option<FontFace>,
    bold: Option<FontFace>,
    italic: Option<FontFace>,
    bold_italic: Option<FontFace>,
}

#[derive(Debug, Clone)]
struct FontFace {
    font: FontArc,
    path: PathBuf,
}

/// A chosen face and whether its outline needs synthetic oblique.
#[derive(Clone, Copy)]
pub(crate) struct SelectedFont<'a> {
    pub(crate) font: &'a FontArc,
    pub(crate) synthetic_oblique: bool,
}

/// Candidate font filenames in preference order for one family/style.
#[derive(Clone, Copy)]
struct FontFiles {
    name: &'static str,
    regular: &'static [&'static str],
    bold: &'static [&'static str],
    italic: &'static [&'static str],
    bold_italic: &'static [&'static str],
}

impl Fonts {
    /// Locate and load the platform's diagram fonts.
    ///
    /// Windows prefers Arial and then Malgun Gothic. Other systems prefer
    /// Arial/Helvetica or Liberation/DejaVu Sans, followed by a CJK face.
    /// Missing individual styles are supplied by the closest available face.
    ///
    /// # Errors
    ///
    /// Returns [`FontLoadError::NoUsableFont`] when no candidate font file loads.
    pub fn load() -> Result<Self, FontLoadError> {
        load_from_roots(&roots_with_subdirs(), platform_font_files())
    }

    /// Return paths of all loaded font files, in fallback order.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.families.iter().flat_map(|family| {
            [
                &family.regular,
                &family.bold,
                &family.italic,
                &family.bold_italic,
            ]
            .into_iter()
            .flatten()
            .map(|face| face.path.as_path())
        })
    }

    /// Return whether the Windows P0 Arial and Malgun faces are both available.
    pub fn has_windows_reference_fonts(&self) -> bool {
        self.families
            .iter()
            .any(|family| family.name == "Arial" && family.regular.is_some())
            && self
                .families
                .iter()
                .any(|family| family.name == "Malgun Gothic" && family.regular.is_some())
    }

    pub(crate) fn primary(&self, bold: bool, italic: bool) -> SelectedFont<'_> {
        let family = &self.families[0];
        let (face, synthetic_oblique) = family.style_face(bold, italic);
        SelectedFont {
            font: &face.font,
            synthetic_oblique,
        }
    }

    pub(crate) fn for_char(&self, character: char, bold: bool, italic: bool) -> SelectedFont<'_> {
        for family in &self.families {
            let (face, synthetic_oblique) = family.style_face(bold, italic);
            if face.font.glyph_id(character).0 != 0 {
                return SelectedFont {
                    font: &face.font,
                    synthetic_oblique,
                };
            }
        }
        self.primary(bold, italic)
    }

    pub(crate) fn file_for_char(&self, character: char, bold: bool, italic: bool) -> (&Path, bool) {
        for family in &self.families {
            let (face, synthetic_oblique) = family.style_face(bold, italic);
            if face.font.glyph_id(character).0 != 0 {
                return (&face.path, synthetic_oblique);
            }
        }
        let (face, synthetic_oblique) = self.families[0].style_face(bold, italic);
        (&face.path, synthetic_oblique)
    }
}

impl FontFamily {
    fn has_any_face(&self) -> bool {
        self.regular.is_some()
            || self.bold.is_some()
            || self.italic.is_some()
            || self.bold_italic.is_some()
    }

    fn style_face(&self, bold: bool, italic: bool) -> (&FontFace, bool) {
        let (face, real_italic) = match (bold, italic) {
            (true, true) => self
                .bold_italic
                .as_ref()
                .map(|face| (face, true))
                .or_else(|| self.italic.as_ref().map(|face| (face, true)))
                .or_else(|| self.bold.as_ref().map(|face| (face, false))),
            (true, false) => self.bold.as_ref().map(|face| (face, false)),
            (false, true) => self.italic.as_ref().map(|face| (face, true)),
            (false, false) => self.regular.as_ref().map(|face| (face, false)),
        }
        .or_else(|| self.regular.as_ref().map(|face| (face, false)))
        .or_else(|| self.bold.as_ref().map(|face| (face, false)))
        .or_else(|| self.italic.as_ref().map(|face| (face, true)))
        .or_else(|| self.bold_italic.as_ref().map(|face| (face, true)))
        .unwrap_or_else(|| unreachable!("empty font families are not retained"));
        (face, italic && !real_italic)
    }
}

fn load_from_roots(roots: &[PathBuf], candidates: Vec<FontFiles>) -> Result<Fonts, FontLoadError> {
    let mut searched = 0;
    let families: Vec<_> = candidates
        .into_iter()
        .map(|files| FontFamily {
            name: files.name,
            regular: load_face(roots, files.regular, &mut searched),
            bold: load_face(roots, files.bold, &mut searched),
            italic: load_face(roots, files.italic, &mut searched),
            bold_italic: load_face(roots, files.bold_italic, &mut searched),
        })
        .filter(FontFamily::has_any_face)
        .collect();
    if families.is_empty() {
        Err(FontLoadError::NoUsableFont { searched })
    } else {
        Ok(Fonts { families })
    }
}

fn load_face(roots: &[PathBuf], names: &[&str], searched: &mut usize) -> Option<FontFace> {
    for root in roots {
        for name in names {
            let path = root.join(name);
            *searched += 1;
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(FontFace { font, path });
            }
        }
    }
    None
}

fn font_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(windows) = std::env::var_os("WINDIR") {
            roots.push(PathBuf::from(windows).join("Fonts"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            roots.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        roots.extend([
            PathBuf::from("/System/Library/Fonts"),
            PathBuf::from("/System/Library/Fonts/Supplemental"),
            PathBuf::from("/Library/Fonts"),
        ]);
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join("Library/Fonts"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        roots.extend([
            PathBuf::from("/usr/share/fonts"),
            PathBuf::from("/usr/local/share/fonts"),
        ]);
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join(".local/share/fonts"));
            roots.push(PathBuf::from(home).join(".fonts"));
        }
        if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
            roots.push(PathBuf::from(data).join("fonts"));
        }
    }
    roots
}

#[cfg(target_os = "windows")]
fn platform_font_files() -> Vec<FontFiles> {
    vec![
        FontFiles {
            name: "Arial",
            regular: &["arial.ttf"],
            bold: &["arialbd.ttf"],
            italic: &["ariali.ttf"],
            bold_italic: &["arialbi.ttf"],
        },
        FontFiles {
            name: "Malgun Gothic",
            regular: &["malgun.ttf"],
            bold: &["malgunbd.ttf"],
            italic: &[],
            bold_italic: &[],
        },
        FontFiles {
            name: "Segoe UI Symbol",
            regular: &["seguisym.ttf"],
            bold: &[],
            italic: &[],
            bold_italic: &[],
        },
    ]
}

#[cfg(target_os = "macos")]
fn platform_font_files() -> Vec<FontFiles> {
    vec![
        FontFiles {
            name: "Arial",
            regular: &["Arial.ttf"],
            bold: &["Arial Bold.ttf"],
            italic: &["Arial Italic.ttf"],
            bold_italic: &["Arial Bold Italic.ttf"],
        },
        FontFiles {
            name: "Helvetica",
            regular: &["Helvetica.ttc", "Helvetica.ttf"],
            bold: &["HelveticaNeue.ttc", "Helvetica Bold.ttf"],
            italic: &["Helvetica Oblique.ttf"],
            bold_italic: &["Helvetica Bold Oblique.ttf"],
        },
        FontFiles {
            name: "Apple SD Gothic Neo",
            regular: &["AppleSDGothicNeo.ttc", "Apple SD Gothic Neo.ttf"],
            bold: &["AppleSDGothicNeo-Bold.otf", "Apple SD Gothic Neo Bold.ttf"],
            italic: &[],
            bold_italic: &[],
        },
    ]
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn platform_font_files() -> Vec<FontFiles> {
    vec![
        FontFiles {
            name: "Arial",
            regular: &["Arial.ttf", "arial.ttf"],
            bold: &["Arial_Bold.ttf", "arialbd.ttf"],
            italic: &["Arial_Italic.ttf", "ariali.ttf"],
            bold_italic: &["Arial_Bold_Italic.ttf", "arialbi.ttf"],
        },
        FontFiles {
            name: "Liberation Sans",
            regular: &["LiberationSans-Regular.ttf"],
            bold: &["LiberationSans-Bold.ttf"],
            italic: &["LiberationSans-Italic.ttf"],
            bold_italic: &["LiberationSans-BoldItalic.ttf"],
        },
        FontFiles {
            name: "DejaVu Sans",
            regular: &["DejaVuSans.ttf"],
            bold: &["DejaVuSans-Bold.ttf"],
            italic: &["DejaVuSans-Oblique.ttf"],
            bold_italic: &["DejaVuSans-BoldOblique.ttf"],
        },
        FontFiles {
            name: "Noto Sans",
            regular: &["NotoSans-Regular.ttf"],
            bold: &["NotoSans-Bold.ttf"],
            italic: &["NotoSans-Italic.ttf"],
            bold_italic: &["NotoSans-BoldItalic.ttf"],
        },
        FontFiles {
            name: "Noto Sans CJK",
            regular: &[
                "NotoSansCJK-Regular.ttc",
                "NotoSansCJKkr-Regular.otf",
                "NotoSansKR-Regular.otf",
            ],
            bold: &[
                "NotoSansCJK-Bold.ttc",
                "NotoSansCJKkr-Bold.otf",
                "NotoSansKR-Bold.otf",
            ],
            italic: &[],
            bold_italic: &[],
        },
    ]
}

#[cfg(target_os = "linux")]
fn extra_font_roots() -> Vec<PathBuf> {
    [
        "/usr/share/fonts/truetype/liberation",
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/truetype/noto",
        "/usr/share/fonts/opentype/noto",
        "/usr/local/share/fonts/truetype",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

#[cfg(not(target_os = "linux"))]
fn extra_font_roots() -> Vec<PathBuf> {
    Vec::new()
}

fn roots_with_subdirs() -> Vec<PathBuf> {
    let mut roots = font_roots();
    roots.extend(extra_font_roots());
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_search_returns_a_typed_error_when_no_font_exists() {
        let roots = [std::env::temp_dir().join("oxiuml-render-no-fonts")];
        let candidates = vec![FontFiles {
            name: "missing",
            regular: &["definitely-missing-font.ttf"],
            bold: &[],
            italic: &[],
            bold_italic: &[],
        }];
        let result = load_from_roots(&roots, candidates);
        assert!(matches!(
            result,
            Err(FontLoadError::NoUsableFont { searched: 1 })
        ));
    }

    #[test]
    fn installed_font_candidates_are_reported() {
        let fonts = Fonts::load();
        if let Ok(fonts) = fonts {
            assert!(fonts.files().count() > 0);
        }
    }
}
