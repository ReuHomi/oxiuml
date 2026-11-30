//! Headless CLI commands and their shared text I/O.

pub(crate) mod check;
pub(crate) mod parse;

use std::{
    ffi::OsStr,
    fs,
    io::{self, Read, Write},
    path::Path,
};

use oxiuml_syntax::{Diagnostic, SourceText};

use crate::{cli::Failure, diagnostics, i18n::Lang};

/// Read a UTF-8 file or stdin. Normalize CRLF as when opening an editor document.
fn read_source(file: &Path) -> Result<String, Failure<'_>> {
    let mut source = if file == OsStr::new("-") {
        let mut source = String::new();
        io::stdin()
            .lock()
            .read_to_string(&mut source)
            .map(|_| source)
    } else {
        fs::read_to_string(file)
    }
    .map_err(|source| Failure::ReadInput { file, source })?;
    if source.contains("\r\n") {
        source = source.replace("\r\n", "\n");
    }
    Ok(source)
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
