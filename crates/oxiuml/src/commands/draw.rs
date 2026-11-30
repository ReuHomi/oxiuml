use std::{
    io::{self, Write},
    path::Path,
};

use oxiuml_diagram::Layout;
use oxiuml_render::{Fonts, RenderMeasure};
use oxiuml_syntax::{Parsed, SourceText};

use crate::{
    cli::{Failure, Outcome},
    export::{self, Format},
    i18n::Lang,
};

use super::{read_source, report};

pub(crate) fn render<'a>(
    file: &'a Path,
    output: &Path,
    scale: f64,
    lang: Lang,
    quiet: bool,
) -> Result<Outcome, Failure<'a>> {
    let format = if output == Path::new("-") {
        Format::Svg
    } else {
        Format::of(output).ok_or(Failure::OutputExtension)?
    };
    if !export::valid_scale(scale) {
        return Err(Failure::ExportScale);
    }
    let Some(Prepared { layout, fonts, .. }) = prepared(file, lang, quiet)? else {
        return Ok(Outcome::Diagnostics);
    };
    export::export(layout.elements(), format, scale, &fonts, output)
        .map_err(Failure::WriteOutput)?;
    Ok(Outcome::Ok)
}

pub(crate) fn layout(
    file: &Path,
    write: bool,
    lang: Lang,
    quiet: bool,
) -> Result<Outcome, Failure<'_>> {
    if write && file == Path::new("-") {
        return Err(Failure::CannotWriteStdin);
    }
    let Some(Prepared {
        source,
        parsed,
        layout,
        ..
    }) = prepared(file, lang, quiet)?
    else {
        return Ok(Outcome::Diagnostics);
    };
    if write {
        let indexed = SourceText::new(&source);
        let changes = oxiuml_diagram::commit::pin_boxes(&layout);
        let edits = oxiuml_sync::write(&indexed, &parsed, &changes).map_err(write_error)?;
        if !edits.is_empty() {
            let mut pinned = source;
            for edit in edits {
                edit.apply(&mut pinned).map_err(write_error)?;
            }
            crate::storage::save_source(file, &pinned).map_err(Failure::WriteOutput)?;
        }
    }
    let rows: Vec<_> = layout
        .elements()
        .iter()
        .map(|e| {
            serde_json::json!({
                "key": e.key.to_string(),
                "kind": e.kind.to_string(),
                "x": e.bounds.origin.x,
                "y": e.bounds.origin.y,
                "width": e.bounds.size.width,
                "height": e.bounds.size.height,
            })
        })
        .collect();
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &rows).map_err(Failure::JsonOutput)?;
    writeln!(stdout).map_err(Failure::WriteOutput)?;
    Ok(Outcome::Ok)
}

struct Prepared {
    source: String,
    parsed: Parsed,
    layout: Layout,
    fonts: Fonts,
}

fn prepared(file: &Path, lang: Lang, quiet: bool) -> Result<Option<Prepared>, Failure<'_>> {
    let source = read_source(file)?;
    let parsed = oxiuml_syntax::parse(&source);
    let diagram = match &parsed.diagram {
        Ok(diagram) => diagram,
        Err(errors) => {
            if !quiet {
                report(file, source, errors, lang).map_err(Failure::WriteOutput)?;
            }
            return Ok(None);
        }
    };
    let fonts = Fonts::load().map_err(write_error)?;
    let layout = oxiuml_diagram::layout(
        diagram,
        &oxiuml_sync::read(&parsed),
        None,
        &RenderMeasure::new(&fonts),
    );
    Ok(Some(Prepared {
        source,
        parsed,
        layout,
        fonts,
    }))
}

fn write_error(error: impl std::error::Error + Send + Sync + 'static) -> Failure<'static> {
    Failure::WriteOutput(io::Error::other(error))
}
