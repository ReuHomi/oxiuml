use std::cmp::Reverse;

use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use oxiuml_diagram::{
    Element, ElementKind,
    geom::{Point, View},
    panel::Line,
};
use oxiuml_render::{
    DisplayList, Paint, PathSegment, Point as ShapePoint, Rect as ShapeRect, RenderMeasure, Rgba,
    Shape, Theme,
};

use super::super::{document::Document, fonts};

pub(super) fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub(super) fn rect_path(bounds: Rect) -> Vec<Pos2> {
    vec![
        bounds.left_top(),
        bounds.right_top(),
        bounds.right_bottom(),
        bounds.left_bottom(),
    ]
}

pub(super) fn diagram(
    painter: &Painter,
    doc: &Document,
    theme: &Theme,
    measure: RenderMeasure<'_>,
    search: &str,
) {
    let mut elements: Vec<_> = doc
        .canvas
        .displayed()
        .elements()
        .iter()
        .enumerate()
        .collect();
    elements.sort_by_key(|(index, e)| (e.panel.layer, Reverse(*index)));
    let dark = theme.active_canvas != Theme::light().active_canvas;
    let selected_ink = if dark {
        Color32::from_rgb(150, 150, 255)
    } else {
        Color32::BLUE
    };
    for (_, element) in elements {
        let transform = Transform::new(painter.clip_rect().min, doc.view, element);
        let bounds = transform.bounds;
        if !painter.clip_rect().intersects(bounds) {
            continue;
        }
        let selected = doc.canvas.selection.keys.contains(&element.key);
        let list = oxiuml_render::draw(element, theme, &measure);
        let element_painter = painter.with_clip_rect(bounds);
        display(
            &element_painter,
            &transform,
            &list,
            selected.then_some(selected_ink),
        );
        if selected {
            selection(painter, &transform, element, selected_ink);
        }
        if !search.is_empty()
            && element.panel.lines.iter().any(|line| match line {
                Line::Text { text, .. } => text.to_lowercase().contains(search),
                Line::Separator(_) => false,
            })
        {
            painter.rect_stroke(
                bounds,
                0.0,
                Stroke::new(2.0, Color32::from_rgb(230, 145, 0)),
                StrokeKind::Inside,
            );
        }
    }
}

pub(super) struct Transform {
    bounds: Rect,
    doc_origin: ShapePoint,
    pub(super) zoom: f32,
}

impl Transform {
    pub(super) fn new(viewport: Pos2, view: View, element: &Element) -> Self {
        let bounds = element.bounds;
        let at = view.to_screen(bounds.origin);
        let extent =
            view.to_screen(Point::new(bounds.size.width, bounds.size.height)) - view.origin;
        Self {
            bounds: Rect::from_min_size(
                viewport + egui::vec2(at.x, at.y),
                egui::vec2(extent.x, extent.y),
            ),
            doc_origin: ShapePoint::new(f64::from(bounds.origin.x), f64::from(bounds.origin.y)),
            zoom: view.grid.zoom_factor(),
        }
    }

    pub(super) fn absolute(&self, p: ShapePoint, offset: f32) -> Pos2 {
        self.local(p.x - self.doc_origin.x, p.y - self.doc_origin.y, offset)
    }

    fn local(&self, x: f64, y: f64, offset: f32) -> Pos2 {
        self.bounds.min + egui::vec2(num(x) * self.zoom + offset, num(y) * self.zoom + offset)
    }

    fn path(&self, p: ShapePoint) -> Pos2 {
        self.absolute(p, 0.5)
            .min(self.bounds.max - Vec2::splat(1.0))
    }

    fn rect(&self, r: ShapeRect) -> Rect {
        let min = self.absolute(ShapePoint::new(r.x, r.y), 0.5);
        let max = min + egui::vec2(num(r.width) * self.zoom, num(r.height) * self.zoom);
        Rect::from_min_max(min, max.min(self.bounds.max - Vec2::splat(1.0)).max(min))
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "egui painter uses f32 viewport geometry"
)]
fn num(value: f64) -> f32 {
    value as f32
}

fn display(painter: &Painter, t: &Transform, list: &DisplayList, selected: Option<Color32>) {
    for shape in list.shapes() {
        match shape {
            Shape::Rect { rect, paint } => {
                shape_path(painter, rect_path(t.rect(*rect)), true, paint, selected);
            }
            Shape::Ellipse { rect, paint } => shape_path(
                painter,
                arc(t.rect(*rect), 0.0, 360.0),
                true,
                paint,
                selected,
            ),
            Shape::Arc {
                rect,
                start_angle,
                sweep_angle,
                paint,
            } => {
                shape_path(
                    painter,
                    arc(t.rect(*rect), *start_angle, *sweep_angle),
                    false,
                    paint,
                    selected,
                );
            }
            Shape::Path {
                segments,
                closed,
                paint,
            } => path_segments(painter, t, segments, *closed, paint, selected),
            Shape::TextRun {
                pos,
                text,
                font,
                color: ink,
            } => {
                let size = num(font.size) * t.zoom;
                if size <= 0.0 {
                    continue;
                }
                let ink = selected.unwrap_or_else(|| color(*ink));
                let font = FontId::new(size, fonts::family(font.bold, font.italic));
                let galley = painter.layout_no_wrap(text.clone(), font, ink);
                if let Some(row) = galley.rows.first()
                    && let Some(glyph) = row.glyphs.first()
                {
                    let mut at = t.absolute(*pos, 0.0);
                    at.y -= row.pos.y + glyph.pos.y;
                    painter.galley(at, galley, ink);
                }
            }
        }
    }
}

fn arc(rect: Rect, start: f64, sweep: f64) -> Vec<Pos2> {
    (0..=32)
        .map(|i| {
            let angle = num((start + sweep * f64::from(i) / 32.0).to_radians());
            let (sin, cos) = angle.sin_cos();
            rect.center() + egui::vec2(cos * rect.width() / 2.0, sin * rect.height() / 2.0)
        })
        .collect()
}

fn path_segments(
    painter: &Painter,
    t: &Transform,
    segments: &[PathSegment],
    closed: bool,
    paint: &Paint,
    selected: Option<Color32>,
) {
    let mut points = Vec::new();
    for &segment in segments {
        match segment {
            PathSegment::MoveTo(p) => {
                shape_path(painter, std::mem::take(&mut points), false, paint, selected);
                points.push(t.path(p));
            }
            PathSegment::LineTo(p) => points.push(t.path(p)),
            PathSegment::QuadTo { control, to } => {
                if let Some(&from) = points.last() {
                    let control = t.path(control);
                    let to = t.path(to);
                    points.extend((1_u8..=16).map(|i| {
                        let f = f32::from(i) / 16.0;
                        from.lerp(control, f).lerp(control.lerp(to, f), f)
                    }));
                }
            }
            PathSegment::CubicTo {
                control1,
                control2,
                to,
            } => {
                if let Some(&from) = points.last() {
                    let [c1, c2, to] = [t.path(control1), t.path(control2), t.path(to)];
                    points.extend((1_u8..=16).map(|i| {
                        let f = f32::from(i) / 16.0;
                        let mid = c1.lerp(c2, f);
                        from.lerp(c1, f)
                            .lerp(mid, f)
                            .lerp(mid.lerp(c2.lerp(to, f), f), f)
                    }));
                }
            }
        }
    }
    shape_path(painter, points, closed, paint, selected);
}

fn shape_path(
    painter: &Painter,
    mut path: Vec<Pos2>,
    closed: bool,
    paint: &Paint,
    selected: Option<Color32>,
) {
    if path.len() < 2 {
        return;
    }
    let fill = paint.fill.filter(|c| c.a > 0).map(color);
    let stroke = paint.stroke.as_ref().filter(|s| s.width > 0.0);
    if closed && path.first() == path.last() {
        path.pop();
    }
    if closed
        && path.len() >= 3
        && let Some(fill) = fill
    {
        painter.add(egui::Shape::convex_polygon(
            path.clone(),
            fill,
            Stroke::NONE,
        ));
    }
    let Some(style) = stroke else {
        return;
    };
    let stroke = Stroke::new(
        num(style.width),
        selected.unwrap_or_else(|| color(style.color)),
    );
    if let Some(dash) = &style.dash
        && let [on, off] = dash.intervals.as_slice()
    {
        if closed {
            path.push(path[0]);
        }
        dashed(painter, &path, stroke, num(*on), num(*off));
    } else if closed {
        painter.add(egui::Shape::closed_line(path, stroke));
    } else {
        if path.len() == 2 && style.cap == oxiuml_render::LineCap::Square {
            let pad = (path[1] - path[0]).normalized() * (stroke.width / 2.0);
            path[0] -= pad;
            path[1] += pad;
        }
        painter.add(egui::Shape::line(path, stroke));
    }
}

pub(super) fn dashed(painter: &Painter, points: &[Pos2], stroke: Stroke, length: f32, gap: f32) {
    // Bounds can originate in user-written directives. Clip large paths before allocating dash segments.
    if points
        .iter()
        .zip(points.iter().skip(1))
        .any(|(a, b)| a.distance(*b) > 60_000.0)
    {
        return;
    }
    painter.extend(egui::Shape::dashed_line(points, stroke, length, gap));
}

fn selection(painter: &Painter, t: &Transform, element: &Element, ink: Color32) {
    let fill = Color32::from_rgba_unmultiplied(0, 0, 255, 20);
    let stroke = Stroke::new(1.0, ink);
    if element.kind == ElementKind::Relation {
        let points: Vec<_> = element
            .points
            .iter()
            .map(|p| t.local(p.x, p.y, 0.5))
            .collect();
        for &point in &points {
            painter.circle(point, 10.0 * t.zoom, fill, stroke);
        }
        if let Some(midpoint) = path_midpoint(&points) {
            painter.rect(
                Rect::from_center_size(midpoint, Vec2::splat(12.0 * t.zoom)),
                0.0,
                fill,
                stroke,
                StrokeKind::Middle,
            );
        }
    } else {
        let bounds = t.bounds.shrink(0.5);
        painter.rect(bounds, 0.0, fill, stroke, StrokeKind::Middle);
        let mut points = rect_path(bounds);
        points.push(points[0]);
        dashed(
            painter,
            &points,
            Stroke::new(1.0, Color32::from_rgb(100, 180, 255)),
            8.0,
            5.0,
        );
    }
}

fn path_midpoint(points: &[Pos2]) -> Option<Pos2> {
    let mut at: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>() / 2.0;
    for segment in points.windows(2) {
        let length = segment[0].distance(segment[1]);
        if 0.0 < length && at <= length {
            return Some(segment[0].lerp(segment[1], at / length));
        }
        at -= length;
    }
    points.first().copied()
}
