//! Adapt typed syntax diagnostics to user messages and legacy JSON token names.

use oxiuml_syntax::{Diagnostic, DiagnosticKind, Pos, SourceText, TokenClass};

use crate::i18n::{Msg, ParserDetail};

/// Convert a diagnostic to a message. CLI callers provide their own position prefix.
#[must_use]
pub(crate) fn message<'a>(
    error: &'a Diagnostic,
    source: Option<&'a SourceText>,
    position: Option<Pos>,
) -> Msg<'a> {
    let detail = match error.kind {
        DiagnosticKind::Syntax => {
            let ended = matches!(error.found, None | Some(TokenClass::Eof));
            let fragment = source
                .zip(error.span)
                .and_then(|(source, span)| source.slice(span))
                .filter(|text| !text.is_empty())
                .or_else(|| error.found.filter(|_| !ended).map(contract_token));
            return Msg::Syntax {
                position,
                ended,
                fragment,
                expected: &error.expected,
            };
        }
        DiagnosticKind::UnsupportedDiagram => return Msg::UnsupportedDiagram,
        DiagnosticKind::InvalidLineEnding => ParserDetail::InvalidLineEnding,
        DiagnosticKind::EntityMarkersExhausted => ParserDetail::EntityMarkersExhausted,
        DiagnosticKind::Semantic => ParserDetail::Semantic,
        DiagnosticKind::SourceAlignment => ParserDetail::SourceAlignment,
        DiagnosticKind::Backend => ParserDetail::Backend,
    };
    Msg::ParserError {
        line: position.map(|pos| pos.line),
        detail,
    }
}

/// Schema-1 spelling. Where the typed parser merges terminals, use a representative
/// legacy name; `UNKNOWN` represents a present token without a known class.
#[must_use]
pub(crate) fn contract_token(token: TokenClass) -> &'static str {
    match token {
        TokenClass::Name => "ALPHA",
        TokenClass::Newline => "NEWLINE",
        TokenClass::Eof => "EOF",
        TokenClass::Line => "LINE",
        TokenClass::DottedLine => "DOTTED_LINE",
        TokenClass::RelationEnd => "EXTENSION",
        TokenClass::StructStart => "STRUCT_START",
        TokenClass::StructStop => "STRUCT_STOP",
        TokenClass::Arrow => "SOLID_ARROW",
        TokenClass::Text => "TXT",
        TokenClass::End => "end",
        TokenClass::Member => "MEMBER",
        TokenClass::Minus => "MINUS",
        TokenClass::ClassDiagram => "classDiagram",
        TokenClass::SequenceDiagram => "sequenceDiagram",
        TokenClass::Other => "UNKNOWN",
    }
}
