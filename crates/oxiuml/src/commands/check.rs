//! Validate Mermaid source without producing a model.

use std::path::Path;

use crate::{
    cli::{Failure, Outcome},
    i18n::Lang,
};

use super::{read_source, report};

/// Parse the input and report any diagnostics without emitting JSON.
pub(crate) fn run(file: &Path, lang: Lang, quiet: bool) -> Result<Outcome, Failure<'_>> {
    let source = read_source(file)?;
    let parsed = oxiuml_syntax::parse(&source);
    match parsed.diagram {
        Ok(_) => Ok(Outcome::Ok),
        Err(errors) => {
            if !quiet {
                report(file, source, &errors, lang).map_err(Failure::WriteOutput)?;
            }
            Ok(Outcome::Diagnostics)
        }
    }
}
