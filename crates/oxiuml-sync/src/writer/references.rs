use oxiuml_syntax::{Diagram, NodeName, Statement};

use crate::{
    TextEdit,
    reader::declarations,
    text::{args_offset, bytes, declaration_name, named_prefix},
};

use super::Document;

// When the exact name token is replaced, keep references connected. General
// editor replacements can contain their own changes to references; do not touch them.
pub(super) fn rename_token(document: &Document<'_>, edit: &TextEdit) -> Option<NodeName> {
    for (span, name) in declarations(document.parsed) {
        let range = bytes(document.source, span)?;
        if edit.range.start >= range.start && edit.range.end <= range.end {
            let local = declaration_name(&document.source.as_str()[range.clone()], name)?;
            if edit.range.start >= range.start + local.start
                && edit.range.end <= range.start + local.end
            {
                return Some(name.clone());
            }
        }
    }
    None
}

pub(super) fn edits(document: &Document<'_>, from: &NodeName, to: &NodeName) -> Vec<TextEdit> {
    let mut output = Vec::new();
    let mut append = |span, local: fn(&str, &NodeName) -> Vec<std::ops::Range<usize>>| {
        let Some(range) = bytes(document.source, span) else {
            return;
        };
        output.extend(
            local(&document.source.as_str()[range.clone()], from)
                .into_iter()
                .map(|r| {
                    super::replacement(range.start + r.start..range.start + r.end, to.to_string())
                }),
        );
    };
    match document.diagram() {
        Some(Diagram::Class(model)) => {
            for relation in &model.relations {
                if &relation.from == from {
                    append(relation.range, first);
                }
                if &relation.to == from {
                    append(relation.range, last);
                }
            }
            for member in model
                .classes
                .iter()
                .filter(|c| &c.name == from)
                .flat_map(|c| &c.members)
            {
                append(member.range, external_member);
            }
        }
        Some(Diagram::Sequence(model)) => {
            for statement in &model.statements {
                match statement {
                    Statement::Message {
                        from: sender,
                        to: Some(receiver),
                        range,
                        ..
                    } => {
                        if sender == from {
                            append(*range, first);
                        }
                        if receiver == from {
                            append(*range, last);
                        }
                    }
                    Statement::Note {
                        participants,
                        range,
                        ..
                    } if participants.contains(from) => append(*range, note),
                    Statement::Activate { participant, range }
                    | Statement::Deactivate { participant, range }
                        if participant == from =>
                    {
                        append(*range, activation);
                    }
                    _ => {}
                }
            }
        }
        None => {}
    }
    output
}

fn first(text: &str, name: &NodeName) -> Vec<std::ops::Range<usize>> {
    named_prefix(text, name)
        .or_else(|| {
            // The class relation span begins inside an opening backtick.
            let name = name.as_str();
            text.strip_prefix(name)?
                .starts_with('`')
                .then_some(0..name.len())
        })
        .into_iter()
        .collect()
}

fn last(text: &str, name: &NodeName) -> Vec<std::ops::Range<usize>> {
    let head = statement_head(text).trim_end_matches([' ', '\t', '`']);
    let head = if let Some(head) = head.strip_suffix('~') {
        head.rsplit_once('~').map_or(head, |(head, _)| head)
    } else {
        head
    };
    let name = name.as_str();
    head.strip_suffix(name)
        .filter(|before| {
            !before.ends_with(|ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.'))
        })
        .map(|before| before.len()..head.len())
        .into_iter()
        .collect()
}

fn statement_head(text: &str) -> &str {
    let mut quote = None;
    for (i, ch) in text.char_indices() {
        if quote == Some(ch) {
            quote = None;
        } else if quote.is_none() {
            match ch {
                '`' | '"' => quote = Some(ch),
                ':' => return &text[..i],
                _ => {}
            }
        }
    }
    text
}

fn external_member(text: &str, name: &NodeName) -> Vec<std::ops::Range<usize>> {
    named_prefix(text, name)
        .filter(|range| {
            text[range.end..]
                .trim_start_matches('`')
                .trim_start()
                .starts_with(':')
        })
        .into_iter()
        .collect()
}

fn note(text: &str, name: &NodeName) -> Vec<std::ops::Range<usize>> {
    let head = statement_head(text);
    let name = name.as_str();
    let separator = |c: char| c.is_whitespace() || c == ',';
    let mut offset = 0;
    head.split_inclusive(separator)
        .filter_map(|field| {
            // A separator such as U+3000 is longer than one byte.
            let start = offset;
            offset += field.len();
            let part = field.trim_end_matches(separator);
            // Note keywords are not operands; the last one or two tokens are.
            let after = head[start..].trim_start_matches([',', ' ']);
            (start >= 9 && part == name && !after.starts_with("of "))
                .then_some(start..start + name.len())
        })
        .collect()
}

fn activation(text: &str, name: &NodeName) -> Vec<std::ops::Range<usize>> {
    let Some(offset) = args_offset(text) else {
        return Vec::new();
    };
    if !matches!(
        text[..offset].trim().to_ascii_lowercase().as_str(),
        "activate" | "deactivate"
    ) {
        return Vec::new();
    }
    named_prefix(&text[offset..], name)
        .map(|r| offset + r.start..offset + r.end)
        .into_iter()
        .collect()
}
