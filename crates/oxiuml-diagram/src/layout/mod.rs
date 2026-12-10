//! Deterministic conversion from a parsed Mermaid diagram to draw-ready elements.

use oxiuml_sync::Directives;
use oxiuml_syntax::{Diagram, Span};

use crate::{ElementKey, Layout, StatementId, measure::TextMeasure};

mod class;
mod common;
mod sequence;

pub(crate) fn automatic_routes(model: &oxiuml_syntax::ClassDiagram, current: &Layout) -> Layout {
    let boxes = current
        .elements()
        .iter()
        .filter_map(|e| match &e.key {
            ElementKey::Class(name) => Some((name, e.bounds)),
            _ => None,
        })
        .collect();
    let mut result = Layout::new();
    class::route::convert(
        &model.relations,
        &boxes,
        &Directives::default(),
        &crate::FixedMeasure,
        &mut result,
    );
    result
}

/// A model item that could not be drawn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Skipped {
    /// A sequence statement and its source location.
    Statement {
        /// Position in the statement list.
        id: StatementId,
        /// Original source span.
        span: Span,
        /// Why the statement was skipped.
        reason: SkipReason,
    },
    /// A class relation that could not be drawn.
    Relation {
        /// Original occurrence index.
        index: usize,
        /// Original source span.
        span: Span,
    },
}

/// Reasons to omit a sequence statement without aborting layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkipReason {
    /// Mermaid's center-decoration record has no destination.
    MissingDestination,
    /// An endpoint or referenced participant is not in the model.
    UnknownParticipant,
    /// A deactivation or block delimiter has no matching open item.
    UnmatchedStatement,
    /// Colored `rect` blocks are not drawn.
    UnsupportedBlock,
}

/// Recoverable conditions that can be reported without localization in this crate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LayoutWarning {
    /// At least one dimension exceeded the 10000 px limit.
    SizeCapped(ElementKey),
    /// A fixed participant placement leaves too little room for a message or note.
    InsufficientFixedGap(StatementId),
    /// A class relation's path or bounds could not fit the document coordinate space.
    GeometryOutOfRange(ElementKey),
}

/// Produce a new layout from the semantic model and resolved source directives.
///
/// Classes reuse previous positions and widths as in the original converter.
/// Sequence heads with no fixed directive are laid out anew to fit the content.
#[must_use]
pub fn layout(
    diagram: &Diagram,
    directives: &Directives,
    previous: Option<&Layout>,
    measure: &impl TextMeasure,
) -> Layout {
    let mut result = Layout::new();
    match diagram {
        Diagram::Class(model) => class::convert(model, directives, previous, measure, &mut result),
        Diagram::Sequence(model) => {
            sequence::convert(model, directives, previous, measure, &mut result);
            result.relation_labels = result
                .elements()
                .iter()
                .filter(|e| e.kind == crate::ElementKind::Relation)
                .map(|e| {
                    (
                        e.key.clone(),
                        crate::relation_bounds::LabelMetrics::measure(&e.panel, measure),
                    )
                })
                .collect();
        }
    }
    result.fixed.clone_from(&directives.layout);
    result
}
