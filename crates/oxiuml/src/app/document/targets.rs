use oxiuml_sync::{Change, Target, positional_style_lines};
use oxiuml_syntax::{Diagram, Parsed, Relation, Statement};

/// Check that keys from the displayed canvas still identify the same source targets.
pub(super) fn unchanged(
    displayed: Option<&Parsed>,
    last_style_writeback: Option<&Parsed>,
    fresh: &Parsed,
    changes: &[Change],
) -> bool {
    let same_styles = || {
        last_style_writeback.or(displayed).is_some_and(|baseline| {
            positional_style_lines(baseline) == positional_style_lines(fresh)
        })
    };
    let displayed = displayed.and_then(|parsed| parsed.diagram.as_ref().ok());
    let fresh = fresh.diagram.as_ref().ok();
    let mut same_order = None;
    let same_target = |change: &Change| match (displayed, fresh, change) {
        // These edits already refer to the current source, not a positional canvas key.
        (_, _, Change::TextEdited(_) | Change::Renamed(..)) => true,
        (
            Some(Diagram::Class(old)),
            Some(Diagram::Class(new)),
            Change::Moved(name, _)
            | Change::Resized(name, _)
            | Change::FontChanged(Target::Class(name), _)
            | Change::Restyled(Target::Class(name), _),
        ) => [&old.classes, &new.classes]
            .into_iter()
            .all(|classes| classes.iter().any(|class| &class.name == name)),
        (
            Some(Diagram::Sequence(old)),
            Some(Diagram::Sequence(new)),
            Change::Moved(name, _)
            | Change::Resized(name, _)
            | Change::FontChanged(Target::Participant(name), _)
            | Change::Restyled(Target::Participant(name) | Target::Lifeline(name), _),
        ) => [&old.participants, &new.participants]
            .into_iter()
            .all(|participants| {
                participants
                    .iter()
                    .any(|participant| &participant.name == name)
            }),
        (
            Some(Diagram::Class(old)),
            Some(Diagram::Class(new)),
            Change::FontChanged(Target::Relation(_), _)
            | Change::Restyled(Target::Relation(_), _)
            | Change::Rerouted(..)
            | Change::RouteReset(_),
        ) => *same_order.get_or_insert_with(|| {
            // A relation ID's ordinal can shift even when its endpoints and markers match.
            old.relations.len() == new.relations.len()
                && old.relations.iter().zip(&new.relations).all(same_relation)
                && same_styles()
        }),
        (
            Some(Diagram::Sequence(old)),
            Some(Diagram::Sequence(new)),
            Change::Restyled(Target::Statement(_), _),
        ) => *same_order.get_or_insert_with(|| {
            // Check the entire ordered list. Checking the statement at just one index
            // cannot distinguish an inserted copy from the original statement.
            old.statements.len() == new.statements.len()
                && old
                    .statements
                    .iter()
                    .zip(&new.statements)
                    .all(same_statement)
                && same_styles()
        }),
        _ => false,
    };
    changes.iter().all(same_target)
}

fn same_relation((old, new): (&Relation, &Relation)) -> bool {
    old.index == new.index
        && old.from == new.from
        && old.to == new.to
        && old.from_end == new.from_end
        && old.to_end == new.to_end
        && old.line == new.line
        && old.label == new.label
        && old.from_cardinality == new.from_cardinality
        && old.to_cardinality == new.to_cardinality
}

fn same_statement((old, new): (&Statement, &Statement)) -> bool {
    if old.span() == new.span() {
        return old == new;
    }
    // Spans can shift after a successful writeback without moving the semantic target.
    let mut old = old.clone();
    match &mut old {
        Statement::Message { range, .. }
        | Statement::Activate { range, .. }
        | Statement::Deactivate { range, .. }
        | Statement::Note { range, .. }
        | Statement::BlockStart { range, .. }
        | Statement::BlockDivider { range, .. }
        | Statement::BlockEnd { range, .. } => *range = new.span(),
    }
    old == *new
}
