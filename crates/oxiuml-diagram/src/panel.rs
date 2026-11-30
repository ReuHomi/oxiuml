//! Typed element text and style. Raw `UMLet` compatibility is opt-in for reference tests.

use crate::element::ElementKind;

mod color;
pub(crate) mod sequence_text;
pub use color::{Color, UmletColor};

#[cfg(feature = "umlet-text")]
mod umlet;

/// Element content and settings, independent of `UMLet`'s text syntax.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel {
    /// Visible lines, in order; blank text lines remain significant.
    pub lines: Vec<Line>,
    /// Explicit background color; `None` uses the theme default.
    pub bg: Option<Color>,
    /// Explicit foreground color; `None` uses the theme default.
    pub fg: Option<Color>,
    /// Element font size override in 100%-zoom pixels.
    pub font_size: Option<FontSize>,
    /// Element stacking layer. Higher values paint in front.
    pub layer: i32,
    /// Whether edge dragging can manually resize this element.
    pub resize: ResizeMode,
    /// Shared selection and movement group, if any.
    pub group: Option<GroupName>,
    /// Body stroke style (and default separator style for a bare `-`).
    pub line: LineStyle,
    /// Relation mark at the first point.
    pub start: ArrowEnd,
    /// Relation mark at the last point.
    pub end: ArrowEnd,
    /// Start multiplicity or other end description; actual LF separates lines.
    pub m1: Option<String>,
    /// End multiplicity or other end description; actual LF separates lines.
    pub m2: Option<String>,
    /// Horizontal override; `None` lets the element choose its own alignment.
    pub halign: Option<HorizontalAlign>,
    /// Vertical override; `None` lets the element choose its own alignment.
    pub valign: Option<VerticalAlign>,
    /// Reference serialization conventions; does not affect drawing or text interpretation.
    pub umlet_dialect: UmletDialect,
}

/// Resize policy for an element body.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ResizeMode {
    /// Resize from an edge or corner.
    #[default]
    Manual,
    /// The element cannot be resized.
    Fixed,
    /// Its content determines the size.
    Automatic,
}

/// Original converter's `UMLet` escape and setting order conventions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UmletDialect {
    /// General-purpose typed panel serialization.
    #[default]
    Canonical,
    /// Original sequence converter's text guards and setting order.
    Sequence,
    /// Sequence actor: the first line is the generated `<<actor>>` stereotype.
    Actor,
}

impl Panel {
    /// Make an empty panel with the specified kind's default layer (1 for relations, 0 otherwise).
    #[must_use]
    pub fn for_kind(kind: ElementKind) -> Self {
        Self {
            layer: i32::from(kind == ElementKind::Relation),
            ..Self::default()
        }
    }
}

/// One logical visible line. Untrusted diagram content always uses `Text`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Line {
    /// Literal text and its whole-line formatting, not a setting or separator.
    Text {
        /// The visible string, after any source-specific processing.
        text: String,
        /// Whole-line flags, separate from the text itself.
        format: Format,
    },
    /// A horizontal separator with an explicit stroke style.
    Separator(LineStyle),
}

impl Line {
    /// Make a plain text line without interpreting its contents as markup or settings.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            format: Format::default(),
        }
    }
}

/// Whole-line visual styles. Underline does not change text advance.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Format {
    /// Use a bold face.
    pub bold: bool,
    /// Use an italic or oblique face.
    pub italic: bool,
    /// Underline the text.
    pub underline: bool,
}

/// Finite diagram font size in the inclusive range 0–5000.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontSize(f64);

impl FontSize {
    /// Default diagram font size and the generator's measurement size.
    pub const DEFAULT: Self = Self(14.0);

    /// Validate a size; normalize negative zero to positive zero.
    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        (0.0..=5000.0)
            .contains(&value)
            .then_some(Self(if value == 0.0 { 0.0 } else { value }))
    }

    /// Size in document pixels at 100% zoom.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Ratio to the generator's base size (14).
    #[must_use]
    pub fn scale(self) -> f64 {
        self.0 / Self::DEFAULT.0
    }
}

impl Default for FontSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Nonempty, single-line selection group with no surrounding whitespace.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GroupName(String);

impl GroupName {
    /// Validate a group name. Spaces inside the name are permitted.
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        (!name.is_empty() && name.trim() == name && !name.contains(['\r', '\n']))
            .then_some(Self(name))
    }

    /// Borrow the name without a `group=` prefix.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stroke pattern used by a relation body or a separator.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LineStyle {
    /// Continuous stroke, `-` in a relation.
    #[default]
    Solid,
    /// Eight on, five off, `.` in a relation.
    Dashed,
    /// One on, two off, `..` in a relation.
    Dotted,
}

/// Endpoint mark, independent of whether it is at the start or end.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArrowEnd {
    /// No mark.
    #[default]
    None,
    /// Open V (`<` / `>`).
    Open,
    /// Triangle with background fill (`<<` / `>>`).
    HollowTriangle,
    /// Triangle with foreground fill (`<<<` / `>>>`).
    FilledTriangle,
    /// Diamond with background fill (`<<<<` / `>>>>`).
    HollowDiamond,
    /// Diamond with foreground fill (`<<<<<` / `>>>>>`).
    FilledDiamond,
    /// Unfilled cross (`x`).
    Cross,
    /// Lollipop circle (`()`).
    Circle,
}

/// Horizontal panel text alignment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HorizontalAlign {
    /// Align to the left inset.
    Left,
    /// Center between the insets.
    Center,
    /// Align to the right inset.
    Right,
}

/// Vertical panel text alignment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerticalAlign {
    /// Align at the top inset.
    Top,
    /// Center between the insets.
    Center,
    /// Align at the bottom inset.
    Bottom,
}
