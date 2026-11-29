use std::{collections::BTreeMap, fmt, ops::Range};

use oxiuml_syntax::{NodeName, Relation, RelationEnd, RelationLine};
use thiserror::Error;

/// Absolute top-left or bend position in document pixels at 100% zoom.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectivePoint {
    /// Horizontal coordinate.
    pub x: i32,
    /// Vertical coordinate.
    pub y: i32,
}

/// Box dimensions in document pixels at 100% zoom.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectiveSize {
    /// Positive width.
    pub width: u32,
    /// Positive height.
    pub height: u32,
}

/// Positive font size; 14 is the canvas default.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FontSize(pub i32);

impl Default for FontSize {
    fn default() -> Self {
        Self(14)
    }
}

/// The six-field ID of a persistable class relation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelationId {
    /// First class in source order.
    pub from: NodeName,
    /// Second class in source order.
    pub to: NodeName,
    /// Marker at the first endpoint.
    pub from_end: RelationEnd,
    /// Marker at the second endpoint.
    pub to_end: RelationEnd,
    /// Stroke of the relation.
    pub line: RelationLine,
    /// Zero-based occurrence among relations with the same first five fields.
    pub ordinal: i32,
}

// The syntax enums are deliberately not Ord. Order by their contract spelling.
fn end_word(end: RelationEnd) -> &'static str {
    match end {
        RelationEnd::None => "none",
        RelationEnd::Extension => "extension",
        RelationEnd::Composition => "composition",
        RelationEnd::Aggregation => "aggregation",
        RelationEnd::Dependency => "dependency",
        RelationEnd::Lollipop => "lollipop",
    }
}

fn line_word(line: RelationLine) -> &'static str {
    match line {
        RelationLine::Solid => "solid",
        RelationLine::Dotted => "dotted",
    }
}

impl RelationId {
    fn group(
        &self,
    ) -> (
        &NodeName,
        &NodeName,
        &'static str,
        &'static str,
        &'static str,
    ) {
        (
            &self.from,
            &self.to,
            end_word(self.from_end),
            end_word(self.to_end),
            line_word(self.line),
        )
    }
}

impl Ord for RelationId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.group(), self.ordinal).cmp(&(other.group(), other.ordinal))
    }
}

impl PartialOrd for RelationId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for RelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (from, to, from_end, to_end, line) = self.group();
        write!(f, "{from} {to} {from_end} {to_end} {line} {}", self.ordinal)
    }
}

/// Compute relation IDs keyed by the syntax model's occurrence index.
/// Lollipop relations and endpoint names that cannot be directive fields are omitted.
#[must_use]
pub fn relation_ids(relations: &[Relation]) -> BTreeMap<usize, RelationId> {
    let mut seen = BTreeMap::new();
    relations
        .iter()
        .filter_map(|r| {
            let mut id = RelationId {
                from: r.from.clone(),
                to: r.to.clone(),
                from_end: r.from_end,
                to_end: r.to_end,
                line: r.line,
                ordinal: 0,
            };
            if !crate::grammar::valid_id(&id) {
                return None;
            }
            let count = seen.entry(id.clone()).or_insert(0i32);
            id.ordinal = *count;
            *count = count.saturating_add(1);
            Some((r.index, id))
        })
        .collect()
}

/// A box edge used by a route anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// Top edge, measured from the left.
    Top,
    /// Bottom edge, measured from the left.
    Bottom,
    /// Left edge, measured from the top.
    Left,
    /// Right edge, measured from the top.
    Right,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

/// A route endpoint relative to a box edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Anchor {
    /// The box edge the endpoint adheres to.
    pub side: Side,
    /// Nonnegative distance along the edge in 100%-zoom document pixels.
    pub offset: i32,
}

/// Two box-relative anchors and the ordered absolute points between them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Route {
    /// Anchor on the first box.
    pub from: Anchor,
    /// Bend points in order from the first box to the second.
    pub bends: Vec<DirectivePoint>,
    /// Anchor on the second box.
    pub to: Anchor,
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.from.side, self.from.offset)?;
        for p in &self.bends {
            write!(f, " {},{}", p.x, p.y)?;
        }
        write!(f, " {}:{}", self.to.side, self.to.offset)
    }
}

/// A styleable sequence statement keyed by its zero-based model index.
/// Both indexed and source-attached directives resolve to this key.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StatementTarget {
    /// Message (stroke only).
    Message(usize),
    /// Activation bar start.
    Activation(usize),
    /// Control-block frame start.
    Frame(usize),
    /// Branch divider (stroke only).
    Divider(usize),
    /// Text note.
    Note(usize),
}

impl StatementTarget {
    /// Index into the parsed sequence's `statements` list.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Message(i)
            | Self::Activation(i)
            | Self::Frame(i)
            | Self::Divider(i)
            | Self::Note(i) => i,
        }
    }
}

/// Semantic target of a color or font directive.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Target {
    /// Class box.
    Class(NodeName),
    /// Sequence participant head box.
    Participant(NodeName),
    /// Sequence participant lifeline.
    Lifeline(NodeName),
    /// Sequence statement, styled by a legacy index or an attached comment.
    Statement(StatementTarget),
    /// Class relation.
    Relation(RelationId),
}

/// A normalized color value. Hex RGB colors are lower case with six digits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Color(pub(crate) String);

impl Color {
    /// Parse a color using the original directive color grammar.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let color = crate::grammar::color(value.trim());
        crate::grammar::legacy_color(&color).then_some(color)
    }

    /// Borrow the normalized CSS value (or original legacy numeric spelling).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Resolved fill and stroke, each absent when the canvas default applies.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Style {
    /// Background.
    pub fill: Option<Color>,
    /// Foreground, including line and text where applicable.
    pub stroke: Option<Color>,
}

impl Style {
    pub(crate) fn overlay(&mut self, other: Self) {
        if other.fill.is_some() {
            self.fill = other.fill;
        }
        if other.stroke.is_some() {
            self.stroke = other.stroke;
        }
    }
}

/// A change to one color property.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum ColorChange {
    /// Leave the property untouched.
    #[default]
    Keep,
    /// Write this color.
    Set(Color),
    /// Remove the property and use the default if no class definition supplies it.
    Reset,
}

/// A patch to the supported properties of a style.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StyleChange {
    /// Background patch.
    pub fill: ColorChange,
    /// Foreground patch.
    pub stroke: ColorChange,
}

/// Values attached to matching model elements.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Directives {
    /// Fixed positions of boxes.
    pub layout: BTreeMap<NodeName, DirectivePoint>,
    /// Minimum sizes of boxes.
    pub size: BTreeMap<NodeName, DirectiveSize>,
    /// Font sizes of boxes and class relations.
    pub font: BTreeMap<Target, FontSize>,
    /// Manually edited class relation routes.
    pub route: BTreeMap<RelationId, Route>,
    /// Class and sequence colors, including Mermaid class styles.
    pub style: BTreeMap<Target, Style>,
}

/// A half-open UTF-8 byte replacement in the source as it exists at this step.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextEdit {
    /// Byte range; an empty range inserts text.
    pub range: Range<usize>,
    /// Replacement text. Empty text deletes the range.
    pub text: String,
}

impl TextEdit {
    /// Apply this edit to the source it was calculated for.
    ///
    /// # Errors
    /// Returns [`SyncError::InvalidRange`] if the range is not valid UTF-8 boundaries.
    pub fn apply(&self, source: &mut String) -> Result<(), SyncError> {
        if source.get(self.range.clone()).is_none() {
            return Err(SyncError::InvalidRange);
        }
        source.replace_range(self.range.clone(), &self.text);
        Ok(())
    }
}

/// A source change, in the order it should take effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    /// Record a box position by model name.
    Moved(NodeName, DirectivePoint),
    /// Record a box size by model name.
    Resized(NodeName, DirectiveSize),
    /// Set a font size. The default size removes the directive.
    FontChanged(Target, FontSize),
    /// Set or reset supported color properties.
    Restyled(Target, StyleChange),
    /// Record a manual class relation route.
    Rerouted(RelationId, Route),
    /// Remove all saved routes for this class relation ID.
    RouteReset(RelationId),
    /// Retarget directives after a class or participant name has already changed in code.
    Renamed(NodeName, NodeName),
    /// Apply a code edit and migrate directives for unambiguous model changes.
    TextEdited(TextEdit),
}

/// A source update cannot be represented or applied safely.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum SyncError {
    /// Input must use LF, not CRLF or CR.
    #[error("source must use LF line endings")]
    LineEndings,
    /// No permitted insertion anchor or declaration was found.
    #[error("no directive insertion anchor")]
    MissingDeclaration,
    /// The target, name or relation ID cannot represent this edit.
    #[error("target is not supported for this change")]
    InvalidTarget,
    /// A size, font size, anchor offset or color cannot be written.
    #[error("value cannot be written as a Mermaid directive")]
    InvalidValue,
    /// A parse span points to different source text.
    #[error("parsed source no longer matches the provided source")]
    StaleParse,
    /// The replacement range is reversed, out of bounds or not on scalar boundaries.
    #[error("invalid source edit range")]
    InvalidRange,
}
