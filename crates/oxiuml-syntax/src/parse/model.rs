use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Output {
    pub(super) schema: u8,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Outcome {
    Success {
        ok: bool,
        #[serde(flatten)]
        diagram: Diagram,
        comments: Vec<Comment>,
        unsupported: Vec<Unsupported>,
    },
    Failure {
        ok: bool,
        errors: Vec<Diagnostic>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Diagram {
    Class(ClassDiagram),
    Sequence(SequenceDiagram),
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Position {
    pub line: usize,
    pub col: usize,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub message: String,
    pub range: Option<Range>,
    pub expected: Vec<&'static str>,
    pub found: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Comment {
    pub text: String,
    pub range: Range,
}

#[derive(Debug, Serialize)]
pub struct Unsupported {
    pub feature: &'static str,
    pub range: Range,
}

#[derive(Debug, Default, Serialize)]
pub struct ClassDiagram {
    pub direction: Option<&'static str>,
    pub classes: Vec<Class>,
    pub relations: Vec<Relation>,
    pub namespaces: Vec<Namespace>,
    pub styles: Vec<Style>,
}

#[derive(Debug, Serialize)]
pub struct Class {
    pub name: String,
    pub label: String,
    pub generic: Option<String>,
    pub annotations: Vec<String>,
    pub namespace: Option<String>,
    pub declared: bool,
    pub range: ClassRange,
    pub members: Vec<Member>,
}

#[derive(Debug, Default, Serialize)]
pub struct ClassRange {
    pub head: Option<Range>,
    pub statement: Option<Range>,
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub kind: MemberKind,
    pub visibility: String,
    pub text: String,
    pub range: Range,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberKind {
    Field,
    Method,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub index: usize,
    pub from: String,
    pub to: String,
    pub from_end: RelationEnd,
    pub to_end: RelationEnd,
    pub line: RelationLine,
    pub label: Option<String>,
    pub from_cardinality: Option<String>,
    pub to_cardinality: Option<String>,
    pub range: Range,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RelationEnd {
    None,
    Extension,
    Composition,
    Aggregation,
    Dependency,
    Lollipop,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RelationLine {
    Solid,
    Dotted,
}

#[derive(Debug, Serialize)]
pub struct Namespace {
    pub name: String,
    pub range: Range,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub kind: StyleKind,
    pub targets: Vec<String>,
    pub style_name: Option<String>,
    pub text: String,
    pub range: Range,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleKind {
    Style,
    ClassDef,
    CssClass,
}

#[derive(Debug, Default, Serialize)]
pub struct SequenceDiagram {
    pub participants: Vec<Participant>,
    pub statements: Vec<Statement>,
}

#[derive(Debug, Serialize)]
pub struct Participant {
    pub name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: ParticipantKind,
    pub declared: bool,
    pub range: Range,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ParticipantKind {
    Participant,
    Actor,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Statement {
    Message {
        from: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        line_type: String,
        text: String,
        range: Range,
    },
    Activate {
        participant: String,
        range: Range,
    },
    Deactivate {
        participant: String,
        range: Range,
    },
    Note {
        placement: Placement,
        participants: Vec<String>,
        text: String,
        range: Range,
    },
    BlockStart {
        block: Block,
        text: String,
        range: Range,
    },
    BlockDivider {
        block: Block,
        text: String,
        range: Range,
    },
    BlockEnd {
        block: Block,
        range: Range,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Placement {
    LeftOf,
    RightOf,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Block {
    Loop,
    Alt,
    Opt,
    Par,
    ParOver,
    Critical,
    Break,
    Rect,
}
