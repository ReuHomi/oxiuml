use oxiuml_sync::{Change, TextEdit};
use oxiuml_syntax::SourceText;

use super::{Document, MAX_BYTES};

impl Document {
    // Only edits to declarations or class routes can trigger the migration.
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

#[cfg(test)]
mod tests {
    use super::*;
    use oxiuml_diagram::history::Direction;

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
