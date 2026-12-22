use eframe::egui::{self, Pos2, Rect, Ui};
use oxiuml_diagram::{ElementKey, geom::Point, interact::hit_test};
use oxiuml_render::{RenderMeasure, Shape, Theme};
use oxiuml_sync::{EditableText, TextSlot};
use oxiuml_syntax::{Diagram, MemberKind, SourceText};

use super::super::document::{Document, Notice};

pub(in crate::app) struct InlineEdit {
    target: EditableText,
    draft: String,
    rect: Rect,
    start: bool,
}

pub(super) fn start(
    doc: &mut Document,
    response: &egui::Response,
    theme: &Theme,
    measure: RenderMeasure<'_>,
) {
    if doc.inline.is_none()
        && response.double_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        doc.inline = locate(doc, response.rect, pos, theme, measure);
        if doc.inline.is_some() {
            doc.gesture = super::GestureState::default();
        }
    }
}

fn locate(
    doc: &Document,
    canvas: Rect,
    pointer: Pos2,
    theme: &Theme,
    measure: RenderMeasure<'_>,
) -> Option<InlineEdit> {
    let parsed = doc.current_parse()?;
    let point = pointer - canvas.min;
    let scene = doc.canvas.scene();
    let element = hit_test(&scene, &doc.view, Point::new(point.x, point.y))?.element;
    let diagram = parsed.diagram.as_ref().ok()?;
    let display = oxiuml_render::draw(element, theme, &measure);
    let transform = super::paint::Transform::new(canvas.min, doc.view, element);
    let source = SourceText::new(&doc.code);
    let runs = display.shapes().iter().filter_map(|shape| match shape {
        Shape::TextRun {
            pos, text, font, ..
        } => Some((*pos, text, *font)),
        _ => None,
    });
    #[allow(clippy::cast_possible_truncation)] // Renderer geometry becomes egui pixels.
    runs.enumerate().find_map(|(index, (pos, text, font))| {
        let height = (font.size as f32 * transform.zoom).max(6.0);
        let width =
            (measure.metrics().visible_advance(text, font) as f32 * transform.zoom).max(4.0);
        let base = transform.absolute(pos, 0.0);
        let bounds = Rect::from_min_size(
            base - egui::vec2(0.0, height),
            egui::vec2(width, height + 3.0),
        );
        if !bounds.expand(2.0).contains(pointer) {
            return None;
        }
        let (name, slot) = slot(diagram, &element.key, index)?;
        let target = oxiuml_sync::editable_text(&source, parsed, name, slot)?;
        let draft = target.text().to_owned();
        let edit_width = (width + 32.0).max(100.0).min(canvas.width());
        let min = egui::pos2(
            // `clamp` panics if rounding puts the right limit before the left edge.
            bounds
                .min
                .x
                .min(canvas.right() - edit_width)
                .max(canvas.left()),
            bounds.min.y.max(canvas.top()),
        );
        let rect = Rect::from_min_size(min, egui::vec2(edit_width, (height + 8.0).max(24.0)));
        Some(InlineEdit {
            target,
            draft,
            rect,
            start: true,
        })
    })
}

fn slot<'a>(
    diagram: &Diagram,
    key: &'a ElementKey,
    index: usize,
) -> Option<(&'a oxiuml_syntax::NodeName, TextSlot)> {
    match (diagram, key) {
        (Diagram::Class(model), ElementKey::Class(name)) => {
            let c = model.classes.iter().find(|c| &c.name == name)?;
            let index = index.checked_sub(c.annotations.len())?;
            if index == 0 {
                return Some((name, TextSlot::ClassName));
            }
            let (member, _) = [MemberKind::Field, MemberKind::Method]
                .into_iter()
                .flat_map(|kind| {
                    c.members
                        .iter()
                        .enumerate()
                        .filter(move |(_, member)| member.kind == kind)
                })
                .nth(index - 1)?;
            Some((name, TextSlot::Member(member)))
        }
        (Diagram::Sequence(model), ElementKey::Participant(name)) => {
            let participant = model.participants.iter().find(|p| &p.name == name)?;
            (index >= usize::from(participant.kind == oxiuml_syntax::ParticipantKind::Actor))
                .then_some((name, TextSlot::Participant))
        }
        _ => None,
    }
}

pub(super) fn show(doc: &mut Document, ui: &mut Ui) {
    let Some(mut editor) = doc.inline.take() else {
        return;
    };
    let id = egui::Id::unique(("inline canvas edit", doc.id));
    if editor.start {
        let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(editor.draft.chars().count()),
            )));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        ui.memory_mut(|memory| memory.surrender_focus(id));
        return;
    }
    let enter = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let rect = editor.rect;
    let response = ui.put(
        rect,
        egui::TextEdit::singleline(&mut editor.draft)
            .id(id)
            .desired_width(rect.width()),
    );
    if enter || (!editor.start && response.lost_focus()) {
        ui.memory_mut(|memory| memory.surrender_focus(id));
        if editor.draft != editor.target.text() {
            match editor.target.change(&doc.code, &editor.draft) {
                Ok(change) => doc.apply_source_changes(&[change]),
                Err(error) => doc.status = Notice::Writeback(error.into()),
            }
        }
    } else {
        editor.start = false;
        doc.inline = Some(editor);
    }
}
