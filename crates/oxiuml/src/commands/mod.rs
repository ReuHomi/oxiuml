//! Headless CLI commands and their shared text I/O.

pub(crate) mod check;
pub(crate) mod draw;
pub(crate) mod parse;

use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Write},
    path::Path,
};

use oxiuml_syntax::{Diagnostic, SourceText};

use crate::{
    cli::Failure,
    diagnostics,
    i18n::Lang,
    storage::{MAX_BYTES, read_normalized},
};

/// Read bounded UTF-8 from a file or stdin with the editor's normalization rules.
fn read_source(file: &Path) -> Result<String, Failure<'_>> {
    if file == OsStr::new("-") {
        read_normalized(io::stdin().lock(), MAX_BYTES)
    } else {
        File::open(file).and_then(|reader| read_normalized(reader, MAX_BYTES))
    }
    .map(|source| source.text)
    .map_err(|source| Failure::ReadInput { file, source })
}

/// Write localized diagnostics in CLI form, using 1:1 when no range is known.
fn report(file: &Path, source: String, errors: &[Diagnostic], lang: Lang) -> io::Result<()> {
    let source = SourceText::new(source);
    let mut stderr = io::stderr().lock();
    for error in errors {
        let (line, column) = error.span.map_or((1, 1), |span| {
            (span.start.line, span.start.col.saturating_add(1))
        });
        let message = diagnostics::message(error, Some(&source), None).text(lang);
        writeln!(stderr, "{}:{line}:{column}: {message}", file.display())?;
    }
    stderr.flush()
}
