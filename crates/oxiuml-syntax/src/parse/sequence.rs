use super::adapter::{RecordKind, SequenceFacts, SequenceRecord};
use super::source::{Lexeme, unquoted};
use super::{
    NodeName, Participant, Result, SequenceDiagram, Source, Span, Statement, Unsupported,
    UnsupportedFeature, alignment_error,
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Message,
    Activate,
    Deactivate,
    Note,
    Control,
}

pub(super) fn project<'a>(
    source: &Source<'a>,
    model: SequenceFacts,
    lines: impl Iterator<Item = Lexeme<'a>>,
) -> Result<SequenceDiagram> {
    let SourceRanges {
        slots,
        declared,
        mut first_use,
        unsupported,
    } = scan(source, lines);
    let mut out = SequenceDiagram {
        unsupported,
        ..SequenceDiagram::default()
    };
    let mut slots = slots.into_iter();
    let mut signal_range = None;
    for record in model.records {
        let slot = match record.kind {
            RecordKind::Signal(_) => Some(Slot::Message),
            RecordKind::Activate => Some(Slot::Activate),
            RecordKind::Deactivate => Some(Slot::Deactivate),
            RecordKind::Note(_) => Some(Slot::Note),
            RecordKind::Start(_) | RecordKind::Divider(_) | RecordKind::End(_) => {
                Some(Slot::Control)
            }
            RecordKind::Central(_) => None,
        };
        let range = if let Some(slot) = slot {
            slots
                .next()
                .filter(|&(kind, _)| kind == slot)
                .map(|(_, range)| range)
        } else {
            // Each central marker produces a record at the enclosing message span.
            signal_range
        }
        .ok_or_else(alignment_error)?;
        if slot == Some(Slot::Message) {
            signal_range = Some(range);
        }
        if matches!(slot, Some(Slot::Message | Slot::Note)) {
            for actor in record.from.iter().chain(record.to.iter()) {
                remember(&mut first_use, actor, range);
            }
        }
        out.statements.push(statement(record, range)?);
    }
    if slots.next().is_some() {
        return Err(alignment_error());
    }
    for (name, label, kind) in model.actors {
        let declaration = declared.get(name.as_str()).copied();
        let first = first_use.get(&name).copied();
        let range = declaration
            .into_iter()
            .chain(first)
            .min_by_key(|span| span.start.offset)
            .ok_or_else(alignment_error)?;
        let declared = declaration == Some(range);
        out.participants.push(Participant {
            name,
            label,
            kind,
            declared,
            range,
        });
    }
    Ok(out)
}

struct SourceRanges<'a> {
    slots: Vec<(Slot, Span)>,
    declared: HashMap<&'a str, Span>,
    first_use: HashMap<NodeName, Span>,
    unsupported: Vec<Unsupported>,
}

fn scan<'a>(source: &Source<'a>, lines: impl Iterator<Item = Lexeme<'a>>) -> SourceRanges<'a> {
    let mut slots = Vec::new();
    let mut scopes = Vec::new();
    let mut declared = HashMap::new();
    let mut first_use = HashMap::new();
    let mut unsupported = Vec::new();

    for item in chunks(source, lines) {
        let (keyword, args) = item.word();
        let keyword = keyword.text.to_ascii_lowercase();
        let range = source.range(item);
        match keyword.as_str() {
            "participant" | "actor" | "create" => {
                let args = if keyword == "create" {
                    args.word().1
                } else {
                    args
                };
                declared.entry(participant_id(args.text)).or_insert(range);
                if keyword == "create" {
                    unsupported.push(source.unsupported(UnsupportedFeature::Create, item));
                }
            }
            "loop" | "opt" | "alt" | "break" | "critical" | "par" | "par_over" | "rect" | "box" => {
                let feature = if keyword == "box" {
                    let index = unsupported.len();
                    unsupported.push(source.unsupported(UnsupportedFeature::Box, item));
                    Some(index)
                } else {
                    slots.push((Slot::Control, source.line_range(item)));
                    None
                };
                scopes.push(feature);
            }
            "end" => match scopes.pop() {
                Some(Some(index)) => unsupported[index].range.end = range.end,
                Some(None) => slots.push((Slot::Control, source.line_range(item))),
                None => {}
            },
            "else" | "and" | "option" => slots.push((Slot::Control, source.line_range(item))),
            "activate" => slots.push((Slot::Activate, range)),
            "deactivate" => slots.push((Slot::Deactivate, range)),
            "note" => slots.push((Slot::Note, range)),
            "autonumber" => {
                unsupported.push(source.unsupported(UnsupportedFeature::Autonumber, item));
            }
            "destroy" => unsupported.push(source.unsupported(UnsupportedFeature::Destroy, item)),
            "links" | "link" | "properties" | "details" => {
                let feature = match keyword.as_str() {
                    "links" => UnsupportedFeature::Links,
                    "link" => UnsupportedFeature::Link,
                    "properties" => UnsupportedFeature::Properties,
                    _ => UnsupportedFeature::Details,
                };
                if let Some((id, _)) = args.text.split_once(':') {
                    remember(&mut first_use, &id.trim().into(), range);
                }
                unsupported.push(source.unsupported(feature, item));
            }
            _ => {
                let head = item.text.split_once(':').map_or("", |(head, _)| head);
                if let Some(rest) = arrow_tail(head) {
                    slots.push((Slot::Message, range));
                    match rest.trim_start().chars().next() {
                        Some('+') => slots.push((Slot::Activate, range)),
                        Some('-') => slots.push((Slot::Deactivate, range)),
                        _ => {}
                    }
                }
            }
        }
    }

    SourceRanges {
        slots,
        declared,
        first_use,
        unsupported,
    }
}

fn statement(record: SequenceRecord, range: Span) -> Result<Statement> {
    let SequenceRecord {
        kind,
        from,
        to,
        text,
    } = record;
    let from = || from.ok_or_else(alignment_error);
    Ok(match kind {
        RecordKind::Signal(line_type) | RecordKind::Central(line_type) => Statement::Message {
            from: from()?,
            to,
            line_type,
            text,
            range,
        },
        RecordKind::Activate => Statement::Activate {
            participant: from()?,
            range,
        },
        RecordKind::Deactivate => Statement::Deactivate {
            participant: from()?,
            range,
        },
        RecordKind::Note(placement) => {
            let from = from()?;
            let to = to.filter(|to| !to.as_str().is_empty() && to != &from);
            Statement::Note {
                placement,
                participants: std::iter::once(from).chain(to).collect(),
                text,
                range,
            }
        }
        RecordKind::Start(block) => Statement::BlockStart { block, text, range },
        RecordKind::Divider(block) => Statement::BlockDivider { block, text, range },
        RecordKind::End(block) => Statement::BlockEnd { block, range },
    })
}

fn remember(first_use: &mut HashMap<NodeName, Span>, actor: &NodeName, range: Span) {
    if !actor.as_str().is_empty() {
        first_use
            .entry(actor.clone())
            .and_modify(|old| {
                if range.start.offset < old.start.offset {
                    *old = range;
                }
            })
            .or_insert(range);
    }
}

fn participant_id(text: &str) -> &str {
    let text = text.split_once("@{").map_or(text, |(id, _)| id);
    let mut words = text.split_whitespace();
    words.next();
    if let Some(alias) = words.find(|word| word.eq_ignore_ascii_case("as")) {
        let start = alias.as_ptr() as usize - text.as_ptr() as usize;
        return text[..start].trim();
    }
    text.trim()
}

fn chunks<'a>(source: &Source<'a>, lines: impl Iterator<Item = Lexeme<'a>>) -> Vec<Lexeme<'a>> {
    let mut chunks = Vec::new();
    let mut continued = None;
    let mut depth: usize = 0;
    for line in lines {
        let mut start = 0;
        let braces = continued.is_some()
            || line.text.contains("@{")
            || matches!(
                line.word().0.text,
                "accDescr" | "links" | "properties" | "details"
            );
        for (i, ch) in unquoted(line.text) {
            if ch == ';' && depth == 0 {
                chunks.push(
                    source
                        .span(
                            continued.take().unwrap_or(line.start + start),
                            line.start + i,
                        )
                        .trim(),
                );
                start = i + 1;
            } else if braces {
                match ch {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        let start = continued.take().unwrap_or(line.start + start);
        if depth > 0 {
            continued = Some(start);
        } else {
            chunks.push(source.span(start, line.end()).trim());
        }
    }
    chunks.retain(|item| !item.text.is_empty());
    chunks
}

fn arrow_tail(head: &str) -> Option<&str> {
    const ARROWS: &[&str] = &[
        "<<-->>", "<<->>", "-->>", "-->", "--x", "--)", "->>", "->", "-x", "-)", r"--|\", "--|/",
        r"--\\", "--//", "/|--", r"\|--", "//--", r"\\--", r"-|\", "-|/", r"-\\", "-//", "/|-",
        r"\|-", "//-", r"\\-",
    ];
    unquoted(head).find_map(|(i, _)| {
        ARROWS
            .iter()
            .find_map(|arrow| head[i..].strip_prefix(arrow))
    })
}
