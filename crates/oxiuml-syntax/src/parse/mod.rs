//! Schema 1 model and parser for the Easy UML Mermaid subset.

mod class;
mod model;
mod sequence;
mod source;

use merman_core::{Error, SemanticParser};
use merman_model::semantic::SemanticDiagramModel;
pub use model::*;
use source::Source;

/// Parse the entire LF-only source. Ranges refer to the unmodified input.
pub fn parse(input: &str) -> Output {
    let outcome = match parse_source(input) {
        Ok((diagram, comments, unsupported)) => Outcome::Success {
            ok: true,
            diagram,
            comments,
            unsupported,
        },
        Err(error) => Outcome::Failure {
            ok: false,
            errors: vec![error],
        },
    };
    Output { schema: 1, outcome }
}

type Result<T> = std::result::Result<T, Diagnostic>;

fn parse_source(input: &str) -> Result<(Diagram, Vec<Comment>, Vec<Unsupported>)> {
    if input.contains('\r') {
        return Err(diagnostic("줄바꿈은 \\n만 허용한다"));
    }
    let source = Source::new(input);
    let mut lines = source.code();
    let header = lines.next().ok_or_else(unknown_diagram)?;
    let (name, remainder) = header.word();
    let rest = (!remainder.text.is_empty())
        .then_some(remainder)
        .into_iter()
        .chain(lines);
    if !matches!(
        name.text.trim_end_matches(';'),
        "classDiagram" | "classDiagram-v2" | "sequenceDiagram"
    ) {
        return Err(unknown_diagram());
    }
    let parsed = SemanticParser::new()
        .parse_diagram_sync(input)
        .map_err(|err| merman_diagnostic(&source, err))?;
    let (diagram, unsupported) = match parsed.model {
        SemanticDiagramModel::Class(model) => {
            let (diagram, unsupported) = class::project(&source, model, rest)?;
            (Diagram::Class(diagram), unsupported)
        }
        SemanticDiagramModel::Sequence(model) => {
            let (diagram, unsupported) = sequence::project(&source, model, rest)?;
            (Diagram::Sequence(diagram), unsupported)
        }
        _ => return Err(unknown_diagram()),
    };
    Ok((diagram, source.comments(), unsupported))
}

fn merman_diagnostic(source: &Source<'_>, err: Error) -> Diagnostic {
    if let Error::DiagramParse {
        diagnostic: info, ..
    } = &err
    {
        let message = info.message().lines().next().unwrap_or("");
        if let Some(span) = info.span()
            && source.input.get(span.start..span.end).is_some()
        {
            let before = &source.input[..span.start];
            let token = &source.input[span.start..span.end];
            // Jison reports a bare minus where Merman treats it as the start of a name,
            // and its location is still the preceding endpoint terminal.
            if message == "unexpected name; expected line, dotted line"
                && token.starts_with('-')
                && let Some(end) = ["<|", "|>", "()", "<", ">", "*", "o"]
                    .into_iter()
                    .find(|end| before.ends_with(end))
            {
                return source.error(
                    source.span(span.start - end.len(), span.start),
                    vec!["LINE", "DOTTED_LINE"],
                    Some("MINUS"),
                );
            }
            return source.error(source.span(span.start, span.end), vec![], None);
        }
        return diagnostic(message);
    }
    diagnostic(err.to_string())
}

// Merman protects entities before lexing with these markers; schema 1 keeps the source spelling.
fn restore_entities(text: &str) -> String {
    let mut rest = text;
    let mut restored = String::new();
    while let Some((before, marker)) = rest.split_once("ﬂ°") {
        restored.push_str(before);
        let name = marker.strip_prefix('°').unwrap_or(marker);
        if let Some((value, after)) = name.split_once("¶ß")
            && !value.is_empty()
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            restored.push('#');
            restored.push_str(value);
            restored.push(';');
            rest = after;
        } else {
            restored.push_str("ﬂ°");
            rest = marker;
        }
    }
    restored.push_str(rest);
    restored
}

fn diagnostic(message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        message: message.into(),
        range: None,
        expected: Vec::new(),
        found: None,
    }
}

fn unknown_diagram() -> Diagnostic {
    Diagnostic {
        expected: vec!["classDiagram", "sequenceDiagram"],
        ..diagnostic("지원하지 않는 다이어그램 종류")
    }
}
