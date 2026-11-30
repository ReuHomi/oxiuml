//! Inline canvas text is resolved against source-backed model spans.

use std::ops::Range;

use oxiuml_syntax::{Diagram, NodeName, Parsed, SourceText, Span};

use crate::{Change, SyncError, TextEdit};

/// A single editable string on the canvas.
#[derive(Clone, Copy, Debug)]
pub enum TextSlot {
    /// The declared class's visible name or its alias.
    ClassName,
    /// A member by its index in the class model (not display order).
    Member(usize),
    /// The participant declaration's visible name or alias.
    Participant,
}

/// A source slice selected for inline editing.
#[derive(Clone, Debug)]
pub struct EditableText {
    range: Range<usize>,
    original: String,
    declaration: Option<(String, &'static str)>,
}

impl EditableText {
    /// Editable text, without its surrounding syntax or indentation.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.original
    }

    /// Replace the selected value without rewriting its surrounding source.
    ///
    /// # Errors
    /// Rejects a stale span, a blank value or a value containing a line break.
    pub fn change(&self, source: &str, value: &str) -> Result<Change, SyncError> {
        let expected = if self.declaration.is_some() {
            ""
        } else {
            &self.original
        };
        if source.get(self.range.clone()) != Some(expected) {
            return Err(SyncError::StaleParse);
        }
        let value = value.trim();
        if value.is_empty() || value.contains(['\n', '\r']) {
            return Err(SyncError::InvalidValue);
        }
        let text = if let Some((prefix, suffix)) = &self.declaration {
            if value.contains(['"', ';']) {
                return Err(SyncError::InvalidValue);
            }
            format!("{prefix}{value}{suffix}")
        } else {
            value.into()
        };
        Ok(Change::TextEdited(TextEdit {
            range: self.range.clone(),
            text,
        }))
    }
}

pub(crate) fn bytes(source: &SourceText, span: Span) -> Option<Range<usize>> {
    let range = source.byte_offset(span.start.offset)?..source.byte_offset(span.end.offset)?;
    source.as_str().get(range.clone())?;
    Some(range)
}

pub(crate) fn named_prefix(text: &str, name: &NodeName) -> Option<Range<usize>> {
    let name = name.as_str();
    let start = usize::from(text.starts_with('`'));
    let rest = text.get(start..)?.strip_prefix(name)?;
    let boundary = if start == 1 {
        rest.starts_with('`')
    } else {
        !rest.starts_with(|ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.'))
    };
    boundary.then_some(start..start + name.len())
}

pub(crate) fn args_offset(statement: &str) -> Option<usize> {
    let word_end = statement.find(char::is_whitespace)?;
    let args = statement[word_end..].trim_start();
    Some(statement.len() - args.len())
}

pub(crate) fn declaration_name(text: &str, name: &NodeName) -> Option<Range<usize>> {
    let mut start = args_offset(text)?;
    if text[..start].trim_end().eq_ignore_ascii_case("create") {
        start += args_offset(&text[start..])?;
    }
    let range = named_prefix(&text[start..], name)?;
    Some(start + range.start..start + range.end)
}

fn alias(text: &str, name_end: usize, sequence: bool) -> Option<Range<usize>> {
    let rest = text.get(name_end..)?.trim_start_matches('`').trim_start();
    let value = if sequence {
        let (_, suffix) = rest.split_at_checked(2)?;
        (rest[..2].eq_ignore_ascii_case("as") && suffix.starts_with(char::is_whitespace))
            .then_some(suffix.trim())?
    } else {
        let rest = rest
            .strip_prefix('[')
            .or_else(|| rest.split_once('[').map(|(_, rest)| rest))?;
        rest.strip_suffix(']')?.trim()
    };
    let start = text.len().checked_sub(rest.len())? + rest.find(value)?;
    if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
        Some(start + 1..start + value.len() - 1)
    } else {
        Some(start..start + value.len())
    }
}

fn declare_alias(
    source: &SourceText,
    span: Span,
    name: &NodeName,
    is_class: bool,
) -> Option<EditableText> {
    let text = source.as_str();
    let range = bytes(source, span)?;
    let before = &text[..range.start];
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let end = range.end
        + text[range.end..]
            .find('\n')
            .unwrap_or(text.len() - range.end);
    let line = &text[start..end];
    let indent = &line[..line.len() - line.trim_start().len()];
    if is_class && name.as_str().contains('`')
        || !is_class && name.as_str().contains(char::is_whitespace)
    {
        return None;
    }
    let (prefix, suffix) = if is_class {
        (format!("\n{indent}class `{name}`[\""), "\"]")
    } else {
        (format!("\n{indent}participant {name} as "), "")
    };
    Some(EditableText {
        range: end..end,
        original: name.to_string(),
        declaration: Some((prefix, suffix)),
    })
}

/// Resolve text to its source range. A label for an implicit name can be
/// recorded by adding a declaration beside its first source use.
#[must_use]
pub fn editable_text(
    source: &SourceText,
    parsed: &Parsed,
    name: &NodeName,
    slot: TextSlot,
) -> Option<EditableText> {
    let (range, local) = match (&parsed.diagram, slot) {
        (Ok(Diagram::Class(model)), TextSlot::ClassName | TextSlot::Member(_)) => {
            let class = model.classes.iter().find(|c| &c.name == name)?;
            if let TextSlot::Member(index) = slot {
                let member = class.members.get(index)?;
                let range = bytes(source, member.range)?;
                let line = source.as_str()[range.clone()].trim_end();
                let start = line.strip_suffix(&member.text)?.len();
                (range, start..line.len())
            } else {
                let Some(head) = class.range.head else {
                    let span = model
                        .relations
                        .iter()
                        .find(|r| &r.from == name || &r.to == name)
                        .map(|r| r.range)
                        .or_else(|| class.members.first().map(|m| m.range))?;
                    return declare_alias(source, span, name, true);
                };
                let range = bytes(source, head)?;
                let text = &source.as_str()[range.clone()];
                let local = declaration_name(text, name)?;
                let local = alias(text, local.end, false).unwrap_or(local);
                (range, local)
            }
        }
        (Ok(Diagram::Sequence(model)), TextSlot::Participant) => {
            let p = model.participants.iter().find(|p| &p.name == name)?;
            if !p.declared {
                return declare_alias(source, p.range, name, false);
            }
            let range = bytes(source, p.range)?;
            let text = &source.as_str()[range.clone()];
            let local = declaration_name(text, name)?;
            let local = alias(text, local.end, true).unwrap_or(local);
            (range, local)
        }
        _ => return None,
    };
    let range = range.start + local.start..range.start + local.end;
    let original = source.as_str().get(range.clone())?.to_owned();
    Some(EditableText {
        range,
        original,
        declaration: None,
    })
}
