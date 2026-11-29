use super::Span;

/// Data for a localized parse report; contains no human-readable message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Location in the original source, if the parser can determine one.
    pub span: Option<Span>,
    /// Type of failure.
    pub kind: DiagnosticKind,
    /// Token classes accepted at the reported location, in parser order.
    pub expected: Vec<TokenClass>,
    /// Actual token class, if known.
    pub found: Option<TokenClass>,
}

/// Type of parse failure, independent of the parser backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// The first declaration was not a supported diagram type.
    UnsupportedDiagram,
    /// The source contains a carriage return; the parser accepts LF only.
    InvalidLineEnding,
    /// Too few unused BMP private-use characters to protect entity spelling.
    EntityMarkersExhausted,
    /// A token or production could not be read.
    Syntax,
    /// The input violated a semantic rule of the diagram type.
    Semantic,
    /// The source scanner could not align its spans with the semantic model.
    SourceAlignment,
    /// The parser backend could not process the source.
    Backend,
}

/// Token categories suitable for localization rather than parser-specific token names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenClass {
    /// Identifier, numeral, or quoted name.
    Name,
    /// End of line.
    Newline,
    /// End of input.
    Eof,
    /// Solid class relation stroke (`--`).
    Line,
    /// Dotted class relation stroke (`..`).
    DottedLine,
    /// Class relation endpoint marker.
    RelationEnd,
    /// Opening structure brace.
    StructStart,
    /// Closing structure brace.
    StructStop,
    /// Sequence message arrow.
    Arrow,
    /// Text following a colon.
    Text,
    /// Sequence block terminator (`end`).
    End,
    /// Class member.
    Member,
    /// Isolated `-`.
    Minus,
    /// Class diagram declaration.
    ClassDiagram,
    /// Sequence diagram declaration.
    SequenceDiagram,
    /// A known-present token without a localized category.
    Other,
}

impl DiagnosticKind {
    pub(super) fn diagnostic(self) -> Diagnostic {
        Diagnostic {
            span: None,
            kind: self,
            expected: Vec::new(),
            found: None,
        }
    }
}
