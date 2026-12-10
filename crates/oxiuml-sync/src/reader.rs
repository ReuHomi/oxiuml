use std::collections::{BTreeMap, BTreeSet};

use oxiuml_syntax::{Diagram, NodeName, Parsed, Span, Statement, StyleKind};

use crate::grammar::{
    Directive, Key, Value, class_style_parts, directive, mermaid_target, properties, sequence_key,
    statement_key, stroke_only, synthetic_activation,
};
use crate::{Directives, RelationId, StatementTarget, Style, Target, relation_ids};

pub(crate) fn named_target(diagram: &Diagram, name: &str) -> Option<Target> {
    match diagram {
        Diagram::Class(class) => class
            .classes
            .iter()
            .any(|c| c.name.as_str() == name)
            .then(|| Target::Class(name.into())),
        Diagram::Sequence(seq) => seq
            .participants
            .iter()
            .any(|p| p.name == name.into())
            .then(|| Target::Participant(name.into())),
    }
}

pub(crate) fn attached_target(statements: &[Statement], line: usize) -> Option<StatementTarget> {
    let next = line.checked_add(1)?;
    statements
        .iter()
        .enumerate()
        .filter(|(i, s)| s.span().start.line == next && !synthetic_activation(*i, statements))
        .filter_map(|(i, s)| statement_key(i, s).map(|key| (s.span().start.col, key)))
        .min_by_key(|&(col, _)| col)
        .map(|(_, key)| key)
}

fn target_of_style(
    diagram: &Diagram,
    key: &Key<'_>,
    line: usize,
    ids: &BTreeSet<RelationId>,
) -> Option<Target> {
    match (diagram, key) {
        (Diagram::Class(_), Key::Named(name)) => named_target(diagram, name),
        (Diagram::Class(_), Key::Relation(id)) if ids.contains(id) => {
            Some(Target::Relation(id.clone()))
        }
        (Diagram::Sequence(seq), Key::Named(name)) => {
            if let Some(participant) = name.strip_prefix("lifeline:") {
                return named_target(diagram, participant)
                    .map(|_| Target::Lifeline(participant.into()));
            }
            if let Some(key) = sequence_key(name) {
                let i = key.index();
                return (statement_key(i, seq.statements.get(i)?) == Some(key))
                    .then_some(Target::Statement(key));
            }
            named_target(diagram, name)
        }
        (Diagram::Sequence(seq), Key::Attached) => {
            attached_target(&seq.statements, line).map(Target::Statement)
        }
        _ => None,
    }
}

/// Collect directive text for positional style targets, in source order per target.
/// Keep unresolved properties in the text: the writer can still update those lines.
#[must_use]
pub fn positional_style_lines(parsed: &Parsed) -> BTreeMap<Target, Vec<&str>> {
    let Ok(diagram) = &parsed.diagram else {
        return BTreeMap::new();
    };
    let ids = match diagram {
        Diagram::Class(class) => relation_ids(&class.relations).into_values().collect(),
        Diagram::Sequence(_) => BTreeSet::new(),
    };
    let mut lines: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for comment in &parsed.comments {
        if let Some(Directive {
            key,
            value: Value::Properties(_),
            ..
        }) = directive(&comment.text, matches!(diagram, Diagram::Sequence(_)))
            && let Some(target @ (Target::Statement(_) | Target::Relation(_))) =
                target_of_style(diagram, &key, comment.span.start.line, &ids)
        {
            lines.entry(target).or_default().push(comment.text.as_str());
        }
    }
    lines
}

pub(crate) fn class_colors<'a>(
    styles: impl IntoIterator<Item = (&'a oxiuml_syntax::Style, &'a str)>,
) -> BTreeMap<NodeName, Style> {
    let mut tags: BTreeMap<&NodeName, BTreeSet<&str>> = BTreeMap::new();
    let mut colors: BTreeMap<NodeName, Style> = BTreeMap::new();
    for (style, text) in styles {
        let values = || {
            class_style_parts(text).map_or_else(Style::default, |(_, range)| {
                properties(&text[range], false, false)
            })
        };
        match style.kind {
            StyleKind::CssClass => {
                let Some(tag) = style
                    .style_name
                    .as_deref()
                    .or_else(|| text.split_ascii_whitespace().last())
                else {
                    continue;
                };
                for name in &style.targets {
                    tags.entry(name).or_default().insert(tag);
                }
            }
            StyleKind::ClassDef | StyleKind::Style => {
                let values = values();
                if values == Style::default() {
                    continue;
                }
                if style.kind == StyleKind::ClassDef {
                    for (name, tagged) in &tags {
                        if style
                            .targets
                            .iter()
                            .any(|tag| tagged.contains(tag.as_str()))
                        {
                            colors
                                .entry((*name).clone())
                                .or_default()
                                .overlay(values.clone());
                        }
                    }
                } else {
                    for name in &style.targets {
                        colors
                            .entry(name.clone())
                            .or_default()
                            .overlay(values.clone());
                    }
                }
            }
        }
    }
    colors
}

/// Resolve the class colors that would remain after a canvas reset removes direct
/// color properties. The writer always removes matching comment properties;
/// it removes native `style` properties for names it can target with Mermaid.
#[must_use]
pub fn class_style_after_reset(class: &oxiuml_syntax::ClassDiagram, name: &NodeName) -> Style {
    let native = mermaid_target(name.as_str());
    class_colors(
        class
            .styles
            .iter()
            .filter(|s| match s.kind {
                StyleKind::ClassDef => true,
                StyleKind::CssClass => s.targets.contains(name),
                StyleKind::Style => !native && s.targets.contains(name),
            })
            .map(|s| (s, s.text.as_str())),
    )
    .remove(name)
    .unwrap_or_default()
}

/// Read matching directives from a parsed diagram. Invalid and unmatched lines are ignored.
/// For attached sequence styles, the next physical line identifies the target and its
/// supplied properties override the first valid legacy style for that statement.
#[must_use]
pub fn read(parsed: &Parsed) -> Directives {
    let Ok(diagram) = &parsed.diagram else {
        return Directives::default();
    };
    let mut result = Directives::default();
    let ids = match diagram {
        Diagram::Class(class) => {
            result.style.extend(
                class_colors(class.styles.iter().map(|s| (s, s.text.as_str())))
                    .into_iter()
                    .filter(|(name, _)| named_target(diagram, name.as_str()).is_some())
                    .map(|(name, style)| (Target::Class(name), style)),
            );
            relation_ids(&class.relations).into_values().collect()
        }
        Diagram::Sequence(_) => BTreeSet::new(),
    };
    let sequence = matches!(diagram, Diagram::Sequence(_));
    let mut legacy = BTreeMap::new();
    let mut attached = BTreeMap::new();
    for comment in &parsed.comments {
        let Some(Directive { key, value, .. }) = directive(&comment.text, sequence) else {
            continue;
        };
        match (key, value) {
            (Key::Named(name), Value::Point(point)) if named_target(diagram, name).is_some() => {
                result.layout.entry(name.into()).or_insert(point);
            }
            (Key::Named(name), Value::Size(size)) if named_target(diagram, name).is_some() => {
                result.size.entry(name.into()).or_insert(size);
            }
            (Key::Named(name), Value::Font(font)) => {
                if let Some(target) = named_target(diagram, name) {
                    result.font.entry(target).or_insert(font);
                }
            }
            (Key::Relation(id), Value::Font(font)) if ids.contains(&id) => {
                result.font.entry(Target::Relation(id)).or_insert(font);
            }
            (Key::Relation(id), Value::Route(route)) if ids.contains(&id) => {
                result.route.entry(id).or_insert(route);
            }
            (key, Value::Properties(text)) => {
                let Some(target) = target_of_style(diagram, &key, comment.span.start.line, &ids)
                else {
                    continue;
                };
                let style = properties(
                    text,
                    true,
                    matches!(target, Target::Statement(key) if stroke_only(key)),
                );
                if style != Style::default() {
                    let map = if matches!(key, Key::Attached) {
                        &mut attached
                    } else {
                        &mut legacy
                    };
                    map.entry(target).or_insert(style);
                }
            }
            _ => {}
        }
    }
    for (target, style) in legacy.into_iter().chain(attached) {
        result.style.entry(target).or_default().overlay(style);
    }
    result
}

pub(crate) fn declarations(parsed: &Parsed) -> Vec<(Span, &NodeName)> {
    match &parsed.diagram {
        Ok(Diagram::Class(class)) => class
            .classes
            .iter()
            .filter_map(|c| c.range.head.map(|span| (span, &c.name)))
            .collect(),
        Ok(Diagram::Sequence(seq)) => seq
            .participants
            .iter()
            .filter(|p| p.declared)
            .map(|p| (p.range, &p.name))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Find class or participant renames at the same explicit declaration span.
#[must_use]
pub fn renames(old: &Parsed, new: &Parsed) -> Vec<(NodeName, NodeName)> {
    if !matches!(
        (&old.diagram, &new.diagram),
        (Ok(Diagram::Class(_)), Ok(Diagram::Class(_)))
            | (Ok(Diagram::Sequence(_)), Ok(Diagram::Sequence(_)))
    ) {
        return Vec::new();
    }
    let before = declarations(old);
    let after = declarations(new);
    after
        .iter()
        .filter_map(|(span, name)| {
            // A replacement may change the declaration's length. Its starting
            // line and column still identify the slot, even when earlier lines grow.
            let (_, previous) = before.iter().find(|(prior, _)| {
                prior.start.line == span.start.line && prior.start.col == span.start.col
            })?;
            (!before.iter().any(|(_, n)| n == name) && !after.iter().any(|(_, n)| n == previous))
                .then(|| ((*previous).clone(), (*name).clone()))
        })
        .collect()
}
