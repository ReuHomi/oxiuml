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
    files::MAX_BYTES,
    worker::{self, DEBOUNCE, Generation, Request},
};
use crate::{
    diagnostics,
    i18n::{Label, Lang, Msg, Status},
};

#[derive(Default)]
pub(super) enum Notice {
    #[default]
    Idle,
    Parse(Parsed),
    Worker(String),
    Writeback(String),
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
    pub parsed: Option<Parsed>,
    pub layout: Layout,
    pub canvas: Canvas,
    pub view: View,
    pub history: History,
    pub status: Notice,
    pub gesture: super::canvas::GestureState,
    pub cursor: Option<[usize; 2]>,
    generation: Generation,
    valid_generation: Generation,
    pending: Option<Instant>,
    previous: Option<Layout>,
    refresh_only: bool,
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
            pending,
            parsed: None,
            layout: Layout::default(),
            canvas: Canvas::default(),
            view: View::default(),
            history: History::default(),
            status: Notice::Idle,
            gesture: super::canvas::GestureState::default(),
            cursor: None,
            generation: Generation(u64::from(pending.is_some())),
            valid_generation: Generation::default(),
            previous: None,
            refresh_only: false,
            replay: Vec::new(),
        }
    }

    pub fn dirty(&self) -> bool {
        self.code != self.saved_code || self.canvas.has_canvas_only_edits()
    }

    pub fn title(&self) -> String {
        let name = self
            .file
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map_or_else(|| Cow::Borrowed("new"), std::ffi::OsStr::to_string_lossy);
        format!("{name}{}", if self.dirty() { " *" } else { "" })
    }

    fn changed(&mut self) {
        self.refresh_only = false;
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
        if let Some(parsed) = &result.parsed {
            let Ok(diagram) = &parsed.diagram else {
                self.status = Notice::Parse(result.parsed.expect("a parsed error"));
                self.finish_replay();
                return;
            };
            if self.refresh_only {
                self.parsed = result.parsed;
                self.valid_generation = result.generation;
                self.refresh_only = false;
                self.finish_replay();
                return;
            }
            self.layout = oxiuml_diagram::layout(
                diagram,
                &oxiuml_sync::read(parsed),
                self.previous
                    .as_ref()
                    .or_else(|| self.canvas.previous_layout()),
                measure,
            );
        } else {
            self.layout = Layout::default();
        }
        self.previous = None;
        self.valid_generation = result.generation;
        self.parsed = result.parsed;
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
            Notice::Writeback(error) => Msg::Status(Status::CanvasUpdateFailure(error)).text(lang),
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
        if let Ok(group) = TextEditGroup::new(before, vec![edit]) {
            self.finish_replay();
            self.history.push([Change::Code(group)]);
            self.changed();
        }
    }

    pub fn current_directives(&self) -> Option<Directives> {
        (self.valid_generation == self.generation)
            .then_some(self.parsed.as_ref())
            .flatten()
            .map(oxiuml_sync::read)
    }

    pub fn replay(&mut self, direction: Direction) {
        let changes: Vec<_> = match direction {
            Direction::Undo => self.history.undo().into_iter().flatten().cloned().collect(),
            Direction::Redo => self.history.redo().into_iter().flatten().cloned().collect(),
        };
        let before = self.code.clone();
        let mut redraw = false;
        for change in changes {
            match change {
                Change::Code(group) => {
                    if let Err(error) = group.apply(&mut self.code, direction) {
                        self.status = Notice::Writeback(error.to_string());
                        break;
                    }
                    if let Some(previous) = group.previous_layout(direction) {
                        self.previous = Some(previous.clone());
                    }
                    redraw = true;
                }
                Change::Canvas(command) => {
                    command.apply(&mut self.canvas, direction);
                    if redraw || self.generation != self.valid_generation {
                        self.replay.push((command, direction));
                    }
                }
            }
        }
        if redraw {
            self.map_cursor(&before, &difference(&before, &self.code));
            self.changed();
        }
    }

    // A source-backed commit never uses model spans from an older source version.
    pub fn commit(&mut self, before: Canvas, gesture: &Commit) {
        let plan = self
            .parsed
            .as_ref()
            .and_then(|p| p.diagram.as_ref().ok().map(|d| (p, d)))
            .map(|(parsed, diagram)| {
                commit(
                    &before,
                    &self.canvas,
                    diagram,
                    &oxiuml_sync::read(parsed),
                    gesture,
                )
            });
        let mut changes = Vec::new();
        if let Some(plan) = plan {
            match self.writeback(&plan.changes, Some(before.displayed().clone())) {
                Ok(code) => changes.extend(code.map(Change::Code)),
                Err(error) => {
                    self.canvas = before;
                    self.status = Notice::Writeback(error.to_string());
                    return;
                }
            }
            plan.accept(&mut self.canvas);
            changes.push(Change::Canvas(Command::between(
                &before,
                &self.canvas,
                &plan.canvas_only,
            )));
        } else {
            changes.push(Change::Canvas(Command::between(
                &before,
                &self.canvas,
                &self.canvas.canvas_only_edits(),
            )));
        }
        self.history.push(changes);
    }

    pub fn reset_routes(&mut self) {
        if let Some(directives) = self.current_directives() {
            let changes =
                oxiuml_diagram::commit::reset_routes(&self.canvas.selection.keys, &directives);
            self.apply_source_changes(&changes);
        }
    }

    pub fn apply_source_changes(&mut self, changes: &[oxiuml_sync::Change]) {
        match self.writeback(changes, Some(self.canvas.displayed().clone())) {
            Ok(Some(group)) => self.history.push([Change::Code(group)]),
            Ok(None) => {}
            Err(error) => self.status = Notice::Writeback(error.to_string()),
        }
    }

    fn writeback(
        &mut self,
        changes: &[oxiuml_sync::Change],
        before: Option<Layout>,
    ) -> anyhow::Result<Option<TextEditGroup>> {
        if changes.is_empty() {
            return Ok(None);
        }
        let parsed = self
            .parsed
            .as_ref()
            .filter(|_| self.generation == self.valid_generation)
            .ok_or(oxiuml_sync::SyncError::StaleParse)?;
        let edits = oxiuml_sync::write(&SourceText::new(&self.code), parsed, changes)?;
        if edits.is_empty() {
            return Ok(None);
        }
        let mut group = TextEditGroup::new(&self.code, edits.clone())?;
        let mut updated = self.code.clone();
        group.apply(&mut updated, Direction::Redo)?;
        anyhow::ensure!(
            updated.len() <= MAX_BYTES,
            "{}",
            Msg::Gui(Label::SizeLimit).text(Lang::En)
        );
        if let Some(before) = before {
            group = group.with_layouts(before, self.canvas.displayed().clone());
        }
        let mut current = self.code.clone();
        for edit in &edits {
            self.map_cursor(&current, edit);
            edit.apply(&mut current)?;
        }
        self.code = updated;
        self.changed();
        Ok(Some(group))
    }

    pub fn save(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        let mut code = self.code.clone();
        let mut edits = Vec::new();
        let mut group = None;
        if let Some(parsed) = self
            .parsed
            .as_ref()
            .filter(|_| self.generation == self.valid_generation)
        {
            let changes: Vec<_> = oxiuml_diagram::apply::box_positions(self.canvas.displayed())
                .into_iter()
                .map(|(name, p)| {
                    oxiuml_sync::Change::Moved(name, oxiuml_sync::DirectivePoint { x: p.x, y: p.y })
                })
                .collect();
            edits = oxiuml_sync::write(&SourceText::new(&code), parsed, &changes)
                .map_err(std::io::Error::other)?;
            if !edits.is_empty() {
                let history =
                    TextEditGroup::new(&code, edits.clone()).map_err(std::io::Error::other)?;
                history
                    .apply(&mut code, Direction::Redo)
                    .map_err(std::io::Error::other)?;
                group = Some(history);
            }
        }
        super::files::save(path, &code)?;
        if let Some(group) = group {
            let mut current = self.code.clone();
            for edit in &edits {
                self.map_cursor(&current, edit);
                edit.apply(&mut current).map_err(std::io::Error::other)?;
            }
            self.code = code;
            self.history.push([Change::Code(group)]);
            self.changed();
            self.refresh_only = true;
        }
        self.saved_code.clone_from(&self.code);
        Ok(())
    }

    fn map_cursor(&mut self, text: &str, edit: &TextEdit) {
        let Some(indices) = &mut self.cursor else {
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
        doc.commit(before, &Commit::default());
        assert!(doc.code.contains("%% @layout A 30 40"));
        assert_eq!(doc.cursor, Some([doc.code.chars().count(); 2]));
        doc.replay(Direction::Undo);
        assert_eq!(doc.code, code);
        assert!(!doc.history.can_undo());
        doc.replay(Direction::Redo);
        assert!(doc.code.contains("%% @layout A 30 40"));
    }
}
