//! Emit the schema-1 result defined by the original model JSON contract.

use std::{
    borrow::Cow,
    io::{self, Write},
    path::Path,
};

use oxiuml_syntax::{Diagnostic, DiagnosticKind, Span};
use serde::Serialize;

use crate::{
    cli::{Failure, Outcome},
    diagnostics::contract_token,
    i18n::Lang,
};

use super::{read_source, report};

/// Parse the input and print a schema-1 model or error object to stdout.
pub(crate) fn run(
    file: &Path,
    lang: Lang,
    quiet: bool,
    pretty: bool,
) -> Result<Outcome, Failure<'_>> {
    let source = read_source(file)?;
    let parsed = oxiuml_syntax::parse(&source);
    match parsed.schema1() {
        Ok(schema) => {
            write_json(&schema, pretty)?;
            Ok(Outcome::Ok)
        }
        Err(errors) => {
            write_json(&ErrorReport::new(errors), pretty)?;
            if !quiet {
                report(file, source, errors, lang).map_err(Failure::WriteOutput)?;
            }
            Ok(Outcome::Diagnostics)
        }
    }
}

/// Print exactly one JSON document followed by a newline.
fn write_json<T: Serialize>(value: &T, pretty: bool) -> Result<(), Failure<'static>> {
    let mut stdout = io::stdout().lock();
    let result = if pretty {
        serde_json::to_writer_pretty(&mut stdout, value)
    } else {
        serde_json::to_writer(&mut stdout, value)
    };
    result.map_err(Failure::JsonOutput)?;
    writeln!(stdout)
        .and_then(|()| stdout.flush())
        .map_err(Failure::WriteOutput)
}

/// Machine-readable failure, independent of the user's display language.
#[derive(Serialize)]
struct ErrorReport {
    schema: u8,
    ok: bool,
    errors: Vec<ContractError>,
}

impl ErrorReport {
    /// Project typed diagnostics into the original schema-1 fields.
    fn new(errors: &[Diagnostic]) -> Self {
        Self {
            schema: 1,
            ok: false,
            errors: errors.iter().map(ContractError::from).collect(),
        }
    }
}

/// Schema-1 error entry. Grouped token classes use representative legacy names.
#[derive(Serialize)]
struct ContractError {
    message: Cow<'static, str>,
    range: Option<Span>,
    expected: Vec<&'static str>,
    found: Option<&'static str>,
}

impl From<&Diagnostic> for ContractError {
    fn from(error: &Diagnostic) -> Self {
        let message = match error.kind {
            DiagnosticKind::UnsupportedDiagram => "지원하지 않는 다이어그램 종류".into(),
            DiagnosticKind::InvalidLineEnding => r"줄바꿈은 \n만 허용한다".into(),
            DiagnosticKind::EntityMarkersExhausted => {
                "U+E000..U+F8FF에서 엔티티 표시 문자 두 개를 찾지 못했다".into()
            }
            DiagnosticKind::Syntax => error.span.map_or(Cow::Borrowed("Parse error"), |span| {
                format!("Parse error on line {}:", span.start.line).into()
            }),
            DiagnosticKind::Semantic => "Invalid diagram semantics".into(),
            DiagnosticKind::SourceAlignment => "Cannot align diagram with source".into(),
            DiagnosticKind::Backend => "Parser backend error".into(),
        };
        Self {
            message,
            range: error.span,
            expected: error.expected.iter().copied().map(contract_token).collect(),
            found: error.found.map(contract_token),
        }
    }
}
