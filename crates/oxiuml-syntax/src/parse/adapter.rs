//! The only boundary that knows the Merman API and its token vocabulary.

use super::{
    Block, Class, ClassRange, Diagnostic, DiagnosticKind, Family, LineType, NodeName,
    ParticipantKind, Placement, Relation, RelationEnd, RelationLine, Result, SourceText, Span,
    TokenClass, alignment_error, prep::Prepared,
};
use merman_core::{Error, ParseDiagnosticSpanKind, SemanticParser};
use merman_model::{
    families::{
        class::ClassDiagramModel,
        sequence::{
            SequenceControlKind as Control, SequenceControlRole as Role, SequenceDiagramModel,
            SequenceMessageKind as Kind, SequenceNotePlacement as Note,
        },
    },
    semantic::SemanticDiagramModel,
};

type Restore<'a> = &'a Prepared<'a>;

pub(super) enum Semantics {
    Class(ClassFacts),
    Sequence(SequenceFacts),
}

pub(super) struct ClassFacts {
    pub nodes: Vec<Class>,
    pub relations: Vec<RelationFacts>,
}

pub(super) struct RelationFacts {
    from: NodeName,
    to: NodeName,
    from_end: RelationEnd,
    to_end: RelationEnd,
    line: RelationLine,
    label: Option<String>,
    from_cardinality: Option<String>,
    to_cardinality: Option<String>,
}

impl RelationFacts {
    pub fn locate(self, index: usize, range: Span) -> Relation {
        Relation {
            index,
            range,
            from: self.from,
            to: self.to,
            from_end: self.from_end,
            to_end: self.to_end,
            line: self.line,
            label: self.label,
            from_cardinality: self.from_cardinality,
            to_cardinality: self.to_cardinality,
        }
    }
}

pub(super) struct SequenceFacts {
    pub actors: Vec<(NodeName, String, ParticipantKind)>,
    pub records: Vec<SequenceRecord>,
}

pub(super) struct SequenceRecord {
    pub kind: RecordKind,
    pub from: Option<NodeName>,
    pub to: Option<NodeName>,
    pub text: String,
}

pub(super) enum RecordKind {
    Signal(LineType),
    Central(LineType),
    Activate,
    Deactivate,
    Note(Placement),
    Start(Block),
    Divider(Block),
    End(Block),
}

pub(super) fn parse(
    source: &SourceText,
    prepared: &Prepared<'_>,
    family: Family,
) -> Result<Semantics> {
    let kind = match family {
        Family::Class => "class",
        Family::Sequence => "sequence",
    };
    let parsed = SemanticParser::new()
        .parse_diagram_with_type_sync(kind, &prepared.text)
        .map_err(|error| diagnostic(source, prepared, &error))?;
    match parsed.model {
        SemanticDiagramModel::Class(model) => Ok(Semantics::Class(class_facts(model, prepared))),
        SemanticDiagramModel::Sequence(model) => {
            sequence_facts(&model, prepared).map(Semantics::Sequence)
        }
        _ => Err(DiagnosticKind::Backend.diagnostic()),
    }
}

fn class_facts(model: ClassDiagramModel, prep: Restore<'_>) -> ClassFacts {
    let nodes = model
        .classes
        .into_values()
        .map(|node| Class {
            name: prep.restore(&node.id).into(),
            label: prep.restore(&node.label),
            generic: nonempty(&node.type_param, prep),
            annotations: node.annotations.iter().map(|a| prep.restore(a)).collect(),
            namespace: node.parent.map(|p| prep.restore(&p).into()),
            declared: false,
            range: ClassRange::default(),
            members: Vec::new(),
        })
        .collect();
    let endpoint = |id: &str, end| {
        let name = if end == RelationEnd::Lollipop {
            model
                .interfaces
                .iter()
                .find(|i| i.id == id)
                .map_or(id, |i| i.label.as_str())
        } else {
            id
        };
        prep.restore(name).into()
    };
    let relations = model
        .relations
        .into_iter()
        .map(|r| {
            let from_end = relation_end(r.relation.type1);
            let to_end = relation_end(r.relation.type2);
            let cardinality = |value: Option<&str>| {
                value
                    .filter(|&c| c != "none")
                    .and_then(|c| nonempty(c, prep))
            };
            RelationFacts {
                from: endpoint(&r.id1, from_end),
                to: endpoint(&r.id2, to_end),
                from_end,
                to_end,
                line: if r.relation.line_type == 1 {
                    RelationLine::Dotted
                } else {
                    RelationLine::Solid
                },
                label: nonempty(&r.title, prep),
                from_cardinality: cardinality(r.relation_title_1.as_deref()),
                to_cardinality: cardinality(r.relation_title_2.as_deref()),
            }
        })
        .collect();
    ClassFacts { nodes, relations }
}

fn relation_end(end: i32) -> RelationEnd {
    match end {
        0 => RelationEnd::Aggregation,
        1 => RelationEnd::Extension,
        2 => RelationEnd::Composition,
        3 => RelationEnd::Dependency,
        4 => RelationEnd::Lollipop,
        _ => RelationEnd::None,
    }
}

fn nonempty(text: &str, prep: Restore<'_>) -> Option<String> {
    (!text.is_empty()).then(|| prep.restore(text))
}

fn sequence_facts(model: &SequenceDiagramModel, prep: Restore<'_>) -> Result<SequenceFacts> {
    let restore_name = |id: &str| NodeName::from(prep.restore(id));
    let actors = model
        .actor_order
        .iter()
        .map(|id| {
            let actor = model.actors.get(id).ok_or_else(alignment_error)?;
            let kind = match actor.actor_type.as_str() {
                "actor" => ParticipantKind::Actor,
                "boundary" => ParticipantKind::Boundary,
                "control" => ParticipantKind::Control,
                "entity" => ParticipantKind::Entity,
                "database" => ParticipantKind::Database,
                "collections" => ParticipantKind::Collections,
                "queue" => ParticipantKind::Queue,
                _ => ParticipantKind::Participant,
            };
            Ok((restore_name(id), prep.restore(&actor.description), kind))
        })
        .collect::<Result<_>>()?;
    let mut records = Vec::new();
    for record in &model.messages {
        let kind = match record.semantic_kind() {
            Kind::Autonumber => continue,
            Kind::Signal => RecordKind::Signal(line_type(record.message_type)),
            Kind::CentralDecorationRecord => RecordKind::Central(line_type(record.message_type)),
            Kind::ActivationStart => RecordKind::Activate,
            Kind::ActivationEnd => RecordKind::Deactivate,
            Kind::Note => RecordKind::Note(match record.note_placement() {
                Some(Note::LeftOf) => Placement::LeftOf,
                Some(Note::RightOf) => Placement::RightOf,
                Some(Note::Over) => Placement::Over,
                None => return Err(alignment_error()),
            }),
            Kind::Control => {
                let control = record.control_semantics().ok_or_else(alignment_error)?;
                let block = match control.kind {
                    Control::Loop => Block::Loop,
                    Control::Opt => Block::Opt,
                    Control::Break => Block::Break,
                    Control::Alt => Block::Alt,
                    Control::Par => Block::Par,
                    Control::ParOver => Block::ParOver,
                    Control::Critical => Block::Critical,
                    Control::Rect => Block::Rect,
                };
                match control.role {
                    Role::Start => RecordKind::Start(block),
                    Role::Separator => RecordKind::Divider(block),
                    Role::End => RecordKind::End(if block == Block::ParOver {
                        Block::Par
                    } else {
                        block
                    }),
                }
            }
            Kind::Unknown => return Err(alignment_error()),
        };
        records.push(SequenceRecord {
            kind,
            from: record.from.as_deref().map(restore_name),
            to: record.to.as_deref().map(restore_name),
            text: prep.restore(record.message_text()),
        });
    }
    Ok(SequenceFacts { actors, records })
}

fn line_type(code: i32) -> LineType {
    match code {
        0 => LineType::Solid,
        1 => LineType::Dotted,
        3 => LineType::SolidCross,
        4 => LineType::DottedCross,
        5 => LineType::SolidOpen,
        6 => LineType::DottedOpen,
        24 => LineType::SolidPoint,
        25 => LineType::DottedPoint,
        33 => LineType::BidirectionalSolid,
        34 => LineType::BidirectionalDotted,
        _ => LineType::Other(code),
    }
}

fn diagnostic(source: &SourceText, prep: Restore<'_>, error: &Error) -> Diagnostic {
    let Error::DiagramParse {
        diagnostic: info, ..
    } = error
    else {
        return DiagnosticKind::Backend.diagnostic();
    };
    let bytes = info
        .span()
        .and_then(|s| Some(prep.original_byte(s.start)?..prep.original_byte(s.end)?));
    let message = info.message();
    let (found, expected) = message.split_once("; expected ").unwrap_or((message, ""));
    let expected =
        expected
            .split(", ")
            .filter_map(token_class)
            .fold(Vec::new(), |mut all, token| {
                if !all.contains(&token) {
                    all.push(token);
                }
                all
            });
    let located = info.span_kind() != ParseDiagnosticSpanKind::Fallback;
    let mut found = match found
        .strip_prefix("unexpected ")
        .or_else(|| found.strip_prefix("Unexpected "))
    {
        Some(found) => token_class(found.trim_start_matches("extra ")).unwrap_or(TokenClass::Other),
        None if located => TokenClass::Other, // For example, an unterminated quoted token.
        None => return DiagnosticKind::Semantic.diagnostic(),
    };
    let mut span = None;
    if let Some(bytes) = bytes.filter(|_| located) {
        // Jison's bare-minus diagnostic points at the preceding relation endpoint.
        let raw = source.as_str();
        if expected == [TokenClass::Line, TokenClass::DottedLine]
            && raw.get(bytes.clone()).is_some_and(|s| s.starts_with('-'))
            && let Some(before) = raw.get(..bytes.start).map(str::trim_end)
            && let Some(end) = ["<|", "|>", "()", "<", ">", "*", "o"]
                .into_iter()
                .find(|end| before.ends_with(end))
        {
            found = TokenClass::Minus;
            span = source.span(before.len() - end.len()..before.len());
        } else {
            span = source.span(bytes);
        }
    }
    Diagnostic {
        span,
        kind: DiagnosticKind::Syntax,
        expected,
        found: Some(found),
    }
}

fn token_class(token: &str) -> Option<TokenClass> {
    use TokenClass as T;
    Some(match token.trim_matches('"') {
        "ALPHA" | "NUM" | "STR" | "BQUOTE_STR" | "ACTOR" | "identifier" | "actor" | "name"
        | "quoted name" | "number" | "num" | "str" | "string literal" | "string lit" => T::Name,
        "NEWLINE" | "newline" | "new line" | "statement separator" | "sep" => T::Newline,
        "EOF" | "eof" | "end of input" => T::Eof,
        "LINE" | "line" => T::Line,
        "DOTTED_LINE" | "dotted line" => T::DottedLine,
        "AGGREGATION" | "EXTENSION" | "COMPOSITION" | "DEPENDENCY" | "LOLLIPOP" | "aggregation"
        | "extension" | "composition" | "dependency" | "lollipop" | "ext" | "comp" | "dep"
        | "agg" => T::RelationEnd,
        "STRUCT_START" | "struct start" | "l brace" | "{" => T::StructStart,
        "STRUCT_STOP" | "struct stop" | "r brace" | "}" => T::StructStop,
        "SOLID_ARROW" | "DOTTED_ARROW" | "SOLID_OPEN_ARROW" | "DOTTED_OPEN_ARROW"
        | "SOLID_CROSS" | "DOTTED_CROSS" | "SOLID_POINT" | "DOTTED_POINT" | "message operator"
        | "signal type" | "arrow" => T::Arrow,
        "TXT" | "text" | "label" => T::Text,
        "end" => T::End,
        "MEMBER" | "member" => T::Member,
        "MINUS" | "minus" | "`-`" => T::Minus,
        "class diagram" | "classDiagram" => T::ClassDiagram,
        "sequence diagram" | "sequenceDiagram" => T::SequenceDiagram,
        _ => return None,
    })
}
