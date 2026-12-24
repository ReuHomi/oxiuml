//! Native application shell and per-document UI orchestration.

mod canvas;
mod close;
mod dialogs;
mod document;
mod editor;
mod files;
mod fonts;
mod instance;
mod menus;
mod recovery;
mod settings;
mod worker;

use std::{path::PathBuf, time::Instant};

use eframe::egui::{self, Context, Ui, Vec2, ViewportBuilder};
use oxiuml_diagram::Element;
use oxiuml_render::{Fonts, RenderMeasure};

use crate::i18n::{Label, Lang};
use document::{Document, Notice};
use settings::Settings;
use worker::Worker;

const REPOSITORY: &str = "https://github.com/ReuHomi/easy-uml";

pub(crate) fn run(files: &[PathBuf], override_lang: Option<Lang>) -> Result<(), String> {
    let path = Settings::path();
    let files = files
        .iter()
        .map(std::path::absolute)
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    let primary = if let Some(config) = path.as_deref().and_then(std::path::Path::parent) {
        let Some(primary) = instance::launch(config, &files).map_err(|error| error.to_string())?
        else {
            return Ok(());
        };
        Some(primary)
    } else {
        None
    };
    let settings = path
        .as_deref()
        .map_or_else(Settings::default, Settings::load);
    let icon = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let (icon_width, icon_height) = icon.dimensions();
    let icon = egui::IconData {
        rgba: icon.into_raw(),
        width: icon_width,
        height: icon_height,
    };
    let viewport = ViewportBuilder::default()
        .with_icon(std::sync::Arc::new(icon))
        .with_inner_size(settings.program_size)
        .with_position(settings.program_location)
        .with_maximized(settings.start_maximized)
        .with_min_inner_size([460.0, 320.0]);
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let renderer_fonts = Fonts::load().map_err(|err| err.to_string())?;
    eframe::run_native(
        "oxiuml",
        options,
        Box::new(move |cc| {
            Ok(Box::new(App::new(
                &cc.egui_ctx,
                path,
                settings,
                override_lang,
                renderer_fonts,
                &files,
                primary,
            )))
        }),
    )
    .map_err(|err| err.to_string())
}

/// Replace the active tab if it is blank, or add a tab.
fn add_tab(docs: &mut Vec<Document>, active: &mut usize, doc: Document) {
    let current = &docs[*active];
    if current.file.is_none()
        && current.code.trim().is_empty()
        && current.canvas.displayed().elements().is_empty()
    {
        docs[*active] = doc;
    } else {
        docs.push(doc);
        *active = docs.len() - 1;
    }
}

struct App {
    docs: Vec<Document>,
    active: usize,
    settings: Settings,
    settings_path: Option<PathBuf>,
    lang: Lang,
    worker: Option<Worker>,
    fonts: Fonts,
    next_doc_id: u64,
    next_canvas_id: u64,
    clipboard: Vec<Element>,
    about: bool,
    canvas_rect: Option<egui::Rect>,
    search: String,
    editor_focused: bool,
    composing: bool,
    ime_before: Option<String>,
    close: close::State,
    save_conflict: Option<dialogs::SaveConflict>,
    primary: Option<instance::Primary>,
    dropped: Vec<PathBuf>,
    recovery: Option<recovery::Recovery>,
}

impl App {
    fn new(
        ctx: &Context,
        settings_path: Option<PathBuf>,
        settings: Settings,
        lang: Option<Lang>,
        fonts: Fonts,
        files: &[PathBuf],
        primary: Option<instance::Primary>,
    ) -> Self {
        fonts::install(ctx, &fonts);
        ctx.send_viewport_cmd(egui::ViewportCommand::IMEAllowed(true));
        let worker = Worker::start(ctx.clone());
        let lang = lang.unwrap_or(settings.lang);
        let mut app = Self {
            docs: vec![Document::new(0, String::new(), None)],
            active: 0,
            settings,
            settings_path,
            lang,
            fonts,
            next_doc_id: 0,
            next_canvas_id: 0,
            clipboard: Vec::new(),
            worker: None,
            about: false,
            canvas_rect: None,
            search: String::new(),
            editor_focused: false,
            composing: false,
            ime_before: None,
            close: close::State::default(),
            save_conflict: None,
            primary,
            dropped: Vec::new(),
            recovery: None,
        };
        let worker_error = worker.as_ref().err().map(ToString::to_string);
        app.worker = worker.ok();
        for path in files {
            app.open_file(path);
        }
        app.start_recovery();
        if let Some(error) = worker_error {
            app.docs[app.active].status = Notice::Worker(error);
        }
        app
    }

    fn add_document(&mut self, code: String, file: Option<PathBuf>) {
        self.next_doc_id += 1;
        self.docs.push(Document::new(self.next_doc_id, code, file));
        self.active = self.docs.len() - 1;
    }

    fn close_tab(&mut self, index: usize) {
        self.docs.remove(index);
        if self.docs.is_empty() {
            self.add_document(String::new(), None);
        } else if index < self.active {
            self.active -= 1;
        } else {
            self.active = self.active.min(self.docs.len() - 1);
        }
    }

    fn persist(&self) {
        if let Some(path) = &self.settings_path
            && let Err(error) = self.settings.save(path)
        {
            eprintln!("{}: {error}", path.display());
        }
    }

    fn receive_files(&mut self, ctx: &Context) {
        if self.primary.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|drop| drop.path())
                .filter(|path| files::is_mmd(path))
                .map(std::path::Path::to_owned)
                .collect::<Vec<_>>()
        });
        self.dropped.extend(dropped);
        if !self.close.idle()
            || self.composing
            || self.save_conflict.is_some()
            || self.recovery_pending()
        {
            return;
        }
        let incoming: Vec<_> = self
            .primary
            .as_ref()
            .into_iter()
            .flat_map(|primary| primary.incoming.try_iter())
            .collect();
        if !incoming.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        for path in std::mem::take(&mut self.dropped)
            .into_iter()
            .chain(incoming.into_iter().flatten())
        {
            self.open_file(&path);
        }
    }

    fn parse_pipeline(&mut self, ctx: &Context) {
        let Some(worker) = &self.worker else {
            return;
        };
        // A result received mid-drag or during IME preview must not replace the geometry
        // or indexed source involved in that operation.
        if !self.composing
            && !self.docs[self.active].dragging()
            && self.docs[self.active].inline.is_none()
        {
            for result in worker.results.try_iter() {
                if let Some(doc) = self.docs.iter_mut().find(|doc| doc.id == result.id) {
                    doc.accept(result, &RenderMeasure::new(&self.fonts));
                }
            }
        }
        let now = Instant::now();
        for (i, doc) in self.docs.iter_mut().enumerate() {
            if i == self.active && self.composing {
                continue;
            }
            if let Some(request) = doc.request(now) {
                if !worker.send(request) {
                    doc.status = Notice::Worker(String::new());
                }
            } else if let Some(deadline) = doc.deadline() {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let mut select = None;
        let mut close = None;
        egui::ScrollArea::horizontal()
            .id_salt("diagram tabs")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, doc) in self.docs.iter().enumerate() {
                        let tab = ui.selectable_label(i == self.active, doc.title());
                        if tab.clicked() || tab.secondary_clicked() {
                            select = Some(i);
                        }
                        let (rect, button) = ui.allocate_exact_size(
                            Vec2::splat(17.0),
                            egui::Sense::click()
                                .difference(egui::Sense::focusable_noninteractive()),
                        );
                        let color = ui.visuals().text_color();
                        if button.hovered() {
                            ui.painter().rect_stroke(
                                rect,
                                2.0,
                                egui::Stroke::new(1.0, color),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let cross = rect.shrink(5.0);
                        let stroke = egui::Stroke::new(1.1, color);
                        ui.painter()
                            .line_segment([cross.left_top(), cross.right_bottom()], stroke);
                        ui.painter()
                            .line_segment([cross.left_bottom(), cross.right_top()], stroke);
                        if button.on_hover_text(Label::Close.text(self.lang)).clicked() {
                            close = Some(i);
                        }
                    }
                });
            });
        if !self.composing {
            if let Some(i) = select {
                self.active = i;
            }
            if let Some(i) = close {
                self.request_close_tab(i, ui.ctx());
            }
        }
    }

    fn window_bounds(&mut self, ctx: &Context) {
        ctx.input(|input| {
            let info = input.viewport();
            if let Some(maximized) = info.maximized {
                self.settings.start_maximized = maximized;
            }
            if info.maximized == Some(true) || info.minimized == Some(true) {
                return;
            }
            if let Some(inner) = info.inner_rect {
                self.settings.program_size = inner.size().into();
            }
            if let Some(outer) = info.outer_rect {
                self.settings.program_location = [outer.left(), outer.top()];
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        crate::startup::first_frame();
        let ctx = ui.ctx().clone();
        let ime_frame = self.capture_ime(&ctx);
        self.intercept_close(&ctx);
        self.receive_files(&ctx);
        let enabled = !ime_frame
            && self.close.idle()
            && self.save_conflict.is_none()
            && !self.recovery_pending();
        if enabled {
            self.editor_focused = ctx
                .memory(|memory| memory.has_focus(editor::id(self.docs[self.active].id)))
                || self.editor_focused && egui::Popup::is_any_open(&ctx);
            if self.docs[self.active].inline.is_none() {
                self.keyboard(&ctx);
            }
        }
        self.window_bounds(&ctx);
        egui::Panel::top("menus").resizable(false).show(ui, |ui| {
            ui.add_enabled_ui(enabled && self.close.idle(), |ui| self.toolbar(ui));
        });
        if self.settings.code_split_position > 0.0 {
            let max = (ui.available_width() - 180.0).max(1.0);
            let min = 220.0_f32.min(max);
            let width = self.settings.code_split_position.clamp(min, max);
            let output = egui::Panel::left("code panel")
                .resizable(enabled)
                .default_size(width)
                .min_size(min)
                .max_size(max)
                .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(10.0))
                .show(ui, |ui| {
                    ui.add_enabled_ui(self.close.idle(), |ui| self.editor(ui));
                });
            self.settings.code_split_position = output.response.rect.width().clamp(min, max);
        }
        egui::Panel::top("tabs").resizable(false).show(ui, |ui| {
            ui.add_enabled_ui(enabled && self.close.idle(), |ui| self.tabs(ui));
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.add_enabled_ui(self.close.idle(), |ui| self.canvas(ui));
            });
        if self.about {
            egui::Window::new(Label::About.text(self.lang))
                .open(&mut self.about)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.heading(concat!("oxiuml ", env!("CARGO_PKG_VERSION")));
                    ui.label(Label::Credit.text(self.lang));
                    ui.hyperlink_to(Label::Repository.text(self.lang), REPOSITORY);
                    ui.hyperlink_to("UMLet", "https://www.umlet.com/");
                });
        }
        self.close_prompt(&ctx);
        self.save_conflict_prompt(&ctx);
        self.recovery_prompt(&ctx);
        self.update_recovery(&ctx);
        self.parse_pipeline(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
        if let Some(recovery) = self.recovery.take() {
            // macOS can quit without a close request, so the prompts are not always complete.
            recovery.finish(&self.docs, matches!(self.close, close::State::Approved));
        }
    }
}
