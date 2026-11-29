use std::{fs, sync::Arc};

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use oxiuml_render::Fonts;

const REGULAR: &str = "diagram regular";
const BOLD: &str = "diagram bold";
const ITALIC: &str = "diagram italic";
const BOLD_ITALIC: &str = "diagram bold italic";

pub(super) fn family(bold: bool, italic: bool) -> FontFamily {
    FontFamily::Name(
        match (bold, italic) {
            (false, false) => REGULAR,
            (true, false) => BOLD,
            (false, true) => ITALIC,
            (true, true) => BOLD_ITALIC,
        }
        .into(),
    )
}

pub(super) fn install(ctx: &Context, fonts: &Fonts) {
    let mut definitions = FontDefinitions::default();
    let mut faces = Vec::new();
    for (index, path) in fonts.files().enumerate() {
        let Ok(data) = fs::read(path) else {
            continue;
        };
        let file = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let bold =
            file.contains("bold") || matches!(file.as_str(), "arialbd" | "arialbi" | "malgunbd");
        let italic = file.contains("italic")
            || file.contains("oblique")
            || matches!(file.as_str(), "ariali" | "arialbi");
        let key = format!("oxiuml-{index}");
        definitions
            .font_data
            .insert(key.clone(), Arc::new(FontData::from_owned(data)));
        faces.push((key, bold, italic));
    }
    let default = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let plain: Vec<_> = faces
        .iter()
        .filter(|(_, b, i)| !b && !i)
        .map(|(key, _, _)| key.clone())
        .collect();
    for (b, i) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut names: Vec<_> = faces
            .iter()
            .filter(|(_, bold, italic)| (*bold, *italic) == (b, i))
            .map(|(key, _, _)| key.clone())
            .collect();
        if b || i {
            names.extend(plain.iter().cloned());
        }
        names.extend(default.iter().cloned());
        definitions.families.insert(family(b, i), names);
    }
    // Keep the editor's monospace Latin face; use the diagram's OS fonts for missing glyphs.
    let mut monospace = definitions
        .families
        .remove(&FontFamily::Monospace)
        .unwrap_or_default();
    monospace.extend(plain.iter().cloned());
    let monospace = monospace
        .into_iter()
        .filter_map(|key| {
            let mut editor_face = definitions.font_data.get(&key)?.as_ref().clone();
            editor_face.tweak.tab_size = 2.0;
            let name = format!("editor {key}");
            definitions
                .font_data
                .insert(name.clone(), Arc::new(editor_face));
            Some(name)
        })
        .collect();
    definitions
        .families
        .insert(FontFamily::Monospace, monospace);
    definitions
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .splice(..0, plain);
    ctx.set_fonts(definitions);
}
