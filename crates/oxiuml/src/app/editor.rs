use eframe::egui::{self, Context, Event, Id, ImeEvent, Key, Modifiers, Ui};
use egui::text::{CCursor, CCursorRange};

use super::{App, document::Notice, files, menus::Action};
use crate::i18n::Label;

pub(super) fn id(doc: u64) -> Id {
    Id::unique(("mermaid code", doc))
}

impl App {
    pub(super) fn editor(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let doc = &mut self.docs[self.active];
        let id = id(doc.id);
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.label(Label::Editor.text(lang));
        let status = doc.status_text(lang);
        let height = (ui.available_height() - 24.0).max(30.0);
        let before = if self.ime_before.is_none() {
            Some(doc.code.clone())
        } else {
            None
        };
        if let Some([primary, secondary]) = doc.cursor
            && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id)
        {
            let old = state.cursor.char_range();
            if old.is_none_or(|old| {
                usize::from(old.primary.index) != primary
                    || usize::from(old.secondary.index) != secondary
            }) {
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(secondary),
                    CCursor::new(primary),
                )));
                state.store(ui.ctx(), id);
            }
        }
        let output = egui::ScrollArea::both()
            .id_salt(("source-scroll", doc.id))
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, _: f32| {
                    let job = egui::text::LayoutJob::simple(
                        buffer.as_str().to_owned(),
                        egui::FontId::monospace(13.0),
                        ui.visuals().text_color(),
                        f32::INFINITY,
                    );
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                egui::TextEdit::multiline(&mut doc.code)
                    .id(id)
                    .code_editor()
                    .font(egui::FontId::monospace(13.0))
                    .desired_width(f32::INFINITY)
                    .desired_rows(1)
                    .min_size(egui::vec2(ui.available_width(), height))
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner;
        if let Some(range) = output.cursor_range {
            doc.cursor = Some([range.primary.index.into(), range.secondary.index.into()]);
        }
        if self.composing {
            if self.ime_before.is_none() {
                self.ime_before = before;
            }
        } else if let Some(before) = self.ime_before.take().or(before) {
            if doc.code.len() > files::MAX_BYTES {
                doc.code = before;
                doc.status = Notice::File(crate::i18n::Msg::Gui(Label::SizeLimit));
            } else {
                if doc.code.contains('\r') {
                    doc.code = files::normalize(&doc.code);
                }
                doc.record_code(&before);
            }
        }
        ui.add(egui::Label::new(egui::RichText::new(status.as_ref()).size(11.0)).truncate())
            .on_hover_text(status);
    }

    pub(super) fn capture_ime(&mut self, ctx: &Context) -> bool {
        let focused = ctx.memory(|m| m.has_focus(id(self.docs[self.active].id)));
        if !focused {
            self.composing = false;
        }
        let mut ime_frame = self.composing;
        if focused {
            ctx.input(|input| {
                for event in &input.events {
                    if let Event::Ime(ime) = event {
                        match ime {
                            ImeEvent::Preedit { text, .. } => {
                                self.composing = !text.is_empty();
                                ime_frame = true;
                            }
                            ImeEvent::Commit(_) => {
                                self.composing = false;
                                ime_frame = true;
                            }
                            _ => {}
                        }
                    }
                }
            });
        }
        ime_frame
    }

    pub(super) fn editor_action(&self, ctx: &Context, action: &Action) -> bool {
        if !self.editor_focused {
            return false;
        }
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let event = match action {
            Action::Copy => Event::Copy,
            Action::Cut => Event::Cut,
            Action::Paste => {
                ctx.memory_mut(|m| m.request_focus(id(self.docs[self.active].id)));
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                return true;
            }
            Action::SelectAll => key(Key::A, Modifiers::COMMAND),
            Action::Delete => key(Key::Delete, Modifiers::NONE),
            _ => return false,
        };
        ctx.memory_mut(|m| m.request_focus(id(self.docs[self.active].id)));
        ctx.input_mut(|input| input.events.push(event));
        true
    }
}
