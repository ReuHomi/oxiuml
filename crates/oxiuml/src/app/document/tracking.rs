use oxiuml_sync::{Change, TextEdit};
use oxiuml_syntax::{SourceText, directive_line_indices};

use super::{Document, MAX_BYTES};

impl Document {
    // Ordinary source typing retains the debounced parser path.
    pub(super) fn track_source_edit(
        &mut self,
        before: &str,
        raw: &TextEdit,
    ) -> Option<Vec<TextEdit>> {
        let start = before[..raw.range.start].rfind('\n').map_or(0, |at| at + 1);
        let end = before[raw.range.end..]
            .find('\n')
            .map_or(before.len(), |at| raw.range.end + at);
        if let Some(edit) = move_style_insertion(before, start, end, raw) {
            let mut text = before.to_owned();
            edit.apply(&mut text).ok()?;
            if let Some(cursor) = &mut self.cursor {
                let at = before[..edit.range.start].chars().count() + edit.text.chars().count() - 1;
                *cursor = [at; 2];
            }
            self.code = text;
            return Some(vec![edit]);
        }
        let affected = &before[start..end];
        let declaration = affected.lines().any(|line| {
            line.split_whitespace().next().is_some_and(|keyword| {
                ["class", "participant", "actor"]
                    .iter()
                    .any(|candidate| keyword.eq_ignore_ascii_case(candidate))
            })
        });
        let route =
            (affected.contains("--") || affected.contains("..")) && before.contains("@route");
        if !declaration && !route {
            return None;
        }
        let parsed = oxiuml_syntax::parse(before);
        if parsed.diagram.is_err() {
            return None;
        }
        let edits = oxiuml_sync::write(
            &SourceText::new(before),
            &parsed,
            &[Change::TextEdited(raw.clone())],
        )
        .ok()?;
        if edits.len() <= 1 {
            return None;
        }
        let mut text = self.code.clone();
        let mut cursor = self.cursor;
        let mut passed_raw = false;
        for edit in &edits {
            if !passed_raw && edit == raw {
                passed_raw = true;
                continue;
            }
            let mut edit = edit.clone();
            if !passed_raw {
                // Reference edits in the same descending batch precede the raw
                // edit in the plan, but the widget has already applied it.
                let end = raw.range.start + raw.text.len();
                edit.range = end + edit.range.start.checked_sub(raw.range.end)?
                    ..end + edit.range.end.checked_sub(raw.range.end)?;
            }
            text.get(edit.range.clone())?;
            super::map_cursor(&mut cursor, &text, &edit);
            edit.apply(&mut text).ok()?;
        }
        if !passed_raw || text.len() > MAX_BYTES || oxiuml_syntax::parse(&text).diagram.is_err() {
            return None;
        }
        self.code = text;
        self.cursor = cursor;
        Some(edits)
    }
}

fn move_style_insertion(
    before: &str,
    start: usize,
    end: usize,
    raw: &TextEdit,
) -> Option<TextEdit> {
    if !raw.range.is_empty() {
        return None;
    }
    if raw.range.start == end
        && let Some(text) = raw.text.strip_prefix('\n')
        && is_attached_style(&before[start..end])
        && directive_allowed_at(before, start)
    {
        return Some(TextEdit {
            range: start..start,
            text: format!("{text}\n"),
        });
    }
    if raw.range.start == start && raw.text.ends_with('\n') {
        let previous = before[..start].strip_suffix('\n')?;
        let at = previous.rfind('\n').map_or(0, |i| i + 1);
        if is_attached_style(&previous[at..]) && directive_allowed_at(before, at) {
            return Some(TextEdit {
                range: at..at,
                text: raw.text.clone(),
            });
        }
    }
    None
}

fn directive_allowed_at(input: &str, line_start: usize) -> bool {
    let line = input[..line_start].split('\n').count() - 1;
    directive_line_indices(input).any(|i| i == line)
}

fn is_attached_style(line: &str) -> bool {
    let Some(comment) = line.trim_start().strip_prefix("%%") else {
        return false;
    };
    let mut fields = comment.split_whitespace();
    if fields.next() != Some("@style") {
        return false;
    }
    fields.next().is_some_and(|field| {
        let (key, _) = field.split_once(':').unwrap_or((field, ""));
        matches!(key, "fill" | "stroke")
            || (field.contains(':')
                && !matches!(
                    key,
                    "lifeline" | "message" | "activation" | "frame" | "divider" | "note"
                ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiuml_diagram::history::Direction;

    const NOTE: &str =
        "sequenceDiagram\nparticipant A\n%% @style fill:yellow\nNote right of A: Target\n";

    fn type_char(doc: &mut Document, at: usize, ch: char) {
        let before = doc.code.clone();
        doc.code.insert(at, ch);
        doc.cursor = Some([before[..at].chars().count() + 1; 2]);
        doc.record_code(&before);
    }

    #[test]
    fn enter_at_style_end_then_typing_keeps_style_on_original_note() {
        let mut doc = Document::new(0, NOTE.into(), None);
        type_char(&mut doc, NOTE.find("\nNote").unwrap(), '\n');
        assert_eq!(doc.cursor, Some([NOTE.find("%%").unwrap(); 2]));
        let blank_line = doc.code.clone();
        let message = "A->>A: New";
        for ch in message.chars() {
            let [at, _] = doc.cursor.unwrap();
            type_char(&mut doc, at, ch);
        }
        assert_eq!(
            doc.code,
            "sequenceDiagram\nparticipant A\nA->>A: New\n%% @style fill:yellow\nNote right of A: Target\n"
        );
        for _ in message.chars() {
            doc.replay(Direction::Undo);
        }
        assert_eq!(doc.code, blank_line);
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, NOTE);
        assert!(!doc.history.can_undo());
    }

    #[test]
    fn enter_at_note_start_inserts_blank_line_above_style_in_one_undo() {
        let mut doc = Document::new(0, NOTE.into(), None);
        type_char(&mut doc, NOTE.find("Note").unwrap(), '\n');
        assert_eq!(
            doc.code,
            "sequenceDiagram\nparticipant A\n\n%% @style fill:yellow\nNote right of A: Target\n"
        );
        assert_eq!(doc.cursor, Some([NOTE.find("%%").unwrap(); 2]));
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, NOTE);
        assert!(!doc.history.can_undo());
    }

    #[test]
    fn ox03_enter_at_yaml_style_text_inserts_at_the_cursor() {
        let code = "---\ntitle: |\n  %% @style fill:yellow\n---\nsequenceDiagram\nparticipant A\n";
        let mut doc = Document::new(0, code.into(), None);
        let at = code.find("\n---\n").unwrap();
        type_char(&mut doc, at, '\n');
        let mut expected = code.to_owned();
        expected.insert(at, '\n');
        assert_eq!(doc.code, expected);
    }

    #[test]
    fn typing_in_styled_message_text_only_records_the_typed_character() {
        let code = "sequenceDiagram\n%% @style stroke:red\nA->>B: hell\n";
        let mut doc = Document::new(0, code.into(), None);
        type_char(&mut doc, code.find("hell").unwrap() + 3, 'o');
        assert_eq!(
            doc.code,
            "sequenceDiagram\n%% @style stroke:red\nA->>B: helol\n"
        );
    }

    #[test]
    fn source_edit_remaps_cursor_and_tracks_rename_in_a_single_undo() {
        let code = "classDiagram\nA --> B: A requests\nclass A\nclass B\n%% @layout A 20 40\nstyle A fill:red\n";
        let mut doc = Document::new(0, code.into(), None);
        let after_old_token = code.find("class A").unwrap() + "class A".len();
        doc.code.insert_str(after_old_token, "lias");
        doc.cursor = Some([after_old_token + 4; 2]);
        doc.record_code(code);
        assert!(doc.code.contains("Alias --> B: A requests"));
        assert!(doc.code.contains("%% @layout Alias 20 40"));
        assert!(doc.code.contains("style Alias fill:red"));
        let after_new_token = doc.code.find("class Alias").unwrap() + "class Alias".len();
        assert_eq!(doc.cursor, Some([after_new_token; 2]));
        let changed = doc.code.clone();
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, code);
        assert!(!doc.history.can_undo());
        doc.replay(Direction::Redo);
        assert_eq!(doc.code, changed);
    }
}
