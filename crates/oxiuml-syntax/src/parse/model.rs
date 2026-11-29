use super::{Diagnostic, Span};
use std::{borrow::Borrow, fmt};

/// Parsing result and the comments in the input, even on failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// The diagram, or diagnostics for the rejected input.
    pub diagram: Result<Diagram, Vec<Diagnostic>>,
    /// Raw Mermaid comments in source order.
    pub comments: Vec<Comment>,
}

/// A supported Mermaid diagram.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum Diagram {
    /// Class diagram.
    Class(ClassDiagram),
    /// Sequence diagram.
    Sequence(SequenceDiagram),
}

/// An identifier for a class, namespace, or participant in a diagram.
#[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NodeName(pub String);

impl NodeName {
    /// Borrow the original name without quotes or generic suffixes.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for NodeName {
    fn from(name: String) -> Self {
        Self(name)
    }
}

impl From<&str> for NodeName {
    fn from(name: &str) -> Self {
        Self(name.into())
    }
}

impl AsRef<str> for NodeName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for NodeName {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for NodeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

/// A source comment, excluding Mermaid initialization directives.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Comment {
    /// Trimmed original text, including `%%`.
    pub text: String,
    /// Range of that text.
    #[cfg_attr(feature = "serde", serde(rename = "range"))]
    pub span: Span,
}

/// A parsed production that the diagram renderer does not yet support.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Unsupported {
    /// Recognized feature.
    pub feature: UnsupportedFeature,
    /// Source range of the production.
    pub range: Span,
}

/// Scope of the unsupported-feature report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum UnsupportedFeature {
    /// Class diagram note.
    Note,
    /// Class link or callback.
    Click,
    /// Sequence participant group.
    Box,
    /// Sequence creation event.
    Create,
    /// Sequence destruction event.
    Destroy,
    /// Sequence links.
    Links,
    /// Sequence link.
    Link,
    /// Sequence properties.
    Properties,
    /// Sequence details.
    Details,
    /// Sequence message numbering.
    Autonumber,
}

/// Class-diagram layout direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "UPPERCASE")
)]
pub enum Direction {
    /// Top to bottom.
    Tb,
    /// Bottom to top.
    Bt,
    /// Left to right.
    Lr,
    /// Right to left.
    Rl,
}

/// The semantic and source information for a class diagram.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ClassDiagram {
    /// First explicit direction, if present.
    pub direction: Option<Direction>,
    /// Classes in discovery order.
    pub classes: Vec<Class>,
    /// Relations in source order, including duplicates.
    pub relations: Vec<Relation>,
    /// Namespace declarations with source locations.
    pub namespaces: Vec<Namespace>,
    /// Style events in source order.
    pub styles: Vec<Style>,
    /// Recognized features outside the drawing scope.
    pub unsupported: Vec<Unsupported>,
}

/// One explicit or implicit class.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Class {
    /// Name used by references to this class.
    pub name: NodeName,
    /// Display name or alias.
    pub label: String,
    /// Optional generic parameter text.
    pub generic: Option<String>,
    /// Stereotypes, without delimiters.
    pub annotations: Vec<String>,
    /// Containing namespace, if any.
    pub namespace: Option<NodeName>,
    /// Whether the source explicitly declares the class.
    pub declared: bool,
    /// Spans of the first explicit declaration, if any.
    pub range: ClassRange,
    /// Members in original source order.
    pub members: Vec<Member>,
}

/// The two independently useful parts of an explicit class declaration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ClassRange {
    /// Declaration head, including its label if given.
    pub head: Option<Span>,
    /// Declaration including its body, if any.
    pub statement: Option<Span>,
}

/// An attribute or operation on a class.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Member {
    /// Field or method as determined from its spelling.
    pub kind: MemberKind,
    /// Explicit visibility marker, if any.
    pub visibility: Visibility,
    /// Original trimmed member text.
    pub text: String,
    /// Member line, or entire external-member statement.
    pub range: Span,
}

/// Distinguishes fields from methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum MemberKind {
    /// Member text without an opening parenthesis.
    Field,
    /// Member text with an opening parenthesis.
    Method,
}

/// The leading UML visibility marker on a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Visibility {
    /// No marker.
    #[cfg_attr(feature = "serde", serde(rename = ""))]
    Unspecified,
    /// `+`
    #[cfg_attr(feature = "serde", serde(rename = "+"))]
    Public,
    /// `-`
    #[cfg_attr(feature = "serde", serde(rename = "-"))]
    Private,
    /// `#`
    #[cfg_attr(feature = "serde", serde(rename = "#"))]
    Protected,
    /// `~`
    #[cfg_attr(feature = "serde", serde(rename = "~"))]
    Package,
}

/// An ordered relation between two class names or lollipop labels.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub struct Relation {
    /// Zero-based occurrence index in this parse, not a permanent ID.
    pub index: usize,
    /// Endpoint named first in the source.
    pub from: NodeName,
    /// Endpoint named second in the source.
    pub to: NodeName,
    /// Marker drawn at the first endpoint.
    pub from_end: RelationEnd,
    /// Marker drawn at the second endpoint.
    pub to_end: RelationEnd,
    /// Line stroke.
    pub line: RelationLine,
    /// Optional label.
    pub label: Option<String>,
    /// Optional first endpoint multiplicity.
    pub from_cardinality: Option<String>,
    /// Optional second endpoint multiplicity.
    pub to_cardinality: Option<String>,
    /// Span of the relation statement.
    pub range: Span,
}

/// A marker at a class-relation endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum RelationEnd {
    /// No marker.
    None,
    /// Hollow triangle.
    Extension,
    /// Filled diamond.
    Composition,
    /// Hollow diamond.
    Aggregation,
    /// Open arrow.
    Dependency,
    /// Provided interface.
    Lollipop,
}

/// Line stroke for a class relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum RelationLine {
    /// Solid line (`--`).
    Solid,
    /// Dotted line (`..`).
    Dotted,
}

/// A located namespace block.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Namespace {
    /// Namespace identifier.
    pub name: NodeName,
    /// Span of the whole block, including braces.
    pub range: Span,
}

/// An inline or standalone class styling event.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub struct Style {
    /// Kind of styling event.
    pub kind: StyleKind,
    /// Class IDs or style definition names, depending on the kind.
    pub targets: Vec<NodeName>,
    /// Style name attached by a CSS class event.
    pub style_name: Option<String>,
    /// Source text of the styling event.
    pub text: String,
    /// Span of the text; only `:::name` for an inline CSS class event.
    pub range: Span,
}

/// Class style event kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub enum StyleKind {
    /// Style declarations applied directly to a class.
    Style,
    /// Definition of a named style.
    ClassDef,
    /// Use of a named style.
    CssClass,
}

/// The semantic and source information for a sequence diagram.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SequenceDiagram {
    /// Participants in first-use order.
    pub participants: Vec<Participant>,
    /// Sequence events in time order.
    pub statements: Vec<Statement>,
    /// Recognized features outside the drawing scope.
    pub unsupported: Vec<Unsupported>,
}

/// A sequence endpoint and its first occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Participant {
    /// Name used by messages and notes.
    pub name: NodeName,
    /// Display name or alias.
    pub label: String,
    /// Participant rendering type.
    #[cfg_attr(feature = "serde", serde(rename = "type"))]
    pub kind: ParticipantKind,
    /// Whether the first occurrence was a declaration.
    pub declared: bool,
    /// First declaration or use.
    pub range: Span,
}

/// The participant shape used by the Mermaid sequence database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum ParticipantKind {
    /// Ordinary participant.
    Participant,
    /// Human actor.
    Actor,
    /// Boundary object.
    Boundary,
    /// Control object.
    Control,
    /// Entity object.
    Entity,
    /// Database.
    Database,
    /// Collections.
    Collections,
    /// Queue.
    Queue,
}

/// A timed event in the sequence model.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(
        tag = "type",
        rename_all = "camelCase",
        rename_all_fields = "camelCase"
    )
)]
pub enum Statement {
    /// A message between participants, or its central decoration record.
    Message {
        /// Source participant.
        from: NodeName,
        /// Destination; absent on a central decoration record.
        #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
        to: Option<NodeName>,
        /// Arrow form.
        line_type: LineType,
        /// Message text.
        text: String,
        /// Message statement span.
        range: Span,
    },
    /// Start an activation bar.
    Activate {
        /// Activated participant.
        participant: NodeName,
        /// Activation statement or message span.
        range: Span,
    },
    /// End an activation bar.
    Deactivate {
        /// Deactivated participant.
        participant: NodeName,
        /// Deactivation statement or message span.
        range: Span,
    },
    /// A text note beside or over participants.
    Note {
        /// Position relative to the participants.
        placement: Placement,
        /// Referenced participants, with duplicates removed.
        participants: Vec<NodeName>,
        /// Note text.
        text: String,
        /// Note statement span.
        range: Span,
    },
    /// Start a sequence control block.
    BlockStart {
        /// Kind of block.
        block: Block,
        /// Heading or condition.
        text: String,
        /// Opening line span.
        range: Span,
    },
    /// Divide branches of a sequence control block.
    BlockDivider {
        /// Kind of block.
        block: Block,
        /// Branch heading or condition.
        text: String,
        /// Divider line span.
        range: Span,
    },
    /// End a sequence control block.
    BlockEnd {
        /// Kind of block.
        block: Block,
        /// Closing line span.
        range: Span,
    },
}

impl Statement {
    /// The original source span of this event.
    #[must_use]
    pub fn span(&self) -> Span {
        match *self {
            Self::Message { range, .. }
            | Self::Activate { range, .. }
            | Self::Deactivate { range, .. }
            | Self::Note { range, .. }
            | Self::BlockStart { range, .. }
            | Self::BlockDivider { range, .. }
            | Self::BlockEnd { range, .. } => range,
        }
    }
}

/// Message arrow style. Mermaid extensions retain their numeric line type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineType {
    /// `->>`
    Solid,
    /// `-->>`
    Dotted,
    /// `->`
    SolidOpen,
    /// `-->`
    DottedOpen,
    /// `-x`
    SolidCross,
    /// `--x`
    DottedCross,
    /// `-)`
    SolidPoint,
    /// `--)`
    DottedPoint,
    /// `<<->>`
    BidirectionalSolid,
    /// `<<-->>`
    BidirectionalDotted,
    /// Other Mermaid line type, serialized as `type_<number>`.
    Other(i32),
}

impl fmt::Display for LineType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Solid => "solid",
            Self::Dotted => "dotted",
            Self::SolidOpen => "solid_open",
            Self::DottedOpen => "dotted_open",
            Self::SolidCross => "solid_cross",
            Self::DottedCross => "dotted_cross",
            Self::SolidPoint => "solid_point",
            Self::DottedPoint => "dotted_point",
            Self::BidirectionalSolid => "bidirectional_solid",
            Self::BidirectionalDotted => "bidirectional_dotted",
            Self::Other(code) => return write!(f, "type_{code}"),
        })
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for LineType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Position of a sequence note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub enum Placement {
    /// Left of a participant.
    LeftOf,
    /// Right of a participant.
    RightOf,
    /// Over one or two participants.
    Over,
}

/// Kind of a sequence control block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Block {
    /// Repeat events.
    Loop,
    /// Alternative branches.
    Alt,
    /// Optional events.
    Opt,
    /// Parallel branches.
    Par,
    /// Overlapping parallel branches.
    ParOver,
    /// Critical section.
    Critical,
    /// Interrupted sequence.
    Break,
    /// Colored region.
    Rect,
}

/// A successful parse in the original schema-1 JSON shape.
#[cfg(feature = "serde")]
#[derive(Debug, serde::Serialize)]
#[must_use]
pub struct Schema1<'a> {
    schema: u8,
    ok: bool,
    #[serde(flatten)]
    diagram: &'a Diagram,
    comments: &'a [Comment],
}

#[cfg(feature = "serde")]
impl Parsed {
    /// Borrow the successful result in schema-1 form for serialization.
    ///
    /// # Errors
    /// Returns the diagnostics without localizing them if parsing failed.
    pub fn schema1(&self) -> Result<Schema1<'_>, &[Diagnostic]> {
        self.diagram
            .as_ref()
            .map(|diagram| Schema1 {
                schema: 1,
                ok: true,
                diagram,
                comments: &self.comments,
            })
            .map_err(Vec::as_slice)
    }
}
