mod layout;
mod references;
mod styles;
mod tracking;

use std::ops::Range;

use oxiuml_syntax::{Diagram, Parsed, SourceText, Span, directive_line_indices, parse};

use crate::grammar::{Directive, directive, edge_space};
use crate::{Change, SyncError, TextEdit};

#[derive(Clone, Copy)]
struct Line<'a> {
    text: &'a str,
    start: usize,
}

impl<'a> Line<'a> {
    fn end(self) -> usize {
        self.start + self.text.len()
    }

    fn offset(self, range: Range<usize>) -> Range<usize> {
        (self.start + range.start)..(self.start + range.end)
    }

    fn indent(self) -> &'a str {
        &self.text[..self.text.len() - self.text.trim_start_matches(edge_space).len()]
    }

    fn after(self, text: &str) -> TextEdit {
        TextEdit {
            range: self.end()..self.end(),
            text: format!("\n{text}"),
        }
    }
}

struct Document<'a> {
    source: &'a SourceText,
    parsed: &'a Parsed,
    lines: Vec<Line<'a>>,
    body_indices: Vec<usize>,
}

impl<'a> Document<'a> {
    fn new(source: &'a SourceText, parsed: &'a Parsed) -> Self {
        let mut start = 0;
        let lines = source
            .as_str()
            .split('\n')
            .map(|text| {
                let line = Line { text, start };
                start = line.end().saturating_add(1);
                line
            })
            .collect();
        Self {
            source,
            parsed,
            lines,
            body_indices: directive_line_indices(source.as_str()).collect(),
        }
    }

    fn body_lines(&self) -> impl DoubleEndedIterator<Item = (usize, Line<'a>)> + '_ {
        self.body_indices.iter().map(|&i| (i, self.lines[i]))
    }

    fn diagram(&self) -> Option<&Diagram> {
        self.parsed.diagram.as_ref().ok()
    }

    fn sequence(&self) -> bool {
        matches!(self.diagram(), Some(Diagram::Sequence(_)))
    }

    fn directives(&self) -> impl DoubleEndedIterator<Item = (usize, Line<'a>, Directive<'a>)> + '_ {
        let sequence = self.sequence();
        self.body_lines()
            .filter_map(move |(i, l)| Some((i, l, directive(l.text, sequence)?)))
    }

    fn declaration(&self) -> Option<usize> {
        declaration(
            self.body_lines().map(|(i, line)| (i, line.text)),
            self.sequence(),
        )
    }

    fn bytes(&self, span: Span) -> Result<Range<usize>, SyncError> {
        let start = self
            .source
            .byte_offset(span.start.offset)
            .ok_or(SyncError::StaleParse)?;
        let end = self
            .source
            .byte_offset(span.end.offset)
            .ok_or(SyncError::StaleParse)?;
        if self.source.as_str().get(start..end).is_none() {
            return Err(SyncError::StaleParse);
        }
        Ok(start..end)
    }

    fn check(&self, span: Span, expected: &str) -> Result<Range<usize>, SyncError> {
        let range = self.bytes(span)?;
        if self.source.as_str()[range.clone()] != *expected {
            return Err(SyncError::StaleParse);
        }
        Ok(range)
    }

    fn delete_lines(&self, mut indices: Vec<usize>, edits: &mut Vec<TextEdit>) {
        indices.sort_unstable();
        indices.dedup();
        let mut iter = indices.into_iter().peekable();
        while let Some(first) = iter.next() {
            let mut last = first;
            while iter.next_if_eq(&last.saturating_add(1)).is_some() {
                last += 1;
            }
            let start = self.lines[first].start;
            let end = self.lines[last].end();
            // Delete one separator per removed line, including at EOF without a newline.
            let range = if last + 1 < self.lines.len() {
                start..end + 1
            } else {
                start.saturating_sub(1)..end
            };
            edits.push(TextEdit {
                range,
                text: String::new(),
            });
        }
    }
}

fn declaration<'a>(
    lines: impl Iterator<Item = (usize, &'a str)>,
    sequence_only: bool,
) -> Option<usize> {
    let (i, text) = lines
        .map(|(i, s)| (i, s.trim_matches(edge_space)))
        .find(|(_, s)| !s.is_empty() && !s.starts_with("%%"))?;
    let matches = |prefix| {
        text.strip_prefix(prefix).is_some_and(|rest| {
            rest.as_bytes()
                .first()
                .is_none_or(|b| !b.is_ascii_alphanumeric() && !matches!(b, b'_' | b'-'))
        })
    };
    (matches("sequenceDiagram")
        || !sequence_only && (matches("classDiagram-v2") || matches("classDiagram")))
    .then_some(i)
}

fn replacement(range: Range<usize>, text: impl Into<String>) -> TextEdit {
    TextEdit {
        range,
        text: text.into(),
    }
}

fn apply_group(
    current: &mut String,
    mut group: Vec<TextEdit>,
    output: &mut Vec<TextEdit>,
) -> Result<(), SyncError> {
    group.sort_by_key(|edit| std::cmp::Reverse((edit.range.start, edit.range.end)));
    let mut limit = current.len();
    for edit in group {
        if edit.range.end > limit {
            return Err(SyncError::InvalidRange);
        }
        limit = edit.range.start;
        if current.get(edit.range.clone()) != Some(edit.text.as_str()) {
            edit.apply(current)?;
            output.push(edit);
        }
    }
    Ok(())
}

/// Plan source edits for a group of canvas changes or a code edit with tracking.
/// Apply the replacements in returned order to one history group. Each range is
/// relative to the source after all earlier replacements. Existing LF separators,
/// indentation and unrelated text are left in place.
///
/// # Errors
/// Returns an error for non-LF input, stale source ranges, unsupported edit
/// targets or values, invalid raw byte ranges, and missing insertion anchors.
#[must_use = "apply the edits to record the changes in the source"]
pub fn write(
    source: &SourceText,
    parsed: &Parsed,
    changes: &[Change],
) -> Result<Vec<TextEdit>, SyncError> {
    if source.as_str().contains('\r') {
        return Err(SyncError::LineEndings);
    }
    let mut current = source.as_str().to_owned();
    let mut output = Vec::new();
    let mut refreshed_source = None;
    let mut refreshed_parse = None;
    let mut stale_parse = false;
    for change in changes {
        // Layout changes only read the diagram type and the directive lines. Parsing
        // again for each one makes the first save of a large diagram quadratic.
        if stale_parse && !layout::handles(change) {
            refreshed_parse = Some(parse(&current));
            stale_parse = false;
        }
        let indexed = refreshed_source.as_ref().unwrap_or(source);
        let syntax = refreshed_parse.as_ref().unwrap_or(parsed);
        let document = Document::new(indexed, syntax);
        let before = output.len();
        match change {
            Change::TextEdited(edit) => {
                if edit.text.contains('\r') {
                    return Err(SyncError::LineEndings);
                }
                let mut candidate = current.clone();
                edit.apply(&mut candidate)?;
                if candidate != current {
                    let mut new = parse(&candidate);
                    let renamed = crate::renames(syntax, &new);
                    let mut group = vec![edit.clone()];
                    if let Some(from) = references::rename_token(&document, edit)
                        && let Some((_, to)) = renamed.iter().find(|(old, _)| old == &from)
                    {
                        group.extend(references::edits(&document, &from, to));
                    }
                    let extended = group.len() > 1;
                    apply_group(&mut current, group, &mut output)?;
                    if extended {
                        new = parse(&current);
                    }
                    let indexed = SourceText::new(&current);
                    let updated = Document::new(&indexed, &new);
                    let mut group = tracking::migrate(&updated, Some(syntax), &renamed)?;
                    group.extend(tracking::move_attached(&document, &updated));
                    apply_group(&mut current, group, &mut output)?;
                }
            }
            Change::Restyled(target, patch) => {
                let group = styles::restyle(&document, target, patch)?;
                apply_group(&mut current, group, &mut output)?;
            }
            Change::Renamed(from, to) => {
                let group = tracking::migrate(&document, None, &[(from.clone(), to.clone())])?;
                apply_group(&mut current, group, &mut output)?;
            }
            Change::Moved(..)
            | Change::Resized(..)
            | Change::FontChanged(..)
            | Change::Rerouted(..)
            | Change::RouteReset(..) => {
                let group = layout::change(&document, change)?;
                apply_group(&mut current, group, &mut output)?;
            }
        }
        if before != output.len() {
            refreshed_source = Some(SourceText::new(&current));
            stale_parse = true;
        }
    }
    Ok(output)
}
