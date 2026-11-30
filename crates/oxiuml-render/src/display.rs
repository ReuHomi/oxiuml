//! Renderer-neutral geometry in f64 document coordinates.

use crate::FontSpec;

/// A point in document coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point {
    /// Create a document-space point.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// An axis-aligned rectangle in document coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left coordinate.
    pub x: f64,
    /// Top coordinate.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl Rect {
    /// Create a rectangle from its origin and size.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// An 8-bit red, green, blue, and alpha color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgba {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
    /// Alpha channel, where zero is transparent and 255 is opaque.
    pub a: u8,
}

impl Rgba {
    /// Create an opaque RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Create a color with explicit alpha.
    pub const fn with_alpha(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// The line cap used at open stroke endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCap {
    /// Stop at the endpoint.
    #[default]
    Butt,
    /// Extend by half the stroke width.
    Square,
    /// Add a semicircular endpoint.
    Round,
}

/// The join used where stroked segments meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineJoin {
    /// Extend outer edges to the miter limit.
    #[default]
    Miter,
    /// Cut the corner with a straight bevel.
    Bevel,
    /// Round the corner.
    Round,
}

/// A dash interval sequence. Even slots draw; odd slots leave a gap.
#[derive(Debug, Clone, PartialEq)]
pub struct DashPattern {
    /// Alternating on/off lengths, beginning with an on interval.
    pub intervals: Vec<f64>,
    /// Offset into the repeating sequence.
    pub phase: f64,
}

impl DashPattern {
    /// Create a phase-zero dash pattern from alternating on/off lengths.
    pub fn new(intervals: impl Into<Vec<f64>>) -> Self {
        Self {
            intervals: intervals.into(),
            phase: 0.0,
        }
    }

    /// `UMLet` dotted line: 8 px on and 5 px off.
    pub fn dotted() -> Self {
        Self::new(vec![8.0, 5.0])
    }

    /// `UMLet` dotted-dot line: 1 px on and 2 px off.
    pub fn fine_dotted() -> Self {
        Self::new(vec![1.0, 2.0])
    }
}

/// A stroke style for paths and closed shapes.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// Stroke color.
    pub color: Rgba,
    /// Stroke width in document pixels.
    pub width: f64,
    /// Optional repeating dash pattern.
    pub dash: Option<DashPattern>,
    /// Endpoint cap.
    pub cap: LineCap,
    /// Segment join.
    pub join: LineJoin,
    /// Miter extension limit in multiples of stroke width.
    pub miter: f64,
}

/// Independent fill and stroke operations for a shape.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paint {
    /// Optional foreground stroke.
    pub stroke: Option<Stroke>,
    /// Optional interior fill.
    pub fill: Option<Rgba>,
}

/// One command in a path, relative to the same document coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    /// Begin a subpath at a point.
    MoveTo(Point),
    /// Add a straight segment.
    LineTo(Point),
    /// Add a quadratic Bézier segment.
    QuadTo {
        /// Quadratic control point.
        control: Point,
        /// Segment endpoint.
        to: Point,
    },
    /// Add a cubic Bézier segment.
    CubicTo {
        /// Control point nearest the segment start.
        control1: Point,
        /// Control point nearest the segment end.
        control2: Point,
        /// Segment endpoint.
        to: Point,
    },
}

/// A renderer-neutral shape.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A path of move, line, and Bézier segments.
    Path {
        /// Ordered path commands.
        segments: Vec<PathSegment>,
        /// Close the final subpath before painting.
        closed: bool,
        /// Fill and stroke styles.
        paint: Paint,
    },
    /// An axis-aligned rectangle.
    Rect {
        /// Rectangle bounds.
        rect: Rect,
        /// Fill and stroke styles.
        paint: Paint,
    },
    /// An axis-aligned ellipse.
    Ellipse {
        /// Ellipse bounds.
        rect: Rect,
        /// Fill and stroke styles.
        paint: Paint,
    },
    /// An elliptical arc, with angles in degrees in y-down coordinates.
    Arc {
        /// The ellipse bounds.
        rect: Rect,
        /// Start angle, measured clockwise from positive x.
        start_angle: f64,
        /// Signed sweep angle.
        sweep_angle: f64,
        /// Stroke style. Arcs have no fill.
        paint: Paint,
    },
    /// Text drawn from a baseline position.
    TextRun {
        /// The left baseline anchor.
        pos: Point,
        /// Text content.
        text: String,
        /// Font style and size.
        font: FontSpec,
        /// Text color.
        color: Rgba,
    },
}

/// An ordered list of vector shapes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayList {
    shapes: Vec<Shape>,
}

impl DisplayList {
    /// Create an empty display list.
    pub const fn new() -> Self {
        Self { shapes: Vec::new() }
    }

    /// Append a shape in paint order.
    pub fn push(&mut self, shape: Shape) {
        self.shapes.push(shape);
    }

    /// Borrow shapes in paint order.
    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// Return whether this list contains no shapes.
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// Return the number of shapes.
    pub fn len(&self) -> usize {
        self.shapes.len()
    }
}
