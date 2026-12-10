mod adapter;
mod class;
mod diagnostic;
mod model;
mod position;
mod prep;
mod sequence;
mod source;

pub use diagnostic::{Diagnostic, DiagnosticKind, TokenClass};
pub use model::*;
pub use position::{Pos, SourceText, Span, Utf16Offset};
use source::Source;
pub use source::directive_line_indices;

/// Parse an LF-only Mermaid class or sequence diagram.
///
/// Comments exclude front matter and initialization blocks. All spans refer to
/// the original input, including front matter, whitespace, and unexpanded entities.
#[must_use]
pub fn parse(source: &str) -> Parsed {
    let text = SourceText::new(source);
    let source = Source::new(&text);
    Parsed {
        diagram: parse_source(&source).map_err(|error| vec![error]),
        comments: source.comments(),
    }
}

type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Clone, Copy)]
enum Family {
    Class,
    Sequence,
}

fn parse_source(source: &Source<'_>) -> Result<Diagram> {
    if source.input.as_str().contains('\r') {
        return Err(DiagnosticKind::InvalidLineEnding.diagnostic());
    }
    let prepared = prep::Prepared::new(source)?;
    let mut lines = source.code();
    let header = lines.next().ok_or_else(unknown_diagram)?;
    let boundary =
        |suffix: &str| !suffix.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    let (family, suffix) = [
        (Family::Class, "classDiagram-v2"),
        (Family::Class, "classDiagram"),
        (Family::Sequence, "sequenceDiagram"),
    ]
    .into_iter()
    .find_map(|(family, name)| {
        header
            .text
            .strip_prefix(name)
            .filter(|s| boundary(s))
            .map(|s| (family, s))
    })
    .ok_or_else(unknown_diagram)?;
    let rest = header.split(header.text.len() - suffix.len()).1.trim();
    let lines = (!rest.text.is_empty())
        .then_some(rest)
        .into_iter()
        .chain(lines);
    match adapter::parse(source.input, &prepared, family)? {
        adapter::Semantics::Class(model) => {
            class::project(source, model, lines).map(Diagram::Class)
        }
        adapter::Semantics::Sequence(model) => {
            sequence::project(source, model, lines).map(Diagram::Sequence)
        }
    }
}

fn unknown_diagram() -> Diagnostic {
    Diagnostic {
        expected: vec![TokenClass::ClassDiagram, TokenClass::SequenceDiagram],
        ..DiagnosticKind::UnsupportedDiagram.diagnostic()
    }
}

fn alignment_error() -> Diagnostic {
    DiagnosticKind::SourceAlignment.diagnostic()
}
