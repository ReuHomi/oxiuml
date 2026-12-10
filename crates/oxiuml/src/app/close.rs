use eframe::egui::{self, Context};

use super::{App, document::Document};
use crate::i18n::{CloseQuestion, Label};

#[derive(Default)]
pub(super) enum State {
    #[default]
    Idle,
    Confirm(Pending),
    Approved,
}

impl State {
    pub fn idle(&self) -> bool {
        matches!(self, Self::Idle)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pending {
    index: usize,
    window: bool,
    question: CloseQuestion,
}

#[derive(Clone, Copy)]
enum Answer {
    Save,
    Discard,
    Cancel,
}

fn question(doc: &Document, check_source: bool) -> Option<CloseQuestion> {
    if check_source && doc.code != doc.saved_code {
        Some(CloseQuestion::Source)
    } else if doc.canvas.has_canvas_only_edits() {
        Some(CloseQuestion::Canvas)
    } else {
        None
    }
}

impl App {
    pub(super) fn request_close_tab(&mut self, index: usize, ctx: &Context) {
        self.continue_close(index, false, ctx);
    }

    pub(super) fn request_close_window(&mut self, ctx: &Context) {
        if self.close.idle() && self.save_conflict.is_none() {
            self.continue_close(0, true, ctx);
        }
    }

    pub(super) fn intercept_close(&mut self, ctx: &Context) {
        if ctx.input(|input| input.viewport().close_requested())
            && !matches!(self.close, State::Approved)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request_close_window(ctx);
        }
    }

    fn continue_close(&mut self, index: usize, window: bool, ctx: &Context) {
        if window {
            for index in index..self.docs.len() {
                if let Some(question) = question(&self.docs[index], true) {
                    self.active = index;
                    self.close = State::Confirm(Pending {
                        index,
                        window,
                        question,
                    });
                    return;
                }
            }
            self.close = State::Approved;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if let Some(question) = question(&self.docs[index], true) {
            self.close = State::Confirm(Pending {
                index,
                window,
                question,
            });
        } else {
            self.close_tab(index);
        }
    }

    pub(super) fn close_prompt(&mut self, ctx: &Context) {
        let State::Confirm(pending) = self.close else {
            return;
        };
        let lang = self.lang;
        let doc = &self.docs[pending.index];
        let name = doc.filename();
        let id = egui::Id::unique(("close confirmation", doc.id, pending.question));
        let source = pending.question == CloseQuestion::Source;
        let result = egui::Modal::new(id).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(pending.question.message(name.as_deref(), lang));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let mut answer = None;
                if source {
                    let save = ui.button(Label::ConfirmSave.text(lang));
                    if save.clicked() {
                        answer = Some(Answer::Save);
                    }
                    if ui.button(Label::DiscardSource.text(lang)).clicked() {
                        answer = Some(Answer::Discard);
                    }
                } else if ui.button(Label::DiscardCanvas.text(lang)).clicked() {
                    answer = Some(Answer::Discard);
                }
                if ui.button(Label::Cancel.text(lang)).clicked() {
                    answer = Some(Answer::Cancel);
                }
                answer
            })
            .inner
        });
        let answer = if result.should_close() {
            Some(Answer::Cancel)
        } else {
            result.inner.or_else(|| {
                ctx.input_mut(|input| {
                    input
                        .consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        .then_some(if source { Answer::Save } else { Answer::Cancel })
                })
            })
        };
        let Some(answer) = answer else { return };
        self.close = State::Idle;
        match answer {
            Answer::Cancel => return,
            Answer::Save if !self.save_file(pending.index, false) => return,
            Answer::Save | Answer::Discard => {}
        }
        if source && question(&self.docs[pending.index], false).is_some() {
            self.close = State::Confirm(Pending {
                question: CloseQuestion::Canvas,
                ..pending
            });
        } else if pending.window {
            self.continue_close(pending.index + 1, true, ctx);
        } else {
            self.close_tab(pending.index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiuml_diagram::{
        Element, ElementKey, ElementKind,
        geom::{Grid, Point, Rect},
        panel::Panel,
    };

    #[test]
    fn view_is_not_dirty_but_source_and_canvas_edits_prompt_in_order() {
        let mut doc = Document::new(0, String::new(), None);
        doc.view.grid = Grid::new(15).unwrap();
        doc.view.origin = Point::new(80.0, 40.0);
        assert_eq!(question(&doc, true), None);
        assert_eq!(doc.title(), "new");
        doc.code = "classDiagram".into();
        assert_eq!(question(&doc, true), Some(CloseQuestion::Source));
        doc.canvas.insert(Element {
            key: ElementKey::Manual(1),
            kind: ElementKind::Note,
            bounds: Rect::new(0, 0, 20, 20),
            panel: Panel::default(),
            points: Vec::new(),
        });
        assert_eq!(question(&doc, true), Some(CloseQuestion::Source));
        assert_eq!(question(&doc, false), Some(CloseQuestion::Canvas));
        doc.saved_code.clone_from(&doc.code);
        assert_eq!(question(&doc, true), Some(CloseQuestion::Canvas));
        assert_eq!(doc.title(), "new *");
    }
}
