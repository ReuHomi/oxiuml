use eframe::egui::{self, Pos2, Rect, Ui, Vec2};
use oxiuml_diagram::geom::{Point, View};

use super::super::document::Document;

const BAR: f32 = 12.0;

pub(super) struct Scrollbars {
    canvas: Vec2,
    extent: Rect,
    horizontal: bool,
    vertical: bool,
}

impl Scrollbars {
    pub fn fit(doc: &Document, available: Vec2) -> Self {
        let mut extent = Rect::from_min_max(Pos2::ZERO, Pos2::ZERO);
        let view = View {
            origin: Point::new(0.0, 0.0),
            ..doc.view
        };
        for e in doc.canvas.displayed().elements() {
            let origin = view.to_screen(e.bounds.origin);
            let size = view.to_screen(Point::new(e.bounds.size.width, e.bounds.size.height));
            extent = extent.union(
                Rect::from_min_size(egui::pos2(origin.x, origin.y), egui::vec2(size.x, size.y))
                    .expand(10.0),
            );
        }
        let offset = egui::vec2(-doc.view.origin.x, -doc.view.origin.y);
        let mut canvas = available;
        let mut horizontal = false;
        let mut vertical = false;
        if !doc.canvas.displayed().elements().is_empty() {
            for _ in 0..2 {
                horizontal =
                    extent.min.x < offset.x - 0.5 || extent.max.x > offset.x + canvas.x + 0.5;
                vertical =
                    extent.min.y < offset.y - 0.5 || extent.max.y > offset.y + canvas.y + 0.5;
                canvas.x = (available.x - if vertical { BAR } else { 0.0 }).max(1.0);
                canvas.y = (available.y - if horizontal { BAR } else { 0.0 }).max(1.0);
            }
        }
        Self {
            canvas,
            extent,
            horizontal,
            vertical,
        }
    }

    pub fn size(&self) -> Vec2 {
        self.canvas
    }

    pub fn show(&self, ui: &Ui, rect: Rect, view: &mut View, enabled: bool) {
        if self.horizontal {
            let track = Rect::from_min_size(rect.left_bottom(), egui::vec2(rect.width(), BAR));
            bar(
                ui,
                track,
                [self.extent.min.x, self.extent.max.x],
                &mut view.origin.x,
                true,
                enabled,
            );
        }
        if self.vertical {
            let track = Rect::from_min_size(rect.right_top(), egui::vec2(BAR, rect.height()));
            bar(
                ui,
                track,
                [self.extent.min.y, self.extent.max.y],
                &mut view.origin.y,
                false,
                enabled,
            );
        }
    }
}

fn bar(
    ui: &Ui,
    track: Rect,
    [start, end]: [f32; 2],
    origin: &mut f32,
    along_x: bool,
    enabled: bool,
) {
    let axis = |p: Pos2| if along_x { p.x } else { p.y };
    let viewport = axis(track.max) - axis(track.min);
    let offset = -*origin;
    let min = start.min(offset).min(0.0);
    let max = (end - viewport).max(offset).max(0.0);
    let range = max - min;
    if range < 0.5 {
        return;
    }
    let length = (viewport * viewport / (range + viewport)).clamp(10.0_f32.min(viewport), viewport);
    let travel = (viewport - length).max(0.0);
    let start_at = (offset - min) / range * travel;
    let response = ui.interact(
        track,
        ui.make_persistent_id(("diagram scrollbar", along_x)),
        if enabled {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        },
    );
    if travel > 0.0
        && let Some(at) = response.interact_pointer_pos()
    {
        if response.dragged() {
            let delta = response.drag_delta();
            *origin = -(offset + if along_x { delta.x } else { delta.y } / travel * range)
                .clamp(min, max);
        } else if response.clicked() {
            *origin = -(min + (axis(at) - axis(track.min) - length / 2.0) / travel * range)
                .clamp(min, max);
        }
    }
    let style = ui.style().interact(&response);
    ui.painter()
        .rect_filled(track, 0.0, ui.visuals().extreme_bg_color);
    let thumb = if along_x {
        Rect::from_min_size(
            track.min + egui::vec2(start_at, 0.0),
            egui::vec2(length, BAR),
        )
    } else {
        Rect::from_min_size(
            track.min + egui::vec2(0.0, start_at),
            egui::vec2(BAR, length),
        )
    };
    ui.painter()
        .rect_filled(thumb.shrink(2.0), 3.0, style.bg_stroke.color);
}
