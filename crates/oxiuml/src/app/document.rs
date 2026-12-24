mod targets;
mod tracking;

use std::{borrow::Cow, path::PathBuf, time::Instant};

use oxiuml_diagram::{
    Layout,
    LayoutWarning::{InsufficientFixedGap, SizeCapped},
    TextMeasure,
    apply::{Canvas, apply},
    commit::commit,
    geom::View,
    history::{Change, Command, Direction, History, TextEditGroup},
    interact::Commit,
};
use oxiuml_sync::{Directives, TextEdit};
use oxiuml_syntax::{Parsed, SourceText};

use super::{
    files::{self, DiskSnapshot, MAX_BYTES, SaveError, SaveMode},
    recovery::Record,
    worker::{self, DEBOUNCE, Generation, Request},
};
use crate::{
    diagnostics,
    i18n::{Label, Lang, Msg, Status, WritebackError},
};

#[derive(Default)]
pub(super) enum Notice {
    #[default]
    Idle,
    Parse(Parsed),
    Worker(String),
    Writeback(WritebackError),
    Layout {
        skipped: usize,
        capped: bool,
        spacing: bool,
        lost: bool,
    },
    File(Msg<'static>),
}

pub(super) struct Document {
    pub id: u64,
    pub code: String,
    pub file: Option<PathBuf>,
    pub saved_code: String,
    disk_snapshot: Option<DiskSnapshot>,
    pub parsed: Option<Parsed>,
    last_style_writeback: Option<Parsed>,
    pub layout: Layout,
    pub canvas: Canvas,
    pub view: View,
    pub history: History,
    pub status: Notice,
    pub gesture: super::canvas::GestureState,
    pub cursor: Option<[usize; 2]>,
    pub inline: Option<super::canvas::InlineEdit>,
    generation: Generation,
    valid_generation: Generation,
    pending: Option<Instant>,
    previous: Option<Layout>,
    replay: Vec<(Command, Direction)>,
}

impl Document {
    pub fn new(id: u64, code: String, file: Option<PathBuf>) -> Self {
        let pending = (!code.trim().is_empty()).then(Instant::now);
        Self {
            id,
            saved_code: code.clone(),
            code,
            file,
            disk_snapshot: None,
            pending,
            parsed: None,
            last_style_writeback: None,
            layout: Layout::default(),
            canvas: Canvas::default(),
            view: View::default(),
            history: History::default(),
            status: Notice::Idle,
            gesture: super::canvas::GestureState::default(),
            cursor: None,
            inline: None,
            generation: Generation(u64::from(pending.is_some())),
            valid_generation: Generation::default(),
            previous: None,
            replay: Vec::new(),
        }
    }

    pub fn open(id: u64, path: PathBuf) -> std::io::Result<Self> {
        let (code, snapshot) = files::read(&path)?;
        let mut doc = Self::new(id, code, Some(path));
        doc.disk_snapshot = Some(snapshot);
        Ok(doc)
    }

    /// Open the file again, then put the unsaved code on it as one change that can be undone.
    pub fn recover(id: u64, record: Record) -> Self {
        let Record {
            file,
            snapshot,
            code,
        } = record;
        let mut doc = file
            .as_ref()
            .and_then(|path| Self::open(id, path.clone()).ok())
            .unwrap_or_else(|| Self::new(id, String::new(), file));
        // Keep the old snapshot, so a save reports a change made after it.
        doc.disk_snapshot = snapshot.or(doc.disk_snapshot);
        let before = std::mem::replace(&mut doc.code, code);
        doc.record_code(&before);
        doc
    }

    pub fn record(&self) -> Record {
        Record {
            // JSON cannot store other paths. Recover such a document without its path.
            file: self.file.clone().filter(|path| path.to_str().is_some()),
            snapshot: self.disk_snapshot,
            code: self.code.clone(),
        }
    }

    pub fn generation(&self) -> Generation {
        self.generation
    }

    pub fn has_unsaved_code(&self) -> bool {
        self.code != self.saved_code
    }

    pub fn dirty(&self) -> bool {
        self.has_unsaved_code() || self.canvas.has_canvas_only_edits()
    }

    pub fn filename(&self) -> Option<Cow<'_, str>> {
        self.file
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map(std::ffi::OsStr::to_string_lossy)
    }

    pub fn title(&self) -> String {
        let name = self.filename().unwrap_or(Cow::Borrowed("new"));
        format!("{name}{}", if self.dirty() { " *" } else { "" })
    }

    fn changed(&mut self) {
        self.inline = None;
        self.generation.0 += 1;
        self.pending = Some(Instant::now() + DEBOUNCE);
        self.status = Notice::Idle;
    }

    pub fn request(&mut self, now: Instant) -> Option<Request> {
        if self.pending? > now {
            return None;
        }
        self.pending = None;
        Some(Request {
            id: self.id,
            generation: self.generation,
            code: self.code.clone(),
        })
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending
    }

    pub fn accept(&mut self, result: worker::Result, measure: &impl TextMeasure) {
        if result.id != self.id || result.generation != self.generation {
            return;
        }
        match result.parsed {
            Some(parsed) if parsed.diagram.is_err() => {
                self.status = Notice::Parse(parsed);
                self.finish_replay();
                return;
            }
            Some(ref parsed) => {
                if let Ok(diagram) = &parsed.diagram {
                    self.layout = oxiuml_diagram::layout(
                        diagram,
                        &oxiuml_sync::read(parsed),
                        self.previous
                            .as_ref()
                            .or_else(|| self.canvas.previous_layout()),
                        measure,
                    );
                }
            }
            None => self.layout = Layout::default(),
        }
        self.previous = None;
        self.valid_generation = result.generation;
        self.parsed = result.parsed;
        self.last_style_writeback = None;
        let (canvas, report) = apply(&self.canvas, self.layout.clone());
        self.canvas = canvas;
        self.finish_replay();
        self.status = Notice::Layout {
            skipped: self.layout.skipped.len(),
            capped: self
                .layout
                .warnings
                .iter()
                .any(|w| matches!(w, SizeCapped(_))),
            spacing: self
                .layout
                .warnings
                .iter()
                .any(|w| matches!(w, InsufficientFixedGap(_))),
            lost: !report.lost.is_empty(),
        };
    }

    fn finish_replay(&mut self) {
        for (command, direction) in self.replay.drain(..) {
            command.apply(&mut self.canvas, direction);
        }
    }

    pub fn status_text(&self, lang: Lang) -> Cow<'static, str> {
        match &self.status {
            Notice::Idle => Msg::Status(Status::Idle).text(lang),
            Notice::Worker(error) => Msg::Status(Status::ParserStartFailure(error)).text(lang),
            Notice::Writeback(error) => {
                Msg::Status(Status::CanvasUpdateFailure(error.text(lang))).text(lang)
            }
            Notice::File(msg) => msg.text(lang),
            Notice::Parse(parsed) => parsed
                .diagram
                .as_ref()
                .err()
                .and_then(|errors| errors.first())
                .map_or_else(
                    || Msg::Status(Status::ParserUnavailable).text(lang),
                    |error| {
                        diagnostics::message(
                            error,
                            Some(&SourceText::new(&self.code)),
                            error.span.map(|s| s.start),
                        )
                        .text(lang)
                    },
                ),
            Notice::Layout {
                skipped,
                capped,
                spacing,
                lost,
            } => {
                let mut parts = Vec::new();
                if *lost {
                    parts.push(Msg::Status(Status::CanvasOnlyEditsLost).text(lang));
                }
                if *skipped > 0 {
                    parts.push(Msg::Status(Status::UnsupportedStatements(*skipped)).text(lang));
                }
                if *capped {
                    parts.push(Msg::Gui(Label::SizeCapped).text(lang));
                }
                if *spacing {
                    parts.push(Msg::Gui(Label::InsufficientSpacing).text(lang));
                }
                if parts.is_empty() {
                    Msg::Status(Status::Idle).text(lang)
                } else {
                    parts.join(" · ").into()
                }
            }
        }
    }

    pub fn record_code(&mut self, before: &str) {
        if self.code == before {
            return;
        }
        let edit = difference(before, &self.code);
        let edits = self
            .track_source_edit(before, &edit)
            .unwrap_or_else(|| vec![edit]);
        if let Ok(group) = TextEditGroup::new(before, edits) {
            self.finish_replay();
            self.history.push([Change::Code(group)]);
            self.changed();
        }
    }

    pub fn current_parse(&self) -> Option<&Parsed> {
        self.parsed
            .as_ref()
            .filter(|_| self.generation == self.valid_generation)
    }

    pub fn current_directives(&self) -> Option<Directives> {
        self.current_parse().map(oxiuml_sync::read)
    }

    pub fn replay(&mut self, direction: Direction) {
        let Some(changes) = self.history.peek(direction) else {
            return;
        };
        let mut code = None;
        let mut canvas = None;
        let mut previous = None;
        let mut replay = Vec::new();
        for change in changes {
            match change {
                Change::Code(group) => {
                    let candidate = code.get_or_insert_with(|| self.code.clone());
                    if let Err(error) = group.apply(candidate, direction) {
                        self.status = Notice::Writeback(error.into());
                        return;
                    }
                    if let Some(layout) = group.previous_layout(direction) {
                        previous = Some(layout.clone());
                    }
                }
                Change::Canvas(command) => {
                    let candidate = canvas.get_or_insert_with(|| self.canvas.clone());
                    command.apply(candidate, direction);
                    if code.is_some() || self.generation != self.valid_generation {
                        replay.push((command.clone(), direction));
                    }
                }
            }
        }
        let mut cursor = self.cursor;
        if let Some(code) = &code {
            map_cursor(&mut cursor, &self.code, &difference(&self.code, code));
        }

        self.history.advance(direction);
        if let Some(canvas) = canvas {
            self.canvas = canvas;
        }
        if previous.is_some() {
            self.previous = previous;
        }
        self.replay.extend(replay);
        if let Some(code) = code {
            self.code = code;
            self.cursor = cursor;
            self.changed();
        }
    }

    fn refresh_writeback_parse(&self) -> Option<Parsed> {
        // Only the worker may advance the parse used by the displayed layout.
        (self.generation != self.valid_generation).then(|| oxiuml_syntax::parse(&self.code))
    }

    // A source-backed commit never uses model spans from an older source version.
    pub fn commit(&mut self, before: &Canvas, gesture: &Commit) {
        let fresh = self.refresh_writeback_parse();
        let plan = fresh
            .as_ref()
            .or(self.parsed.as_ref())
            .and_then(|p| p.diagram.as_ref().ok().map(|d| (p, d)))
            .map(|(parsed, diagram)| {
                commit(
                    before,
                    &self.canvas,
                    diagram,
                    &oxiuml_sync::read(parsed),
                    gesture,
                )
            });
        let mut changes = Vec::new();
        if let Some(plan) = plan {
            match self.writeback(
                &plan.changes,
                Some(before.displayed().clone()),
                fresh.as_ref(),
            ) {
                Ok(code) => changes.extend(code.map(Change::Code)),
                Err(error) => {
                    // The source can be invalid or newer than the last draw. Keep
                    // the visible edit, but warn on close until it can be saved.
                    self.status = Notice::Writeback(error);
                    self.history.push([Change::Canvas(Command::between(
                        before,
                        &self.canvas,
                        &self.canvas.canvas_only_edits(),
                    ))]);
                    return;
                }
            }
            plan.accept(&mut self.canvas);
            changes.push(Change::Canvas(Command::between(
                before,
                &self.canvas,
                &plan.canvas_only,
            )));
        } else {
            if fresh.is_some() {
                self.status = Notice::Writeback(WritebackError::InvalidSource);
            }
            changes.push(Change::Canvas(Command::between(
                before,
                &self.canvas,
                &self.canvas.canvas_only_edits(),
            )));
        }
        self.history.push(changes);
    }

    pub fn reset_routes(&mut self) {
        let fresh = self.refresh_writeback_parse();
        if let Some(parsed) = fresh.as_ref().or(self.parsed.as_ref()) {
            let changes = oxiuml_diagram::commit::reset_routes(
                &self.canvas.selection.keys,
                &oxiuml_sync::read(parsed),
            );
            self.record_writeback(&changes, fresh.as_ref());
        }
    }

    pub fn apply_source_changes(&mut self, changes: &[oxiuml_sync::Change]) {
        let fresh = self.refresh_writeback_parse();
        self.record_writeback(changes, fresh.as_ref());
    }

    fn record_writeback(&mut self, changes: &[oxiuml_sync::Change], fresh: Option<&Parsed>) {
        match self.writeback(changes, Some(self.canvas.displayed().clone()), fresh) {
            Ok(Some(group)) => self.history.push([Change::Code(group)]),
            Ok(None) => {}
            Err(error) => self.status = Notice::Writeback(error),
        }
    }

    fn writeback(
        &mut self,
        changes: &[oxiuml_sync::Change],
        before: Option<Layout>,
        fresh: Option<&Parsed>,
    ) -> Result<Option<TextEditGroup>, WritebackError> {
        use oxiuml_sync::{Change, Target};

        if changes.is_empty() {
            return Ok(None);
        }
        let parsed = fresh
            .or_else(|| self.current_parse())
            .ok_or(oxiuml_sync::SyncError::StaleParse)?;
        if parsed.diagram.is_err() {
            return Err(WritebackError::InvalidSource);
        }
        if fresh.is_some()
            && !targets::unchanged(
                self.parsed.as_ref(),
                self.last_style_writeback.as_ref(),
                parsed,
                changes,
            )
        {
            return Err(oxiuml_sync::SyncError::StaleParse.into());
        }
        let edits = oxiuml_sync::write(&SourceText::new(&self.code), parsed, changes)?;
        if edits.is_empty() {
            return Ok(None);
        }
        let mut group = TextEditGroup::new(&self.code, edits.clone())?;
        let mut updated = self.code.clone();
        group.apply(&mut updated, Direction::Redo)?;
        if changes
            .iter()
            .any(|change| matches!(change, oxiuml_sync::Change::TextEdited(_)))
            && oxiuml_syntax::parse(&updated).diagram.is_err()
        {
            return Err(WritebackError::InvalidCanvasText);
        }
        if updated.len() > MAX_BYTES {
            return Err(WritebackError::SizeLimit);
        }
        if let Some(before) = before {
            group = group.with_layouts(before, self.canvas.displayed().clone());
        }
        let mut current = self.code.clone();
        for edit in &edits {
            self.map_cursor(&current, edit);
            edit.apply(&mut current)?;
        }
        // These directives were changed by the canvas itself, not by source typing.
        // Advance only the style baseline; the worker still owns the displayed parse.
        if changes.iter().any(|change| {
            matches!(
                change,
                Change::Restyled(Target::Statement(_) | Target::Relation(_), _)
            )
        }) && !changes
            .iter()
            .any(|change| matches!(change, Change::TextEdited(_) | Change::Renamed(..)))
        {
            self.last_style_writeback = Some(oxiuml_syntax::parse(&updated));
        }
        self.code = updated;
        self.changed();
        Ok(Some(group))
    }

    pub fn save(
        &mut self,
        path: &std::path::Path,
        measure: &impl TextMeasure,
        mode: SaveMode,
    ) -> Result<(), SaveError> {
        use std::io::Error;

        let edits = if let Some((parsed, model)) = self
            .parsed
            .as_ref()
            .filter(|_| self.generation == self.valid_generation)
            .and_then(|parsed| parsed.diagram.as_ref().ok().map(|model| (parsed, model)))
        {
            let changes = oxiuml_diagram::commit::pin_canvas(
                self.canvas.displayed(),
                &self.layout,
                model,
                &oxiuml_sync::read(parsed),
                measure,
            );
            oxiuml_sync::write(&SourceText::new(&self.code), parsed, &changes)
                .map_err(Error::other)?
        } else {
            // The visible diagram is for older (or invalid) source. Never pin its geometry.
            Vec::new()
        };
        let mut pasted = self.code.clone();
        for edit in &edits {
            edit.apply(&mut pasted).map_err(Error::other)?;
        }
        // The exact candidate must fit and be written before document state changes.
        let expected = if matches!(mode, SaveMode::Check)
            && self
                .file
                .as_ref()
                .is_some_and(|old| files::same_file(old, path))
        {
            self.disk_snapshot.as_ref()
        } else {
            None
        };
        let snapshot = files::save(path, &pasted, expected)?;
        if !edits.is_empty() {
            let group = TextEditGroup::new(&self.code, edits.clone()).map_err(Error::other)?;
            let mut current = self.code.clone();
            for edit in &edits {
                self.map_cursor(&current, edit);
                edit.apply(&mut current).map_err(Error::other)?;
            }
            self.code = pasted;
            self.history.push([Change::Code(group)]);
            // Re-index spans without applying a layout. Bump the generation so
            // queued results for the pre-save source cannot redraw the canvas.
            let parsed = oxiuml_syntax::parse(&self.code);
            if let Ok(model) = &parsed.diagram {
                let reopened =
                    oxiuml_diagram::layout(model, &oxiuml_sync::read(&parsed), None, measure);
                self.canvas.remember_saved(&reopened);
            }
            self.generation.0 += 1;
            self.valid_generation = self.generation;
            self.pending = None;
            self.parsed = Some(parsed);
        }
        self.saved_code.clone_from(&self.code);
        self.file = Some(path.to_owned());
        self.disk_snapshot = Some(snapshot);
        Ok(())
    }

    fn map_cursor(&mut self, text: &str, edit: &TextEdit) {
        map_cursor(&mut self.cursor, text, edit);
    }
}

fn map_cursor(cursor: &mut Option<[usize; 2]>, text: &str, edit: &TextEdit) {
    let Some(indices) = cursor else {
        return;
    };
    let start = text[..edit.range.start].chars().count();
    let removed = text[edit.range.clone()].chars().count();
    let inserted = edit.text.chars().count();
    for index in indices {
        if *index >= start + removed {
            *index = *index - removed + inserted;
        } else if *index > start {
            *index = start + (*index - start).min(inserted);
        }
    }
}

fn difference(before: &str, after: &str) -> TextEdit {
    let start: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    let suffix: usize = before[start..]
        .chars()
        .rev()
        .zip(after[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    TextEdit {
        range: start..before.len() - suffix,
        text: after[start..after.len() - suffix].into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiuml_diagram::{FixedMeasure, geom::Vector, interact::Effect};
    use oxiuml_syntax::{NodeName, parse};

    mod save;

    fn result(id: u64, generation: u64, code: &str) -> worker::Result {
        worker::Result {
            id,
            generation: Generation(generation),
            parsed: Some(parse(code)),
        }
    }

    #[test]
    fn debounce_keeps_only_latest_unsent_code() {
        let mut doc = Document::new(2, String::new(), None);
        doc.code = "classDiagram".into();
        doc.record_code("");
        let first = doc.deadline().unwrap();
        assert!(
            doc.request(first.checked_sub(DEBOUNCE / 2).unwrap())
                .is_none()
        );
        doc.code.push_str("\nclass A");
        doc.record_code("classDiagram");
        let second = doc.deadline().unwrap();
        let request = doc.request(second).unwrap();
        assert_eq!(request.id, 2);
        assert_eq!(request.generation, Generation(2));
        assert_eq!(request.code, "classDiagram\nclass A");
        assert!(doc.request(second + DEBOUNCE).is_none());
    }

    #[test]
    fn stale_and_failed_parses_keep_last_good_canvas() {
        let code = "classDiagram\nclass A";
        let mut doc = Document::new(4, code.into(), None);
        doc.accept(result(4, 1, code), &FixedMeasure);
        assert_eq!(doc.canvas.displayed().elements().len(), 1);
        doc.code = "nonsense".into();
        doc.record_code(code);
        doc.accept(result(4, 1, "classDiagram\nclass B"), &FixedMeasure);
        assert!(doc.current_directives().is_none());
        doc.accept(result(4, 2, &doc.code), &FixedMeasure);
        assert!(matches!(doc.status, Notice::Parse(_)));
        assert_eq!(doc.canvas.displayed().elements().len(), 1);
        doc.code.clear();
        doc.record_code("nonsense");
        doc.accept(
            worker::Result {
                id: 4,
                generation: Generation(3),
                parsed: None,
            },
            &FixedMeasure,
        );
        assert_eq!(doc.canvas.displayed().elements(), []);
    }

    fn move_class(doc: &mut Document, name: &str) {
        let before = doc.canvas.clone();
        doc.canvas.edit(&Effect::MoveElements {
            keys: vec![oxiuml_diagram::ElementKey::Class(NodeName::from(name))],
            delta: Vector::new(10, 20),
        });
        doc.commit(&before, &Commit::default());
    }

    #[test]
    fn consecutive_canvas_moves_write_both_positions_and_undo_only_the_second() {
        let code = "classDiagram\nclass A\nclass B\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        move_class(&mut doc, "A");
        let first = doc.code.clone();
        assert!(first.contains("%% @layout A "));
        move_class(&mut doc, "B");
        assert!(doc.code.contains("%% @layout A "));
        assert!(doc.code.contains("%% @layout B "));
        assert!(doc.current_parse().is_none());
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, first);
    }

    #[test]
    fn consecutive_message_foregrounds_write_both_attached_styles() {
        use oxiuml_diagram::panel::{Color, UmletColor};

        let code = "sequenceDiagram\nA->>B: First\nB->>A: Second\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        for (index, color) in [UmletColor::Red, UmletColor::Blue].into_iter().enumerate() {
            let before = doc.canvas.clone();
            let mut message = before
                .displayed()
                .elements()
                .iter()
                .filter(|element| matches!(element.key, oxiuml_diagram::ElementKey::Message(_)))
                .nth(index)
                .unwrap()
                .clone();
            message.panel.fg = Some(Color::Named(color));
            doc.canvas.insert(message);
            doc.commit(&before, &Commit::default());
        }
        assert_eq!(
            doc.code,
            "sequenceDiagram\n%% @style stroke:red\nA->>B: First\n%% @style stroke:blue\nB->>A: Second\n"
        );
    }

    #[test]
    fn ox01_style_edit_after_insert_does_not_style_new_message() {
        use oxiuml_diagram::panel::{Color, UmletColor};
        use oxiuml_sync::{StatementTarget, Target};

        let code = "sequenceDiagram\nA->>B: First\nB->>A: Second\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        let edited = "sequenceDiagram\nA->>B: New\nA->>B: First\nB->>A: Second\n";
        doc.code = edited.into();
        doc.record_code(code);
        assert!(doc.current_parse().is_none());

        let before = doc.canvas.clone();
        let mut message = before
            .displayed()
            .elements()
            .iter()
            .find(|element| matches!(element.key, oxiuml_diagram::ElementKey::Message(_)))
            .unwrap()
            .clone();
        message.panel.fg = Some(Color::Named(UmletColor::Red));
        doc.canvas.insert(message);
        doc.commit(&before, &Commit::default());

        let parsed = parse(&doc.code);
        assert!(parsed.diagram.is_ok());
        let new = Target::Statement(StatementTarget::Message(0));
        assert!(!oxiuml_sync::read(&parsed).style.contains_key(&new));
        assert_eq!(doc.code, edited);
        assert!(doc.canvas.has_canvas_only_edits());
        assert!(matches!(doc.status, Notice::Writeback(_)));
    }

    #[test]
    fn ox01_style_edit_after_swap_does_not_style_other_message() {
        use oxiuml_diagram::{
            ElementKey,
            panel::{Color, UmletColor},
        };

        for (code, edited) in [
            (
                "sequenceDiagram\n%% @style stroke:red\nA->>B: Ping\n%% @style stroke:blue\nA->>B: Ping\n",
                "sequenceDiagram\n%% @style stroke:blue\nA->>B: Ping\n%% @style stroke:red\nA->>B: Ping\n",
            ),
            (
                "sequenceDiagram\nA->>B: Ping\nA->>B: Ping\n%% @style message:0 stroke:red\n%% @style message:1 stroke:blue\n",
                "sequenceDiagram\nA->>B: Ping\nA->>B: Ping\n%% @style message:0 stroke:blue\n%% @style message:1 stroke:red\n",
            ),
        ] {
            let mut doc = Document::new(1, code.into(), None);
            doc.accept(result(1, 1, code), &FixedMeasure);
            doc.code = edited.into();
            doc.record_code(code);
            assert!(doc.current_parse().is_none());

            let before = doc.canvas.clone();
            let mut message = before
                .displayed()
                .elements()
                .iter()
                .find(|element| matches!(element.key, ElementKey::Message(_)))
                .unwrap()
                .clone();
            assert_eq!(message.panel.fg, Some(Color::Named(UmletColor::Red)));
            message.panel.fg = Some(Color::Named(UmletColor::Green));
            doc.canvas.insert(message);
            doc.commit(&before, &Commit::default());

            assert_eq!(doc.code, edited);
            assert!(doc.canvas.has_canvas_only_edits());
            assert!(matches!(doc.status, Notice::Writeback(_)));
        }
    }

    #[test]
    fn ox01_style_edit_after_insert_does_not_style_new_duplicate_relation() {
        use oxiuml_diagram::{
            ElementKey,
            panel::{Color, UmletColor},
        };

        let code = "classDiagram\nA -- B: First\nA -- B: Second\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        doc.code = "classDiagram\nA -- B: New\nA -- B: First\nA -- B: Second\n".into();
        doc.record_code(code);
        assert!(doc.current_parse().is_none());

        let before = doc.canvas.clone();
        let mut relation = before
            .displayed()
            .elements()
            .iter()
            .find(|element| matches!(&element.key, ElementKey::Relation(id) if id.ordinal == 0))
            .unwrap()
            .clone();
        relation.panel.fg = Some(Color::Named(UmletColor::Red));
        doc.canvas.insert(relation);
        doc.commit(&before, &Commit::default());

        assert!(!doc.code.contains("%% @style A B none none solid 0 "));
    }

    #[test]
    fn ox01_style_edit_after_swap_does_not_style_other_relation() {
        use oxiuml_diagram::{
            ElementKey,
            panel::{Color, UmletColor},
        };

        let code = "classDiagram\nA -- B\nA -- B\n%% @style A B none none solid 0 stroke:red\n%% @style A B none none solid 1 stroke:blue\n";
        let edited = "classDiagram\nA -- B\nA -- B\n%% @style A B none none solid 0 stroke:blue\n%% @style A B none none solid 1 stroke:red\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        doc.code = edited.into();
        doc.record_code(code);
        assert!(doc.current_parse().is_none());

        let before = doc.canvas.clone();
        let mut relation = before
            .displayed()
            .elements()
            .iter()
            .find(|element| matches!(&element.key, ElementKey::Relation(id) if id.ordinal == 0))
            .unwrap()
            .clone();
        assert_eq!(relation.panel.fg, Some(Color::Named(UmletColor::Red)));
        relation.panel.fg = Some(Color::Named(UmletColor::Green));
        doc.canvas.insert(relation);
        doc.commit(&before, &Commit::default());

        assert_eq!(doc.code, edited);
        assert!(doc.canvas.has_canvas_only_edits());
        assert!(matches!(doc.status, Notice::Writeback(_)));
    }

    #[test]
    fn ox09_failed_mixed_undo_keeps_history_and_canvas() {
        use oxiuml_diagram::ElementKey;

        let code = "classDiagram\nclass A\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        let class = ElementKey::Class(NodeName::from("A"));
        let mut manual = doc.canvas.displayed().get(&class).unwrap().clone();
        manual.key = ElementKey::Manual(1);
        doc.canvas.insert(manual);
        let before = doc.canvas.clone();
        doc.canvas.edit(&Effect::MoveElements {
            keys: vec![class, ElementKey::Manual(1)],
            delta: Vector::new(10, 20),
        });
        doc.commit(&before, &Commit::default());
        assert!(doc.code.contains("%% @layout A "));

        // Inject a same-length mismatch without recording another history entry.
        doc.code = doc.code.replace("%% @layout A ", "%% @layout X ");
        doc.cursor = Some([doc.code.chars().count(); 2]);
        let stale_code = doc.code.clone();
        let canvas = doc.canvas.clone();
        let history = doc.history.clone();
        let (cursor, generation, pending) = (doc.cursor, doc.generation, doc.pending);
        let replay = doc.replay.clone();
        doc.replay(Direction::Undo);

        assert!(matches!(&doc.status, Notice::Writeback(_)));
        assert_eq!(doc.code, stale_code);
        assert_eq!(
            (doc.cursor, doc.generation, doc.pending),
            (cursor, generation, pending)
        );
        assert_eq!(
            (&doc.history, &doc.canvas, &doc.replay),
            (&history, &canvas, &replay)
        );
    }

    #[test]
    fn ox09_failed_redo_keeps_history_position() {
        let code = "classDiagram\nclass A\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.code = "classDiagram\nclass B\n".into();
        doc.record_code(code);
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, code);
        assert!(doc.history.can_redo());

        let stale_code = "classDiagram\nclass X\n";
        doc.code = stale_code.into();
        doc.replay(Direction::Redo);
        assert!(matches!(&doc.status, Notice::Writeback(_)));
        assert_eq!(doc.code, stale_code);
        assert!(doc.history.can_redo());
    }

    #[test]
    fn stale_invalid_source_keeps_canvas_edit_and_reports_invalid_source() {
        let code = "classDiagram\nclass A\n";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        doc.code = "nonsense".into();
        doc.record_code(code);
        move_class(&mut doc, "A");
        assert_eq!(doc.code, "nonsense");
        assert!(doc.canvas.has_canvas_only_edits());
        assert!(matches!(
            doc.status,
            Notice::Writeback(WritebackError::InvalidSource)
        ));
    }

    #[test]
    fn ox13_writeback_error_localizes_the_reason() {
        let mut doc = Document::new(1, "nonsense".into(), None);
        doc.apply_source_changes(&[oxiuml_sync::Change::TextEdited(TextEdit {
            range: 0..0,
            text: "classDiagram\n".into(),
        })]);

        assert_eq!(
            doc.status_text(Lang::En),
            "Cannot update the canvas: The source is not valid Mermaid."
        );
        let korean = doc.status_text(Lang::Ko);
        assert!(
            korean
                .strip_prefix("캔버스 반영 실패: ")
                .is_some_and(|reason| reason.chars().any(|ch| ('가'..='힣').contains(&ch))),
            "{korean}"
        );
    }

    #[test]
    fn commit_is_one_source_undo_group_and_keeps_cursor_relative_to_code() {
        let code = "classDiagram\nclass A\n%% 한글";
        let mut doc = Document::new(1, code.into(), None);
        doc.accept(result(1, 1, code), &FixedMeasure);
        let before = doc.canvas.clone();
        doc.cursor = Some([code.chars().count(); 2]);
        doc.canvas.edit(&Effect::MoveElements {
            keys: vec![oxiuml_diagram::ElementKey::Class(NodeName::from("A"))],
            delta: Vector::new(10, 20),
        });
        doc.commit(&before, &Commit::default());
        assert!(doc.code.contains("%% @layout A 30 40"));
        assert_eq!(doc.cursor, Some([doc.code.chars().count(); 2]));
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, code);
        assert!(!doc.history.can_undo());
        doc.replay(Direction::Redo);
        assert!(doc.code.contains("%% @layout A 30 40"));
    }
}
