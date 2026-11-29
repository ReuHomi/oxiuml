//! Exact endpoint-mark geometry for `UMLet` relations.

use oxiuml_diagram::panel::ArrowEnd;

use crate::{DisplayList, Paint, PathSegment, Point, Rgba, Shape, Stroke};

use super::Theme;
use super::common::{push_segment, stroke};
use oxiuml_diagram::panel::Panel;

#[derive(Clone, Copy)]
pub(super) struct Vector {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl Vector {
    pub(super) fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub(super) fn unit(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            Self { x: 0.0, y: 0.0 }
        } else {
            Self {
                x: self.x / length,
                y: self.y / length,
            }
        }
    }

    pub(super) fn opposite(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }

    fn at_angle(angle: f64) -> Self {
        let radians = angle.to_radians();
        Self {
            x: radians.cos(),
            y: radians.sin(),
        }
    }
}

pub(super) fn unit_toward(endpoint: Point, other: Point) -> Vector {
    Vector {
        x: other.x - endpoint.x,
        y: other.y - endpoint.y,
    }
    .unit()
}

pub(super) fn shorten(endpoint: Point, toward: Vector, amount: f64) -> Point {
    Point::new(
        endpoint.x + toward.x * amount,
        endpoint.y + toward.y * amount,
    )
}

#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub(super) endpoint: Point,
    pub(super) other: Point,
    pub(super) segment_angle: f64,
    pub(super) start: bool,
    pub(super) kind: ArrowEnd,
}

pub(super) fn push_mark(output: &mut DisplayList, mark: Mark, theme: &Theme, panel: &Panel) {
    let Mark {
        endpoint,
        other,
        segment_angle,
        start,
        kind,
    } = mark;
    if kind == ArrowEnd::None {
        return;
    }
    let toward = unit_toward(endpoint, other);
    let style = panel.line;
    let line = stroke(theme, panel, style);
    match kind {
        ArrowEnd::None => {}
        ArrowEnd::Circle => {
            push_circle(output, endpoint, 10.0, line, mark_background(theme, panel));
        }
        ArrowEnd::Cross => push_cross(output, endpoint, toward, &line),
        ArrowEnd::Open
        | ArrowEnd::HollowTriangle
        | ArrowEnd::FilledTriangle
        | ArrowEnd::HollowDiamond
        | ArrowEnd::FilledDiamond => {
            let tip = shorten(endpoint, toward, 0.5);
            let wing_angle = if start { 150.0 } else { 30.0 };
            let wing1 = add(tip, Vector::at_angle(segment_angle - wing_angle), 13.0);
            let wing2 = add(tip, Vector::at_angle(segment_angle + wing_angle), 13.0);
            let diamond = matches!(kind, ArrowEnd::HollowDiamond | ArrowEnd::FilledDiamond);
            let vertices = if diamond {
                let rear = Point::new(
                    endpoint.x + toward.x * 26.0 * 30.0_f64.to_radians().cos(),
                    endpoint.y + toward.y * 26.0 * 30.0_f64.to_radians().cos(),
                );
                vec![wing1, tip, wing2, rear]
            } else {
                vec![wing1, tip, wing2]
            };
            let closed = kind != ArrowEnd::Open;
            let fill = match kind {
                ArrowEnd::HollowTriangle | ArrowEnd::HollowDiamond => {
                    Some(mark_background(theme, panel))
                }
                ArrowEnd::FilledTriangle | ArrowEnd::FilledDiamond => {
                    Some(foreground_opaque(line.color))
                }
                _ => None,
            };
            let mut segments = Vec::with_capacity(vertices.len());
            if let Some(first) = vertices.first().copied() {
                segments.push(PathSegment::MoveTo(first));
                segments.extend(vertices.iter().skip(1).copied().map(PathSegment::LineTo));
            }
            output.push(Shape::Path {
                segments,
                closed,
                paint: Paint {
                    stroke: Some(line),
                    fill,
                },
            });
        }
    }
}

fn push_cross(output: &mut DisplayList, endpoint: Point, toward: Vector, line: &Stroke) {
    let center = shorten(endpoint, toward, 13.0);
    for angle in [45.0_f64, -45.0] {
        let axis = Vector {
            x: toward.x * angle.to_radians().cos() - toward.y * angle.to_radians().sin(),
            y: toward.x * angle.to_radians().sin() + toward.y * angle.to_radians().cos(),
        };
        let half = Vector {
            x: axis.x * 9.0,
            y: axis.y * 9.0,
        };
        push_segment(
            output,
            Point::new(center.x - half.x, center.y - half.y),
            Point::new(center.x + half.x, center.y + half.y),
            (*line).clone(),
        );
    }
}

fn push_circle(output: &mut DisplayList, center: Point, radius: f64, line: Stroke, fill: Rgba) {
    output.push(Shape::Ellipse {
        rect: crate::Rect::new(
            center.x - radius,
            center.y - radius,
            2.0 * radius,
            2.0 * radius,
        ),
        paint: Paint {
            stroke: Some(line),
            fill: Some(fill),
        },
    });
}

fn add(point: Point, vector: Vector, length: f64) -> Point {
    Point::new(point.x + vector.x * length, point.y + vector.y * length)
}

fn mark_background(theme: &Theme, panel: &Panel) -> Rgba {
    let background = super::common::background(theme, panel);
    Rgba::with_alpha(background.r, background.g, background.b, 255)
}

fn foreground_opaque(color: Rgba) -> Rgba {
    Rgba::with_alpha(color.r, color.g, color.b, 255)
}
