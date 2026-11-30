use std::path::PathBuf;

use eframe::egui::{self, Context, Key, KeyboardShortcut, Modifiers, Ui};
use oxiuml_diagram::{
    geom::{Grid, Point},
    history::Direction,
    interact::Shortcut,
    panel::Color,
};

use super::{
    App,
    canvas::{self, Alignment},
};
use crate::{
    export::Format,
    i18n::{Label, Lang},
};

pub(super) enum Action {
    New,
    Open,
    Recent(PathBuf),
    Save,
    SaveAs,
    Export,
    ExportDialog,
    ExportAs(Format),
    Close,
    Exit,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    SelectAll,
    Delete,
    Group,
    Ungroup,
    Align(Alignment),
    Layer(i32),
    Font(i32),
    Color(bool, Option<Color>),
    ResetRoute,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Language(Lang),
    About,
    ToggleEditor,
}

impl From<Shortcut> for Action {
    fn from(shortcut: Shortcut) -> Self {
        match shortcut {
            Shortcut::Delete => Self::Delete,
            Shortcut::Copy => Self::Copy,
            Shortcut::Cut => Self::Cut,
            Shortcut::Paste => Self::Paste,
            Shortcut::Group => Self::Group,
            Shortcut::Ungroup => Self::Ungroup,
            Shortcut::Undo => Self::Undo,
            Shortcut::Redo => Self::Redo,
        }
    }
}

pub(in crate::app) fn item(
    ui: &mut Ui,
    label: &str,
    action: Action,
    enabled: bool,
    out: &mut Option<Action>,
) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(shortcut) = shortcut(&action) {
        button = button.shortcut_text(ui.ctx().format_shortcut(&shortcut));
    }
    if ui.add_enabled(enabled, button).clicked() {
        *out = Some(action);
        ui.close();
        true
    } else {
        false
    }
}

fn shortcut(action: &Action) -> Option<KeyboardShortcut> {
    let (mods, key) = match action {
        Action::New => (Modifiers::COMMAND, Key::N),
        Action::Open => (Modifiers::COMMAND, Key::O),
        Action::Save => (Modifiers::COMMAND, Key::S),
        Action::SaveAs => (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S),
        Action::Export => (Modifiers::COMMAND, Key::E),
        Action::Close => (Modifiers::COMMAND, Key::W),
        Action::Undo => (Modifiers::COMMAND, Key::Z),
        Action::Redo => (Modifiers::COMMAND, Key::Y),
        Action::Copy => (Modifiers::COMMAND, Key::C),
        Action::Cut => (Modifiers::COMMAND, Key::X),
        Action::Paste => (Modifiers::COMMAND, Key::V),
        Action::SelectAll => (Modifiers::COMMAND, Key::A),
        Action::Group => (Modifiers::COMMAND, Key::G),
        Action::Ungroup => (Modifiers::COMMAND, Key::U),
        Action::Delete => (
            Modifiers::NONE,
            if cfg!(target_os = "macos") {
                Key::Backspace
            } else {
                Key::Delete
            },
        ),
        Action::ZoomIn => (Modifiers::NONE, Key::Plus),
        Action::ZoomOut => (Modifiers::NONE, Key::Minus),
        _ => return None,
    };
    Some(KeyboardShortcut::new(mods, key))
}

impl App {
    pub(super) fn keyboard(&mut self, ctx: &Context) {
        // The TextEdit's built-in undo stack must never see these shortcuts.
        let mut action = ctx.input_mut(|input| {
            if input.consume_shortcut(&KeyboardShortcut::new(
                Modifiers::COMMAND.plus(Modifiers::SHIFT),
                Key::Z,
            )) {
                return Some(Action::Redo);
            }
            [
                Action::SaveAs,
                Action::Undo,
                Action::Redo,
                Action::New,
                Action::Open,
                Action::Save,
                Action::Export,
                Action::Close,
            ]
            .into_iter()
            .find(|action| shortcut(action).is_some_and(|key| input.consume_shortcut(&key)))
        });
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique("diagram search")));
        }
        if self.editor_focused && cfg!(target_os = "macos") {
            ctx.input_mut(|input| {
                input.consume_key(Modifiers::COMMAND, Key::Backspace);
            });
        }
        if let Some(action) = action.take() {
            self.action(action, ctx);
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep menu items in specification order"
    )]
    pub(super) fn toolbar(&mut self, ui: &mut Ui) {
        let doc = &self.docs[self.active];
        let lang = self.lang;
        let text = |label: Label| label.text(lang);
        let mut action = None;
        let mut grid = doc.view.grid;
        let mut search = std::mem::take(&mut self.search);
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(text(Label::File), |ui| {
                for (label, cmd) in [
                    (Label::New, Action::New),
                    (Label::Open, Action::Open),
                    (Label::Save, Action::Save),
                    (Label::SaveAs, Action::SaveAs),
                    (Label::Export, Action::Export),
                ] {
                    item(ui, text(label), cmd, true, &mut action);
                }
                ui.separator();
                item(ui, text(Label::Close), Action::Close, true, &mut action);
                self.recent_menu(ui, &mut action);
                ui.separator();
                let elements = !doc.canvas.displayed().elements().is_empty();
                item(
                    ui,
                    text(Label::ExportMore),
                    Action::ExportDialog,
                    elements,
                    &mut action,
                );
                ui.add_enabled_ui(elements, |ui| {
                    ui.menu_button(text(Label::ExportAs), |ui| {
                        for (label, format) in [
                            ("JPG...", Format::Jpg),
                            ("PDF...", Format::Pdf),
                            ("PNG...", Format::Png),
                            ("SVG...", Format::Svg),
                        ] {
                            item(ui, label, Action::ExportAs(format), true, &mut action);
                        }
                    });
                });
                ui.separator();
                item(ui, text(Label::Exit), Action::Exit, true, &mut action);
            });
            ui.menu_button(text(Label::Edit), |ui| {
                let selected = !doc.canvas.selection.keys.is_empty();
                let elements = !doc.canvas.displayed().elements().is_empty();
                let editor = self.editor_focused;
                let text_selection = editor && doc.cursor.is_some_and(|[a, b]| a != b);
                item(
                    ui,
                    text(Label::Undo),
                    Action::Undo,
                    doc.history.can_undo(),
                    &mut action,
                );
                item(
                    ui,
                    text(Label::Redo),
                    Action::Redo,
                    doc.history.can_redo(),
                    &mut action,
                );
                ui.separator();
                for (label, cmd, enabled) in [
                    (
                        Label::Cut,
                        Action::Cut,
                        text_selection || !editor && selected,
                    ),
                    (
                        Label::Copy,
                        Action::Copy,
                        text_selection || !editor && elements,
                    ),
                    (
                        Label::Paste,
                        Action::Paste,
                        editor || !self.clipboard.is_empty(),
                    ),
                    (Label::SelectAll, Action::SelectAll, editor || elements),
                    (
                        Label::Delete,
                        Action::Delete,
                        text_selection || !editor && selected,
                    ),
                ] {
                    item(ui, text(label), cmd, enabled, &mut action);
                }
            });
            ui.menu_button(text(Label::View), |ui| {
                for (label, cmd, enabled) in [
                    (Label::ZoomIn, Action::ZoomIn, grid.get() < 20),
                    (Label::ZoomOut, Action::ZoomOut, grid.get() > 1),
                    (Label::ZoomReset, Action::ZoomReset, grid != Grid::DOCUMENT),
                    (Label::ToggleEditor, Action::ToggleEditor, true),
                ] {
                    item(ui, text(label), cmd, enabled, &mut action);
                }
            });
            ui.menu_button(text(Label::Settings), |ui| {
                ui.menu_button(text(Label::Language), |ui| {
                    for (name, language) in [(Label::English, Lang::En), (Label::Korean, Lang::Ko)]
                    {
                        if ui.selectable_label(language == lang, text(name)).clicked() {
                            action = Some(Action::Language(language));
                            ui.close();
                        }
                    }
                });
            });
            ui.menu_button(text(Label::Help), |ui| {
                ui.hyperlink_to(text(Label::Repository), super::REPOSITORY);
                item(ui, text(Label::About), Action::About, true, &mut action);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("diagram zoom")
                    .width(80.0)
                    .selected_text(percent(grid))
                    .show_ui(ui, |ui| {
                        for candidate in (1..=20).filter_map(Grid::new) {
                            ui.selectable_value(&mut grid, candidate, percent(candidate));
                        }
                    });
                ui.label(text(Label::Zoom));
                ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .id(egui::Id::unique("diagram search"))
                        .desired_width(100.0)
                        .hint_text(text(Label::SearchHint)),
                );
                ui.label(text(Label::Search));
            });
        });
        self.search = search;
        if grid != self.docs[self.active].view.grid {
            self.set_zoom(grid);
        }
        if let Some(action) = action {
            self.action(action, ui.ctx());
        }
    }

    pub(in crate::app) fn recent_menu(&self, ui: &mut Ui, action: &mut Option<Action>) {
        ui.add_enabled_ui(!self.settings.recent_files.is_empty(), |ui| {
            ui.menu_button(Label::Recent.text(self.lang), |ui| {
                for (i, file) in self.settings.recent_files.iter().enumerate() {
                    let display = format!("{} {}", (i + 1) % 10, file.display());
                    if item(ui, &display, Action::Recent(file.clone()), true, action) {
                        break;
                    }
                }
            });
        });
    }

    pub(super) fn set_zoom(&mut self, grid: Grid) {
        let pivot = self.canvas_rect.map_or(Point::new(0.0, 0.0), |rect| {
            Point::new(rect.width() / 2.0, rect.height() / 2.0)
        });
        canvas::zoom(&mut self.docs[self.active].view, grid, pivot);
    }

    pub(super) fn action(&mut self, action: Action, ctx: &Context) {
        if self.composing {
            return;
        }
        let doc = &mut self.docs[self.active];
        match action {
            Action::New => self.add_document(String::new(), None),
            Action::Open => self.open_dialog(),
            Action::Recent(path) => self.open_file(&path),
            Action::Save | Action::SaveAs => {
                self.save_file(self.active, matches!(action, Action::SaveAs));
            }
            Action::Export | Action::ExportDialog => self.export_file(None),
            Action::ExportAs(format) => self.export_file(Some(format)),
            Action::Close => self.request_close_tab(self.active, ctx),
            Action::Exit => self.request_close_window(ctx),
            Action::Undo => doc.replay(Direction::Undo),
            Action::Redo => doc.replay(Direction::Redo),
            Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => {
                let grid = doc.view.grid;
                let next = match action {
                    Action::ZoomIn => Grid::new(grid.get() + 1),
                    Action::ZoomOut => Grid::new(grid.get() - 1),
                    _ => Some(Grid::DOCUMENT),
                };
                if let Some(grid) = next {
                    self.set_zoom(grid);
                }
            }
            Action::Language(lang) => {
                self.lang = lang;
                self.settings.lang = lang;
                self.persist();
            }
            Action::About => self.about = true,
            Action::ToggleEditor => {
                self.settings.code_split_position = if self.settings.code_split_position > 0.0 {
                    0.0
                } else {
                    300.0
                };
                self.persist();
            }
            _ => {
                if !self.editor_action(ctx, &action) {
                    self.canvas_action(ctx, &action);
                }
            }
        }
    }
}

fn percent(grid: Grid) -> String {
    format!("{}%", grid.get() * 10)
}
