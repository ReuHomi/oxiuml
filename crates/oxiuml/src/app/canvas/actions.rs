use eframe::egui::{Context, Ui};
use oxiuml_diagram::{
    ElementKey,
    apply::EditAspect,
    commit::persistable,
    geom::{Point, Vector},
    interact::{Commit, Effect, Selection},
    panel::{Color, FontSize, GroupName, UmletColor},
};

use super::super::{
    App,
    menus::{Action, item},
};
use crate::i18n::Label;

#[derive(Clone, Copy)]
pub(in crate::app) enum Alignment {
    Left,
    Right,
    Top,
    Bottom,
}

impl App {
    #[allow(
        clippy::too_many_lines,
        reason = "keep menu items in specification order"
    )]
    pub(in crate::app) fn canvas_context_menu(&self, ui: &mut Ui) -> Option<Action> {
        let doc = &self.docs[self.active];
        let lang = self.lang;
        let keys = &doc.canvas.selection.keys;
        let label = super::menu_lang(lang);
        let mut action = None;
        if keys.is_empty() {
            for (name, command, enabled) in [
                (Label::Paste, Action::Paste, !self.clipboard.is_empty()),
                (Label::New, Action::New, true),
                (Label::Open, Action::Open, true),
                (Label::Close, Action::Close, true),
                (
                    Label::Export,
                    Action::Export,
                    !doc.canvas.displayed().elements().is_empty(),
                ),
            ] {
                if item(ui, label(name), command, enabled, &mut action) {
                    return action;
                }
            }
            self.recent_menu(ui, &mut action);
            return action;
        }
        let has_group = doc
            .canvas
            .selection
            .dominant
            .as_ref()
            .and_then(|key| doc.canvas.displayed().get(key))
            .is_some_and(|e| e.panel.group.is_some());
        for (name, command, enabled) in [
            (Label::Delete, Action::Delete, true),
            (Label::Copy, Action::Copy, true),
            (Label::Cut, Action::Cut, true),
            (Label::Group, Action::Group, keys.len() >= 2),
            (Label::Ungroup, Action::Ungroup, has_group),
        ] {
            if item(ui, label(name), command, enabled, &mut action) {
                return action;
            }
        }
        for (name, foreground, aspect) in [
            (Label::Foreground, true, EditAspect::Stroke),
            (Label::Background, false, EditAspect::Fill),
        ] {
            ui.add_enabled_ui(keys.iter().any(|key| persistable(key, aspect)), |ui| {
                ui.menu_button(label(name), |ui| {
                    item(
                        ui,
                        label(Label::Default),
                        Action::Color(foreground, None),
                        true,
                        &mut action,
                    );
                    for color in [
                        UmletColor::Red,
                        UmletColor::Green,
                        UmletColor::Blue,
                        UmletColor::Yellow,
                        UmletColor::Magenta,
                        UmletColor::White,
                        UmletColor::Black,
                        UmletColor::Orange,
                        UmletColor::Cyan,
                        UmletColor::DarkGray,
                        UmletColor::Gray,
                        UmletColor::LightGray,
                        UmletColor::Pink,
                    ] {
                        if item(
                            ui,
                            color.name(),
                            Action::Color(foreground, Some(Color::Named(color))),
                            true,
                            &mut action,
                        ) {
                            break;
                        }
                    }
                })
            });
        }
        ui.add_enabled_ui(keys.len() >= 2, |ui| {
            ui.menu_button(label(Label::Align), |ui| {
                for (name, alignment) in [
                    (Label::Left, Alignment::Left),
                    (Label::Right, Alignment::Right),
                    (Label::Top, Alignment::Top),
                    (Label::Bottom, Alignment::Bottom),
                ] {
                    item(ui, label(name), Action::Align(alignment), true, &mut action);
                }
            });
        });
        ui.menu_button(label(Label::Layer), |ui| {
            item(
                ui,
                label(Label::ToBack),
                Action::Layer(-1),
                true,
                &mut action,
            );
            item(
                ui,
                label(Label::ToFront),
                Action::Layer(1),
                true,
                &mut action,
            );
        });
        ui.add_enabled_ui(
            keys.iter().any(|key| persistable(key, EditAspect::Font)),
            |ui| {
                ui.menu_button(label(Label::FontSize), |ui| {
                    for size in [10, 12, 14, 16, 18, 20, 24, 28, 32] {
                        let text = if size == 14 {
                            label(Label::DefaultSize).into()
                        } else {
                            size.to_string()
                        };
                        item(ui, &text, Action::Font(size), true, &mut action);
                    }
                })
            },
        );
        let reset = doc.current_directives().is_some_and(|d| {
            keys.iter()
                .any(|key| matches!(key, ElementKey::Relation(id) if d.route.contains_key(id)))
        });
        item(
            ui,
            label(Label::ResetRoute),
            Action::ResetRoute,
            reset,
            &mut action,
        );
        action
    }

    #[allow(
        clippy::too_many_lines,
        reason = "dispatch one canvas transaction at a time"
    )]
    pub(in crate::app) fn canvas_action(&mut self, ctx: &Context, action: &Action) {
        let doc = &mut self.docs[self.active];
        let keys = doc.canvas.selection.keys.clone();
        match action {
            Action::Copy | Action::Cut => {
                if matches!(action, Action::Cut) && keys.is_empty() {
                    return;
                }
                self.clipboard = doc
                    .canvas
                    .displayed()
                    .elements()
                    .iter()
                    .filter(|e| keys.is_empty() || keys.contains(&e.key))
                    .cloned()
                    .collect();
                let text = self
                    .clipboard
                    .iter()
                    .flat_map(|e| &e.panel.lines)
                    .filter_map(|line| {
                        if let oxiuml_diagram::panel::Line::Text { text, .. } = line {
                            Some(text.as_str())
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                if !text.is_empty() {
                    ctx.copy_text(text);
                }
                if matches!(action, Action::Cut) {
                    self.canvas_action(ctx, &Action::Delete);
                }
            }
            Action::Paste if !self.clipboard.is_empty() => {
                let before = doc.canvas.clone();
                let min_x = self
                    .clipboard
                    .iter()
                    .map(|e| e.bounds.origin.x)
                    .min()
                    .unwrap_or_default();
                let min_y = self
                    .clipboard
                    .iter()
                    .map(|e| e.bounds.origin.y)
                    .min()
                    .unwrap_or_default();
                let onscreen = doc.view.to_doc(Point::new(20.0, 20.0));
                let left = min_x.saturating_add(20).max(onscreen.x);
                let top = min_y.saturating_add(20).max(onscreen.y);
                let delta =
                    Point::<oxiuml_diagram::geom::Doc>::new(left, top) - Point::new(min_x, min_y);
                let mut keys = Vec::new();
                for mut element in self.clipboard.clone() {
                    self.next_canvas_id += 1;
                    element.key = ElementKey::Manual(self.next_canvas_id);
                    // Copies must not share groups with the original elements.
                    element.panel.group = None;
                    element.bounds.origin = element.bounds.origin + delta;
                    keys.push(element.key.clone());
                    doc.canvas.insert(element);
                }
                doc.canvas.selection = Selection {
                    dominant: keys.last().cloned(),
                    keys,
                };
                doc.commit(&before, &Commit::default());
            }
            Action::Delete => {
                let before = doc.canvas.clone();
                for key in &keys {
                    doc.canvas.remove(key);
                }
                doc.commit(&before, &Commit::default());
            }
            Action::SelectAll => {
                doc.canvas.selection.keys = doc
                    .canvas
                    .displayed()
                    .elements()
                    .iter()
                    .map(|e| e.key.clone())
                    .collect();
            }
            Action::ResetRoute => doc.reset_routes(),
            Action::Align(alignment) => {
                let before = doc.canvas.clone();
                let Some(anchor) = doc
                    .canvas
                    .selection
                    .dominant
                    .as_ref()
                    .or_else(|| keys.first())
                    .and_then(|key| doc.canvas.displayed().get(key))
                    .map(|e| e.bounds)
                else {
                    return;
                };
                for key in keys {
                    let Some(bounds) = doc.canvas.displayed().get(&key).map(|e| e.bounds) else {
                        continue;
                    };
                    let delta = match alignment {
                        Alignment::Left => {
                            Vector::new(anchor.origin.x.saturating_sub(bounds.origin.x), 0)
                        }
                        Alignment::Right => Vector::new(
                            anchor
                                .origin
                                .x
                                .saturating_add(anchor.size.width)
                                .saturating_sub(bounds.origin.x.saturating_add(bounds.size.width)),
                            0,
                        ),
                        Alignment::Top => {
                            Vector::new(0, anchor.origin.y.saturating_sub(bounds.origin.y))
                        }
                        Alignment::Bottom => Vector::new(
                            0,
                            anchor
                                .origin
                                .y
                                .saturating_add(anchor.size.height)
                                .saturating_sub(bounds.origin.y.saturating_add(bounds.size.height)),
                        ),
                    };
                    doc.canvas.edit(&Effect::MoveElements {
                        keys: vec![key],
                        delta,
                    });
                }
                doc.commit(&before, &Commit::default());
            }
            Action::Group
            | Action::Ungroup
            | Action::Color(..)
            | Action::Font(_)
            | Action::Layer(_) => {
                if keys.is_empty() || (matches!(action, Action::Group) && keys.len() < 2) {
                    return;
                }
                let group = if matches!(action, Action::Group) {
                    self.next_canvas_id += 1;
                    GroupName::new(format!("oxiuml-{}", self.next_canvas_id))
                } else {
                    None
                };
                let before = doc.canvas.clone();
                for key in keys {
                    if let Some(mut element) = doc.canvas.displayed().get(&key).cloned() {
                        match action {
                            Action::Group | Action::Ungroup => {
                                element.panel.group.clone_from(&group);
                            }
                            Action::Color(true, color) => element.panel.fg = *color,
                            Action::Color(false, color) => element.panel.bg = *color,
                            Action::Font(size) => {
                                element.panel.font_size = (*size != 14)
                                    .then(|| FontSize::new(f64::from(*size)))
                                    .flatten();
                            }
                            Action::Layer(delta) => {
                                element.panel.layer = element.panel.layer.saturating_add(*delta);
                            }
                            _ => unreachable!(),
                        }
                        doc.canvas.insert(element);
                    }
                }
                doc.commit(&before, &Commit::default());
            }
            _ => {}
        }
    }
}
