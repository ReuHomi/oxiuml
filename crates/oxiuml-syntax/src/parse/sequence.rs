use super::source::{Span, unquoted};
use super::*;
use merman_model::families::sequence::{
    SequenceControlKind as Control, SequenceControlRole as Role, SequenceDiagramModel,
    SequenceMessageKind as Kind, SequenceNotePlacement as Note,
};
use std::collections::HashMap;

pub(super) fn project<'a>(
    source: &Source<'a>,
    model: SequenceDiagramModel,
    lines: impl Iterator<Item = Span<'a>>,
) -> Result<(SequenceDiagram, Vec<Unsupported>)> {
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
                let id = participant_id(args.text);
                declared.entry(id).or_insert(range);
                if keyword == "create" {
                    unsupported.push(source.unsupported("create", item));
                }
            }
            "loop" | "opt" | "alt" | "break" | "critical" | "par" | "par_over" | "rect" | "box" => {
                let is_box = keyword == "box";
                scopes.push(is_box);
                if is_box {
                    unsupported.push(source.unsupported("box", item));
                } else {
                    slots.push((Kind::Control, source.line_range(item)));
                }
            }
            "end" => {
                if scopes.pop() == Some(false) {
                    slots.push((Kind::Control, source.line_range(item)));
                }
            }
            "else" | "and" | "option" => slots.push((Kind::Control, source.line_range(item))),
            "activate" => slots.push((Kind::ActivationStart, range)),
            "deactivate" => slots.push((Kind::ActivationEnd, range)),
            "note" => slots.push((Kind::Note, range)),
            "autonumber" => unsupported.push(source.unsupported("autonumber", item)),
            "destroy" => unsupported.push(source.unsupported("destroy", item)),
            "links" | "link" | "properties" | "details" => {
                let feature = match keyword.as_str() {
                    "links" => "links",
                    "link" => "link",
                    "properties" => "properties",
                    _ => "details",
                };
                if let Some((id, _)) = args.text.split_once(':') {
                    remember(&mut first_use, id.trim(), range);
                }
                unsupported.push(source.unsupported(feature, item));
            }
            _ => {
                let head = item.text.split_once(':').map_or("", |(head, _)| head);
                if let Some(rest) = arrow_tail(head) {
                    slots.push((Kind::Signal, range));
                    match rest.trim_start().chars().next() {
                        Some('+') => slots.push((Kind::ActivationStart, range)),
                        Some('-') => slots.push((Kind::ActivationEnd, range)),
                        _ => {}
                    }
                }
            }
        }
    }

    let mut slots = slots.into_iter();
    let mut out = SequenceDiagram::default();
    let mut signal_range = None;
    for record in &model.messages {
        let kind = record.semantic_kind();
        if kind == Kind::Autonumber {
            continue;
        }
        let range = if kind == Kind::CentralDecorationRecord {
            // Each central marker produces an extra DB record at the enclosing message span.
            signal_range
        } else {
            slots
                .next()
                .filter(|&(source_kind, _)| source_kind == kind)
                .map(|(_, range)| range)
        }
        .ok_or_else(|| diagnostic("Could not recover source ranges for all sequence statements"))?;
        if kind == Kind::Signal {
            signal_range = Some(range);
        }
        let from = record
            .from
            .as_deref()
            .map(restore_entities)
            .unwrap_or_default();
        let to = record.to.as_deref().map(restore_entities);
        let text = restore_entities(record.message_text());
        if matches!(kind, Kind::Signal | Kind::Note) {
            remember(&mut first_use, &from, range);
            if let Some(to) = &to {
                remember(&mut first_use, to, range);
            }
        }
        let statement = match kind {
            Kind::Signal | Kind::CentralDecorationRecord => Statement::Message {
                from,
                to,
                line_type: line_type(record.message_type),
                text,
                range,
            },
            Kind::ActivationStart => Statement::Activate {
                participant: from,
                range,
            },
            Kind::ActivationEnd => Statement::Deactivate {
                participant: from,
                range,
            },
            Kind::Note => {
                let placement = match record.note_placement() {
                    Some(Note::LeftOf) => Placement::LeftOf,
                    Some(Note::RightOf) => Placement::RightOf,
                    _ => Placement::Over,
                };
                let mut participants = vec![from];
                if let Some(to) = to.filter(|to| !to.is_empty() && participants[0] != *to) {
                    participants.push(to);
                }
                Statement::Note {
                    placement,
                    participants,
                    text,
                    range,
                }
            }
            Kind::Control => {
                let control = record.control_semantics().expect("typed control record");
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
                    Role::Start => Statement::BlockStart { block, text, range },
                    Role::Separator => Statement::BlockDivider { block, text, range },
                    Role::End => Statement::BlockEnd { block, range },
                }
            }
            _ => return Err(diagnostic("Could not project unknown sequence record")),
        };
        out.statements.push(statement);
    }
    if slots.next().is_some() {
        return Err(diagnostic(
            "Could not align sequence source with semantic records",
        ));
    }
    for id in &model.actor_order {
        let actor = &model.actors[id];
        let name = restore_entities(id);
        let declaration = declared.get(name.as_str()).copied();
        let range = declaration
            .or_else(|| first_use.get(&name).copied())
            .ok_or_else(|| {
                diagnostic(format!(
                    "Could not recover source range for participant {name}"
                ))
            })?;
        out.participants.push(Participant {
            name,
            label: restore_entities(&actor.description),
            range,
            declared: declaration.is_some(),
            kind: if actor.actor_type == "actor" {
                ParticipantKind::Actor
            } else {
                ParticipantKind::Participant
            },
        });
    }
    Ok((out, unsupported))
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

fn remember(first_use: &mut HashMap<String, Range>, actor: &str, range: Range) {
    if !actor.is_empty() {
        first_use
            .entry(actor.into())
            .and_modify(|old| {
                if range.start.offset < old.start.offset {
                    *old = range;
                }
            })
            .or_insert(range);
    }
}

fn chunks<'a>(source: &Source<'a>, lines: impl Iterator<Item = Span<'a>>) -> Vec<Span<'a>> {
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

fn line_type(code: i32) -> String {
    match code {
        0 => "solid",
        1 => "dotted",
        3 => "solid_cross",
        4 => "dotted_cross",
        5 => "solid_open",
        6 => "dotted_open",
        24 => "solid_point",
        25 => "dotted_point",
        33 => "bidirectional_solid",
        34 => "bidirectional_dotted",
        _ => return format!("type_{code}"),
    }
    .into()
}
