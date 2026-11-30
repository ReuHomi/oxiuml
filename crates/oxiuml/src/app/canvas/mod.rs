mod actions;
mod paint;
mod scroll;
mod text;

pub(super) use actions::Alignment;
pub(super) use text::InlineEdit;

use eframe::egui::{self, Event, Pos2, Rect, Ui, Vec2};
use oxiuml_diagram::{
    apply::Canvas,
    geom::{Grid, Point, Screen, View},
    interact::{
        self, Cursor, Effect, Gesture, InputEvent, KeyEvent, Modifiers, PointerButton,
        PointerEvent, PointerKind, ResizeDirection,
    },
};
use oxiuml_render::{RenderMeasure, Theme};

use super::{App, document::Document, menus::Action};
use crate::i18n::{Label, Lang};

#[derive(Default)]
pub(super) struct GestureState {
    gesture: Gesture,
    before: Option<Canvas>,
    cursor: Option<Cursor>,
    lasso: Option<oxiuml_diagram::geom::Rect<Screen>>,
    pointer: Option<PointerButton>,
    last: Pos2,
    zoom_remainder: f32,
}

impl App {
    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let bars = scroll::Scrollbars::fit(&self.docs[self.active], ui.available_size());
        let (response, painter) = ui.allocate_painter(bars.size(), egui::Sense::click_and_drag());
        let rect = response.rect;
        self.canvas_rect = Some(rect);
        let lang = self.lang;
        let theme = if ui.visuals().dark_mode {
            Theme::dark()
        } else {
            Theme::light()
        };
        let popup_open =
            egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        if ui.is_enabled() && !self.composing && !popup_open {
            text::start(
                &mut self.docs[self.active],
                &response,
                &theme,
                RenderMeasure::new(&self.fonts),
            );
        }
        let events = ui.input(|i| i.events.clone());
        if ui.is_enabled()
            && self.docs[self.active].inline.is_none()
            && !self.composing
            && !popup_open
        {
            for event in &events {
                self.canvas_event(ui.ctx(), &response, event);
            }
        }
        let mut action = None;
        if ui.is_enabled() && !self.composing && self.docs[self.active].inline.is_none() {
            response.context_menu(|ui| {
                action = self.canvas_context_menu(ui);
            });
        }
        if let Some(action) = action {
            self.action(action, ui.ctx());
        }

        let doc = &mut self.docs[self.active];
        bars.show(
            ui,
            rect,
            &mut doc.view,
            ui.is_enabled() && doc.inline.is_none() && !self.composing && !popup_open,
        );
        painter.rect_filled(rect, 0.0, paint::color(theme.active_canvas));
        if doc.canvas.displayed().elements().is_empty() {
            startup(&painter, rect, &theme, lang);
        } else {
            paint::diagram(
                &painter,
                doc,
                &theme,
                RenderMeasure::new(&self.fonts),
                &self.search.to_lowercase(),
            );
        }
        if let Some(lasso) = doc.gesture.lasso {
            let bounds = Rect::from_min_size(
                rect.min + egui::vec2(lasso.origin.x, lasso.origin.y),
                egui::vec2(lasso.size.width, lasso.size.height),
            );
            let mut points = paint::rect_path(bounds);
            points.push(points[0]);
            paint::dashed(
                &painter,
                &points,
                egui::Stroke::new(1.0, paint::color(theme.foreground)),
                8.0,
                5.0,
            );
        }
        if (response.hovered() || doc.gesture.pointer.is_some())
            && !self.composing
            && !popup_open
            && let Some(cursor) = doc.gesture.cursor
        {
            ui.ctx().set_cursor_icon(cursor_icon(cursor));
        }
        if ui.is_enabled() {
            text::show(doc, ui);
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one exhaustive event translation at the GUI boundary"
    )]
    fn canvas_event(&mut self, ctx: &egui::Context, response: &egui::Response, event: &Event) {
        let rect = response.rect;
        let local = |pos: Pos2| Point::new(pos.x - rect.min.x, pos.y - rect.min.y);
        let modifiers = ctx.input(|i| modifiers(i.modifiers));
        let doc = &mut self.docs[self.active];
        match event {
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: mods,
            } => {
                let Some(button) = pointer_button(*button) else {
                    return;
                };
                if *pressed {
                    if !rect.contains(*pos) || !response.contains_pointer() {
                        return;
                    }
                    if doc.gesture.pointer.is_some() {
                        return;
                    }
                    response.request_focus();
                    self.editor_focused = false;
                    if button != PointerButton::Right {
                        doc.gesture.pointer = Some(button);
                    }
                } else if doc.gesture.pointer != Some(button) {
                    return;
                }
                doc.gesture.last = *pos;
                let kind = if *pressed {
                    PointerKind::Down
                } else {
                    PointerKind::Up
                };
                doc.input(
                    InputEvent::Pointer(PointerEvent {
                        pos: local(*pos),
                        kind,
                        button,
                        modifiers: self::modifiers(*mods),
                    }),
                    rect.size(),
                );
                if !pressed {
                    doc.gesture.pointer = None;
                }
            }
            Event::PointerMoved(pos)
                if doc.gesture.pointer.is_some()
                    || (rect.contains(*pos) && response.contains_pointer()) =>
            {
                doc.gesture.last = *pos;
                doc.input(
                    InputEvent::Pointer(PointerEvent {
                        pos: local(*pos),
                        kind: PointerKind::Move,
                        button: doc.gesture.pointer.unwrap_or(PointerButton::Left),
                        modifiers,
                    }),
                    rect.size(),
                );
            }
            Event::PointerGone if doc.gesture.pointer.is_some() => {
                let button = doc.gesture.pointer.take().unwrap_or(PointerButton::Left);
                doc.input(
                    InputEvent::Pointer(PointerEvent {
                        pos: local(doc.gesture.last),
                        kind: PointerKind::Up,
                        button,
                        modifiers,
                    }),
                    rect.size(),
                );
            }
            Event::MouseWheel {
                unit,
                delta,
                modifiers: mods,
                ..
            } if response.hovered() && doc.gesture.pointer.is_none() => {
                if self::modifiers(*mods).command {
                    let steps = if *unit == egui::MouseWheelUnit::Point {
                        (delta.x + delta.y) / 50.0
                    } else {
                        delta.x + delta.y
                    };
                    doc.gesture.zoom_remainder += steps;
                    let whole = doc.gesture.zoom_remainder.trunc();
                    if whole.abs() >= 1.0 {
                        doc.gesture.zoom_remainder -= whole;
                        let pivot = ctx
                            .pointer_hover_pos()
                            .map_or_else(|| local(rect.center()), local);
                        let grid = stepped(doc.view.grid, whole);
                        zoom(&mut doc.view, grid, pivot);
                    }
                } else {
                    let factor = match unit {
                        egui::MouseWheelUnit::Line => 50.0,
                        egui::MouseWheelUnit::Point => 1.0,
                        egui::MouseWheelUnit::Page => rect.height(),
                    };
                    if mods.shift {
                        doc.view.origin.x += factor * (delta.x + delta.y);
                    } else {
                        doc.view.origin.x += factor * delta.x;
                        doc.view.origin.y += factor * delta.y;
                    }
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers: mods,
                ..
            } if response.has_focus() => {
                if let Some(key) = key_event(*key)
                    && let Some(action) = doc.input(
                        InputEvent::Key(KeyEvent {
                            key,
                            modifiers: self::modifiers(*mods),
                        }),
                        rect.size(),
                    )
                {
                    self.action(action, ctx);
                }
            }
            Event::Copy if response.has_focus() => self.action(Action::Copy, ctx),
            Event::Cut if response.has_focus() => self.action(Action::Cut, ctx),
            Event::Paste(_) if response.has_focus() => self.action(Action::Paste, ctx),
            _ => {}
        }
    }
}

fn startup(painter: &egui::Painter, rect: Rect, theme: &Theme, lang: Lang) {
    let body = [
        Label::Startup1,
        Label::Startup2,
        Label::Startup3,
        Label::Startup4,
        Label::Startup5,
    ]
    .map(|label| label.text(lang))
    .join("\n");
    let galley = painter.layout(
        body,
        egui::FontId::proportional(14.0),
        paint::color(theme.foreground),
        (rect.width() - 30.0).max(15.0),
    );
    painter.galley(
        egui::pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 25.0),
        galley,
        paint::color(theme.foreground),
    );
}

impl Document {
    pub(super) fn input(&mut self, event: InputEvent, size: Vec2) -> Option<Action> {
        let (gesture, effects) = interact::handle(
            std::mem::take(&mut self.gesture.gesture),
            &event,
            &self.canvas.scene(),
            &self.view,
        );
        self.gesture.gesture = gesture;
        let mut action = None;
        for effect in effects {
            match effect {
                Effect::Pan(delta) => {
                    self.view.origin = self.view.origin + delta;
                }
                Effect::Zoom(grid) => {
                    zoom(&mut self.view, grid, Point::new(size.x / 2.0, size.y / 2.0));
                }
                Effect::SetCursor(cursor) => self.gesture.cursor = Some(cursor),
                Effect::SetLasso(rect) => self.gesture.lasso = rect,
                Effect::Shortcut(shortcut) => action = Some(Action::from(shortcut)),
                Effect::Commit { edit } => {
                    if let Some(before) = self.gesture.before.take() {
                        self.commit(&before, &edit);
                    }
                }
                select @ Effect::Select(_) => self.canvas.edit(&select),
                geometry => {
                    if self.gesture.before.is_none() {
                        self.gesture.before = Some(self.canvas.clone());
                    }
                    self.canvas.edit(&geometry);
                }
            }
        }
        action
    }

    pub(super) fn dragging(&self) -> bool {
        self.gesture.pointer.is_some()
    }
}

pub(super) fn zoom(view: &mut View, grid: Grid, pivot: Point<Screen>) {
    if grid == view.grid {
        return;
    }
    let ratio = grid.zoom_factor() / view.grid.zoom_factor();
    view.origin = Point::new(
        pivot.x + (view.origin.x - pivot.x) * ratio,
        pivot.y + (view.origin.y - pivot.y) * ratio,
    );
    view.grid = grid;
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "grid is clamped to integer steps 1–20"
)]
fn stepped(grid: Grid, amount: f32) -> Grid {
    Grid::new((f32::from(grid.get()) + amount).clamp(1.0, 20.0) as u8).unwrap_or(grid)
}

fn modifiers(mods: egui::Modifiers) -> Modifiers {
    Modifiers {
        command: mods.command,
        shift: mods.shift,
    }
}

fn pointer_button(button: egui::PointerButton) -> Option<PointerButton> {
    Some(match button {
        egui::PointerButton::Primary => PointerButton::Left,
        egui::PointerButton::Middle => PointerButton::Middle,
        egui::PointerButton::Secondary => PointerButton::Right,
        _ => return None,
    })
}

fn key_event(key: egui::Key) -> Option<interact::Key> {
    use egui::Key as E;
    use interact::Key as K;
    Some(match key {
        E::ArrowLeft => K::Left,
        E::ArrowRight => K::Right,
        E::ArrowUp => K::Up,
        E::ArrowDown => K::Down,
        E::Backspace | E::Delete => K::Delete,
        E::Plus | E::Equals => K::Plus,
        E::Minus => K::Minus,
        E::A => K::A,
        E::G => K::G,
        E::U => K::U,
        _ => return None, // Cut/Copy/Paste arrive as dedicated events; Undo/Redo are shared with the editor.
    })
}

fn cursor_icon(cursor: Cursor) -> egui::CursorIcon {
    use egui::CursorIcon as E;
    match cursor {
        Cursor::Default => E::Default,
        Cursor::Hand => E::PointingHand,
        Cursor::Cross => E::Crosshair,
        Cursor::Move => E::Move,
        Cursor::Resize(direction) => match direction {
            ResizeDirection::N => E::ResizeNorth,
            ResizeDirection::Ne => E::ResizeNorthEast,
            ResizeDirection::E => E::ResizeEast,
            ResizeDirection::Se => E::ResizeSouthEast,
            ResizeDirection::S => E::ResizeSouth,
            ResizeDirection::Sw => E::ResizeSouthWest,
            ResizeDirection::W => E::ResizeWest,
            ResizeDirection::Nw => E::ResizeNorthWest,
        },
    }
}

pub(super) const fn menu_lang(lang: Lang) -> impl Fn(Label) -> &'static str {
    move |label| label.text(lang)
}
