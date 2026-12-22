//! Relation polylines, end marks, multiplicities, and central labels.

use oxiuml_diagram::{
    Element,
    measure::{FontSpec as DiagramFontSpec, TextMeasure},
    panel::{ArrowEnd, Line},
};

use crate::{DisplayList, Paint, PathSegment, Point, RenderMeasure, Shape};

use super::{
    Theme,
    arrows::{self, Mark, Vector},
    common::{TextPlacement, background, diagram_font, font_size, push_segment, push_text, stroke},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Direction {
    Right,
    Down,
    Left,
    Up,
}

pub(super) fn draw(element: &Element, theme: &Theme, measure: RenderMeasure<'_>) -> DisplayList {
    let points = normalized_points(element);
    let mut output = DisplayList::new();
    if points.is_empty() {
        return output;
    }
    let panel = &element.panel;
    let line = stroke(theme, panel, panel.line);
    let closed = points.len() > 2 && same_point(points[0], *points.last().unwrap_or(&points[0]));
    if closed {
        output.push(Shape::Path {
            segments: points
                .iter()
                .copied()
                .enumerate()
                .map(|(index, point)| {
                    if index == 0 {
                        PathSegment::MoveTo(point)
                    } else {
                        PathSegment::LineTo(point)
                    }
                })
                .collect(),
            closed: true,
            paint: Paint {
                stroke: None,
                fill: Some(background(theme, panel)),
            },
        });
    }

    let segment_count = points.len().saturating_sub(1);
    if segment_count > 0 {
        for index in 0..segment_count {
            let original_start = points[index];
            let original_end = points[index + 1];
            let direction = vector(original_start, original_end);
            if direction.length() == 0.0 {
                continue;
            }
            let is_single_segment = segment_count == 1;
            let start = if index == 0 && panel.start != ArrowEnd::None {
                arrows::shorten(original_start, direction.unit(), 1.0)
            } else {
                original_start
            };
            let end = if index + 1 == segment_count
                && panel.end != ArrowEnd::None
                && !(is_single_segment && panel.start != ArrowEnd::None)
            {
                arrows::shorten(original_end, direction.unit().opposite(), 1.0)
            } else {
                original_end
            };
            push_segment(&mut output, start, end, line.clone());
        }

        let first_angle = angle_of_segment(points[0], points[1]);
        arrows::push_mark(
            &mut output,
            Mark {
                endpoint: points[0],
                other: points[1],
                segment_angle: first_angle,
                start: true,
                kind: panel.start,
            },
            theme,
            panel,
        );
        if segment_count > 1 || panel.end != ArrowEnd::None {
            let last_angle = angle_of_segment(points[segment_count - 1], points[segment_count]);
            arrows::push_mark(
                &mut output,
                Mark {
                    endpoint: points[segment_count],
                    other: points[segment_count - 1],
                    segment_angle: last_angle,
                    start: false,
                    kind: panel.end,
                },
                theme,
                panel,
            );
        }
    }
    draw_end_text(element, &points, theme, measure, &mut output);
    draw_center_text(element, &points, theme, measure, &mut output);
    output
}

/// Convert local points to absolute points after shifting the component origin
/// by the minimum negative coordinate. This is the render-time bounds
/// normalization; the resulting absolute positions remain unchanged.
fn normalized_points(element: &Element) -> Vec<Point> {
    if element.points.is_empty() {
        return Vec::new();
    }
    let (min_x, min_y) = element
        .points
        .iter()
        .fold((0.0_f64, 0.0_f64), |min, point| {
            (min.0.min(point.x), min.1.min(point.y))
        });
    let origin = element.bounds.origin;
    let origin_x = f64::from(origin.x) + min_x;
    let origin_y = f64::from(origin.y) + min_y;
    element
        .points
        .iter()
        .map(|point| Point::new(origin_x + (point.x - min_x), origin_y + (point.y - min_y)))
        .collect()
}

fn draw_end_text(
    element: &Element,
    points: &[Point],
    theme: &Theme,
    measure: RenderMeasure<'_>,
    output: &mut DisplayList,
) {
    let panel = &element.panel;
    let size = font_size(panel);
    let ink_height = measure.render_ink_height(DiagramFontSpec {
        size,
        bold: false,
        italic: false,
    });
    let Some(first) = points.get(1).copied() else {
        return;
    };
    let last = *points.last().unwrap_or(&first);
    let penultimate = points
        .get(points.len().saturating_sub(2))
        .copied()
        .unwrap_or(first);
    for (value, endpoint, other) in [
        (panel.m1.as_deref(), points[0], first),
        (panel.m2.as_deref(), last, penultimate),
    ] {
        let Some(value) = value else {
            continue;
        };
        let inward = arrows::unit_toward(endpoint, other);
        let q = Point::new(endpoint.x + inward.x * 15.0, endpoint.y + inward.y * 15.0);
        let direction = direction(inward.opposite());
        let lines: Vec<_> = value.split('\n').collect();
        let line_count = index_as_f64(lines.len());
        for (index, text) in lines.iter().enumerate() {
            let line_index = index_as_f64(index);
            let width = measure.visible_advance(text, diagram_font(size, false, false));
            let (x, baseline) = match direction {
                Direction::Right => (
                    (q.x - width - 5.0).trunc(),
                    q.y + (line_index + 1.0) * ink_height + 1.0,
                ),
                Direction::Left | Direction::Up => (
                    (q.x + 4.0).trunc(),
                    q.y + (line_index + 1.0) * ink_height + 1.0,
                ),
                Direction::Down => (
                    (q.x + 4.0).trunc(),
                    q.y + (line_index + 1.0 - line_count) * ink_height - 1.0,
                ),
            };
            push_text(
                output,
                panel,
                theme,
                TextPlacement {
                    text,
                    x,
                    baseline,
                    bold: false,
                    italic: false,
                    underline: false,
                    width,
                },
            );
        }
    }
}

fn draw_center_text(
    element: &Element,
    points: &[Point],
    theme: &Theme,
    measure: RenderMeasure<'_>,
    output: &mut DisplayList,
) {
    let lines: Vec<_> = element
        .panel
        .lines
        .iter()
        .filter_map(|line| match line {
            Line::Text { text, format } => Some((text.as_str(), *format)),
            Line::Separator(_) => None,
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    let size = font_size(&element.panel);
    let ink_height = measure.render_ink_height(DiagramFontSpec {
        size,
        bold: false,
        italic: false,
    });
    let line_step = ink_height + 3.0;
    let line_count = index_as_f64(lines.len());
    let (center, central_segment) = path_center(points);
    let horizontal = central_segment
        .is_none_or(|(start, end)| (end.x - start.x).abs() >= (end.y - start.y).abs());
    for (index, (text, format)) in lines.iter().enumerate() {
        let line_index = index_as_f64(index);
        let font = diagram_font(size, format.bold, format.italic);
        let width = measure.visible_advance(text, font);
        let (x, baseline) = if horizontal {
            (
                (center.x - width / 2.0).trunc(),
                center.y + line_index * line_step - 4.0,
            )
        } else {
            (
                (center.x + 4.0).trunc(),
                center.y + line_index * line_step - line_count * line_step / 2.0 + line_step,
            )
        };
        push_text(
            output,
            &element.panel,
            theme,
            TextPlacement {
                text,
                x,
                baseline,
                bold: format.bold,
                italic: format.italic,
                underline: format.underline,
                width,
            },
        );
    }
}

fn path_center(points: &[Point]) -> (Point, Option<(Point, Point)>) {
    let Some(first) = points.first().copied() else {
        return (Point::default(), None);
    };
    let total: f64 = points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum();
    if total == 0.0 {
        return (first, points.get(1).copied().map(|end| (first, end)));
    }
    let half = total / 2.0;
    let mut traversed = 0.0;
    let mut center = first;
    for pair in points.windows(2) {
        let length = distance(pair[0], pair[1]);
        if traversed + length >= half {
            let fraction = (half - traversed) / length;
            center = Point::new(
                pair[0].x + (pair[1].x - pair[0].x) * fraction,
                pair[0].y + (pair[1].y - pair[0].y) * fraction,
            );
            break;
        }
        traversed += length;
    }
    let segment = points
        .windows(2)
        .find(|pair| distance_to_segment(center, pair[0], pair[1]) < 5.0);
    (center, segment.map(|pair| (pair[0], pair[1])))
}

fn distance_to_segment(point: Point, start: Point, end: Point) -> f64 {
    let delta = vector(start, end);
    let length_squared = delta.x * delta.x + delta.y * delta.y;
    if length_squared == 0.0 {
        return distance(point, start);
    }
    let projection = (((point.x - start.x) * delta.x + (point.y - start.y) * delta.y)
        / length_squared)
        .clamp(0.0, 1.0);
    distance(
        point,
        Point::new(
            start.x + projection * delta.x,
            start.y + projection * delta.y,
        ),
    )
}

fn direction(vector: Vector) -> Direction {
    let angle = vector.y.atan2(vector.x).to_degrees().rem_euclid(360.0);
    if !(45.0..=315.0).contains(&angle) {
        Direction::Right
    } else if angle < 135.0 {
        Direction::Down
    } else if angle < 225.0 {
        Direction::Left
    } else {
        Direction::Up
    }
}

fn angle_of_segment(start: Point, end: Point) -> f64 {
    let length = distance(start, end);
    if length == 0.0 {
        return 0.0;
    }
    let angle = ((start.x - end.x) / length).acos().to_degrees();
    if start.y < end.y {
        360.0 - angle
    } else {
        angle
    }
}

fn vector(start: Point, end: Point) -> Vector {
    Vector {
        x: end.x - start.x,
        y: end.y - start.y,
    }
}

fn distance(start: Point, end: Point) -> f64 {
    (end.x - start.x).hypot(end.y - start.y)
}

fn index_as_f64(index: usize) -> f64 {
    u32::try_from(index).map_or(f64::from(u32::MAX), f64::from)
}

fn same_point(left: Point, right: Point) -> bool {
    (left.x - right.x).abs() <= f64::EPSILON && (left.y - right.y).abs() <= f64::EPSILON
}
