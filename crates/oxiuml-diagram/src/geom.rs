//! Coordinate spaces and the document-to-viewport transform.

use std::fmt::Debug;

use oxiuml_sync::{DirectivePoint, DirectiveSize};

/// Document coordinates at 100% zoom, in integer pixels.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Doc;

/// Viewport coordinates in fractional screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Screen;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Doc {}
    impl Sealed for super::Screen {}
}

/// A coordinate space supported by the geometry types.
pub trait Space: sealed::Sealed + Copy + Debug + Default + PartialEq {
    /// Scalar used for both position and displacement in this space.
    type Scalar: Copy + Debug + Default + PartialEq;
}

impl Space for Doc {
    type Scalar = i32;
}

impl Space for Screen {
    type Scalar = f32;
}

/// A position in one coordinate space.
///
/// A displacement in another space cannot translate the point:
///
/// ```compile_fail
/// use oxiuml_diagram::geom::{Doc, Point, Screen, Vector};
/// let point = Point::<Doc>::new(10, 20);
/// let offset = Vector::<Screen>::new(0.5, 1.0);
/// let result = point + offset;
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point<S: Space> {
    /// Distance from the left.
    pub x: S::Scalar,
    /// Distance from the top.
    pub y: S::Scalar,
}

impl<S: Space> Point<S> {
    /// Construct a point from coordinates in the same space.
    #[must_use]
    pub const fn new(x: S::Scalar, y: S::Scalar) -> Self {
        Self { x, y }
    }
}

/// An extent in one coordinate space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size<S: Space> {
    /// Horizontal extent.
    pub width: S::Scalar,
    /// Vertical extent.
    pub height: S::Scalar,
}

impl<S: Space> Size<S> {
    /// Construct a size from its horizontal and vertical extents.
    #[must_use]
    pub const fn new(width: S::Scalar, height: S::Scalar) -> Self {
        Self { width, height }
    }
}

/// A top-left position and an extent in one coordinate space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect<S: Space> {
    /// Top-left corner.
    pub origin: Point<S>,
    /// Extent from the top-left corner.
    pub size: Size<S>,
}

impl<S: Space> Rect<S> {
    /// Construct a rectangle from its top-left coordinates and extents.
    #[must_use]
    pub const fn new(x: S::Scalar, y: S::Scalar, width: S::Scalar, height: S::Scalar) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }
}

/// A displacement in one coordinate space, not a position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector<S: Space> {
    /// Horizontal displacement.
    pub x: S::Scalar,
    /// Vertical displacement.
    pub y: S::Scalar,
}

impl<S: Space> Vector<S> {
    /// Construct a displacement in the specified space.
    #[must_use]
    pub const fn new(x: S::Scalar, y: S::Scalar) -> Self {
        Self { x, y }
    }
}

macro_rules! point_ops {
    ($space:ty, $add:expr, $sub:expr) => {
        impl std::ops::Add<Vector<$space>> for Point<$space> {
            type Output = Self;

            fn add(self, rhs: Vector<$space>) -> Self {
                Self::new($add(self.x, rhs.x), $add(self.y, rhs.y))
            }
        }

        impl std::ops::Sub for Point<$space> {
            type Output = Vector<$space>;

            fn sub(self, rhs: Self) -> Self::Output {
                Vector::new($sub(self.x, rhs.x), $sub(self.y, rhs.y))
            }
        }
    };
}

point_ops!(Doc, i32::saturating_add, i32::saturating_sub);
point_ops!(Screen, std::ops::Add::add, std::ops::Sub::sub);

impl Eq for Point<Doc> {}
impl Eq for Size<Doc> {}
impl Eq for Rect<Doc> {}
impl Eq for Vector<Doc> {}

impl From<DirectivePoint> for Point<Doc> {
    fn from(point: DirectivePoint) -> Self {
        Self::new(point.x, point.y)
    }
}

impl From<DirectiveSize> for Size<Doc> {
    /// Preserve the positive extent, saturating values that do not fit in `i32`.
    fn from(size: DirectiveSize) -> Self {
        Self::new(
            i32::try_from(size.width).unwrap_or(i32::MAX),
            i32::try_from(size.height).unwrap_or(i32::MAX),
        )
    }
}

// Callers round the integer geometry before narrowing, never saturating at the limits.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn checked_doc_integer(value: f64) -> Option<i32> {
    (f64::from(i32::MIN)..=f64::from(i32::MAX))
        .contains(&value)
        .then_some(value as i32)
}

/// Fractional point relative to a relation's bounds at 100% zoom.
///
/// The screen position is the zoomed bounds origin plus the scaled local point.
/// Do not snap individual relation points to the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelPoint {
    /// Distance from the left of the relation's bounds, in document pixels.
    pub x: f64,
    /// Distance from the top of the relation's bounds, in document pixels.
    pub y: f64,
}

impl RelPoint {
    /// Construct a fractional, relation-local point.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Grid interval in screen pixels, from 1 to 20, with 10 at 100% zoom.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Grid(u8);

impl Grid {
    /// The unzoomed grid, 10 pixels at 100%.
    pub const DOCUMENT: Self = Self(10);

    /// Construct a grid if `step` is within the supported range.
    #[must_use]
    pub const fn new(step: u8) -> Option<Self> {
        if step >= 1 && step <= 20 {
            Some(Self(step))
        } else {
            None
        }
    }

    /// The grid interval in screen pixels.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The Java `float` zoom factor `g / 10.0f` for fractional drawing geometry.
    #[must_use]
    pub fn zoom_factor(self) -> f32 {
        f32::from(self.0) / 10.0
    }

    /// Round a screen coordinate down toward negative infinity to this grid.
    #[must_use]
    pub fn floor(self, value: i32) -> i32 {
        saturate(self.floor_wide(i64::from(value)))
    }

    /// Round a screen coordinate up toward positive infinity to this grid.
    #[must_use]
    pub fn ceil(self, value: i32) -> i32 {
        saturate(-self.floor_wide(-i64::from(value)))
    }

    /// Zoom an integer component coordinate or extent without changing the model.
    ///
    /// In Java's order: `trunc(value * new / old)`, then `floorDiv(..., new) * new`.
    /// Signed division truncates toward zero before grid alignment (e.g. −13 at
    /// 70% first becomes −9, then −14). Arithmetic widens before multiplication
    /// and saturates at the representable `i32` limits rather than wrapping.
    #[must_use]
    pub fn zoom_component(self, old: Self, value: i32) -> i32 {
        saturate(self.floor_wide(self.rescale(old, value)))
    }

    /// Grid-aligned element displacement for a viewport pivot plus scroll position.
    ///
    /// This is `floorDiv(p - trunc(p * new / old), new) * new`.
    #[must_use]
    pub fn zoom_move(self, old: Self, pivot: i32) -> i32 {
        saturate(self.floor_wide(i64::from(pivot) - self.rescale(old, pivot)))
    }

    /// Grid-aligned origin displacement for the same pivot, rounded independently.
    ///
    /// Round down the *reverse* move; negating the rounded element move is not equivalent.
    #[must_use]
    pub fn zoom_origin_move(self, old: Self, pivot: i32) -> i32 {
        saturate(self.floor_wide(self.rescale(old, pivot) - i64::from(pivot)))
    }

    /// Cell position used by Java drag deltas: `g * trunc((p - trunc(g/2))/g)`.
    #[must_use]
    pub fn drag_cell(self, position: i32) -> i32 {
        let g = i64::from(self.0);
        saturate((i64::from(position) - g / 2) / g * g)
    }

    /// Snap a bend to the nearest document grid line, with ties away from zero.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // Java's narrowing conversion saturates too.
    pub fn snap_bend(value: f64) -> i32 {
        let g = f64::from(Self::DOCUMENT.0);
        ((value / g).round() * g) as i32
    }

    fn rescale(self, old: Self, value: i32) -> i64 {
        i64::from(value) * i64::from(self.0) / i64::from(old.0)
    }

    fn floor_wide(self, value: i64) -> i64 {
        let g = i64::from(self.0);
        value.div_euclid(g) * g
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::DOCUMENT
    }
}

fn saturate(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// Diagram zoom and the screen position of the document origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// Grid interval and zoom step.
    pub grid: Grid,
    /// Screen position corresponding to document `(0, 0)`.
    pub origin: Point<Screen>,
}

impl View {
    /// Convert a document position using `trunc(p * g / 10)` plus the origin.
    ///
    /// This does not snap the point to the grid. Component realignment, when
    /// required by a zoom gesture, is separate (see [`Grid::zoom_component`]).
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // The viewport uses f32 pixels by design.
    pub fn to_screen(self, point: Point<Doc>) -> Point<Screen> {
        Point::new(
            self.origin.x + self.grid.rescale(Grid::DOCUMENT, point.x) as f32,
            self.origin.y + self.grid.rescale(Grid::DOCUMENT, point.y) as f32,
        )
    }

    /// Convert a screen position using `trunc(trunc(p - origin) * 10 / g)`.
    ///
    /// Like Java's `getRealRectangle`, this is not a nearest-grid snap. Zooming
    /// below 100% can discard precision, so this is not an exact inverse.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // Screen positions become integer pixels first.
    pub fn to_doc(self, point: Point<Screen>) -> Point<Doc> {
        Point::new(
            saturate(Grid::DOCUMENT.rescale(self.grid, (point.x - self.origin.x) as i32)),
            saturate(Grid::DOCUMENT.rescale(self.grid, (point.y - self.origin.y) as i32)),
        )
    }

    /// Scale the screen origin as Java does before applying any manual pivot move.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // Java's origin is integer.
    pub fn zoom_origin(self, grid: Grid) -> Self {
        Self {
            grid,
            origin: Point::new(
                grid.rescale(self.grid, self.origin.x as i32) as f32,
                grid.rescale(self.grid, self.origin.y as i32) as f32,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_zoom_uses_truncation_before_flooring() {
        assert_eq!(Grid::new(0), None);
        assert_eq!(Grid::new(21), None);
        let grid = Grid::new(7).unwrap();
        assert_eq!(grid.zoom_component(Grid::DOCUMENT, -11), -7);
        assert_eq!(grid.zoom_component(Grid::DOCUMENT, -13), -14);
        assert_eq!(grid.zoom_component(Grid::DOCUMENT, 19), 7);
        assert_eq!(grid.zoom_move(Grid::DOCUMENT, 13), 0);
        assert_eq!(grid.zoom_origin_move(Grid::DOCUMENT, 13), -7);
        assert_eq!(Grid::DOCUMENT.floor(-14), -20);
        assert_eq!(Grid::DOCUMENT.ceil(-14), -10);
        assert_eq!(Grid::DOCUMENT.drag_cell(-14), -10);
        assert_eq!(Grid::snap_bend(-5.0), -10);
        assert_eq!(Grid::snap_bend(5.0), 10);
    }

    #[test]
    fn view_uses_integer_component_coordinates_and_a_separate_origin() {
        let view = View {
            grid: Grid::new(7).unwrap(),
            origin: Point::new(30.0, -10.0),
        };
        assert_eq!(view.to_screen(Point::new(-13, 19)), Point::new(21.0, 3.0));
        assert_eq!(view.to_doc(Point::new(20.5, 3.5)), Point::new(-12, 18));
        assert_eq!(
            view.zoom_origin(Grid::DOCUMENT).origin,
            Point::new(42.0, -14.0)
        );
    }

    #[test]
    fn directives_and_document_displacements_do_not_wrap() {
        assert_eq!(
            Point::from(DirectivePoint { x: 10, y: -20 }),
            Point::new(10, -20)
        );
        assert_eq!(
            Size::from(DirectiveSize {
                width: u32::MAX,
                height: 2
            }),
            Size::new(i32::MAX, 2)
        );
        let at = Point::<Doc>::new(i32::MAX, i32::MIN);
        assert_eq!(at + Vector::new(1, -1), at);
        assert_eq!(
            at - Point::<Doc>::new(-1, 1),
            Vector::new(i32::MAX, i32::MIN)
        );
    }
}
