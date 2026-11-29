use std::collections::{BTreeMap, BTreeSet};

use oxiuml_syntax::{Diagram, NodeName, Parsed, StyleKind};

use crate::grammar::{Key, Value, class_style_parts, mermaid_target, name_ok, properties};
use crate::{RelationId, Style, SyncError, TextEdit, relation_ids};

use super::{Document, replacement, styles::delete_statement};

// Only follow a statement if its spelling uniquely identifies it on both sides.
pub(super) fn move_attached(before: &Document<'_>, after: &Document<'_>) -> Vec<TextEdit> {
    use crate::reader::attached_target;

    let (Some(Diagram::Sequence(old)), Some(Diagram::Sequence(new))) =
        (before.diagram(), after.diagram())
    else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    let mut deleted = Vec::new();
    for (i, line, directive) in before.directives() {
        let (Key::Attached, Value::Properties(props)) = (directive.key, directive.value) else {
            continue;
        };
        let Some(target) = attached_target(&old.statements, i + 1) else {
            continue;
        };
        if properties(props, true, crate::grammar::stroke_only(target)) == Style::default() {
            continue;
        }
        let span = old.statements[target.index()].span();
        let Some(spelling) = before.source.slice(span) else {
            continue;
        };
        if old
            .statements
            .iter()
            .filter(|s| before.source.slice(s.span()) == Some(spelling))
            .count()
            != 1
        {
            continue;
        }
        let mut candidates = new
            .statements
            .iter()
            .enumerate()
            .filter(|(_, s)| after.source.slice(s.span()) == Some(spelling));
        let Some((index, moved)) = candidates.next() else {
            continue;
        };
        let destination = moved.span().start.line.saturating_sub(1);
        // Inserting a blank line or another comment is intentional detachment, not a move.
        if index == target.index()
            || candidates.next().is_some()
            || attached_target(&new.statements, destination).is_none_or(|t| t.index() != index)
        {
            continue;
        }
        if before
            .directives()
            .filter(|(_, other, d)| matches!(d.key, Key::Attached) && other.text == line.text)
            .count()
            != 1
        {
            continue;
        }
        let mut remaining = after
            .directives()
            .filter(|(_, other, d)| matches!(d.key, Key::Attached) && other.text == line.text);
        let Some((origin, _, _)) = remaining.next() else {
            continue;
        };
        if remaining.next().is_some() || origin + 1 == destination {
            continue;
        }
        if after
            .directives()
            .any(|(j, _, d)| j + 1 == destination && matches!(d.key, Key::Attached))
        {
            continue;
        }
        let at = after.lines[destination].start;
        edits.push(replacement(at..at, format!("{}\n", line.text)));
        deleted.push(origin);
    }
    after.delete_lines(deleted, &mut edits);
    edits
}

fn renamed<'a>(name: &str, renames: &'a [(NodeName, NodeName)]) -> Option<&'a NodeName> {
    renames
        .iter()
        .find(|(from, to)| from.as_str() == name && from != to && name_ok(to.as_str()))
        .map(|(_, to)| to)
}

fn renamed_id(id: &RelationId, renames: &[(NodeName, NodeName)]) -> RelationId {
    let mut updated = id.clone();
    if let Some(name) = renamed(id.from.as_str(), renames) {
        updated.from = name.clone();
    }
    if let Some(name) = renamed(id.to.as_str(), renames) {
        updated.to = name.clone();
    }
    updated
}

fn endpoints(id: &RelationId) -> (&NodeName, &NodeName) {
    if id.from <= id.to {
        (&id.from, &id.to)
    } else {
        (&id.to, &id.from)
    }
}

fn replacements(
    old: Option<&Parsed>,
    new: Option<&Diagram>,
    renames: &[(NodeName, NodeName)],
) -> BTreeMap<RelationId, RelationId> {
    let (Some(Ok(Diagram::Class(old))), Some(Diagram::Class(new))) = (old.map(|p| &p.diagram), new)
    else {
        return BTreeMap::new();
    };
    let old_ids: BTreeSet<_> = relation_ids(&old.relations)
        .into_values()
        .map(|id| renamed_id(&id, renames))
        .collect();
    let new_ids: BTreeSet<_> = relation_ids(&new.relations).into_values().collect();
    let removed: Vec<_> = old_ids.difference(&new_ids).collect();
    let added: Vec<_> = new_ids.difference(&old_ids).collect();
    removed
        .iter()
        .filter_map(|&old| {
            let pair = endpoints(old);
            if removed.iter().filter(|id| endpoints(id) == pair).count() != 1 {
                return None;
            }
            let mut candidates = added.iter().copied().filter(|id| endpoints(id) == pair);
            let new = candidates.next()?;
            candidates
                .next()
                .is_none()
                .then(|| (old.clone(), new.clone()))
        })
        .collect()
}

pub(super) fn migrate(
    document: &Document<'_>,
    old: Option<&Parsed>,
    renames: &[(NodeName, NodeName)],
) -> Result<Vec<TextEdit>, SyncError> {
    if renames
        .iter()
        .any(|(from, to)| !name_ok(from.as_str()) || !name_ok(to.as_str()))
    {
        return Err(SyncError::InvalidTarget);
    }
    let replacements = replacements(old, document.diagram(), renames);
    let mut edits = Vec::new();
    if renames.is_empty() && replacements.is_empty() {
        return Ok(edits);
    }
    for (_, line, directive) in document.directives() {
        match directive.key {
            Key::Named(name) => {
                if let Value::Properties(props) = directive.value
                    && properties(props, true, false) == Style::default()
                {
                    continue;
                }
                let lifeline =
                    if document.sequence() && matches!(directive.value, Value::Properties(_)) {
                        name.strip_prefix("lifeline:")
                    } else {
                        None
                    };
                if let Some(updated) = renamed(lifeline.unwrap_or(name), renames) {
                    let replacement_name = if lifeline.is_some() {
                        format!("lifeline:{updated}")
                    } else {
                        updated.to_string()
                    };
                    edits.push(replacement(
                        line.offset(directive.fields[0].clone()),
                        replacement_name,
                    ));
                }
            }
            Key::Relation(id) => {
                if let Value::Properties(props) = directive.value
                    && properties(props, true, false) == Style::default()
                {
                    continue;
                }
                let updated = renamed_id(&id, renames);
                if let Value::Route(mut route) = directive.value
                    && let Some(new) = replacements.get(&updated)
                {
                    if updated.from != updated.to && new.from == updated.to {
                        route.bends.reverse();
                        std::mem::swap(&mut route.from, &mut route.to);
                        edits.push(replacement(
                            line.offset(directive.fields[0].start..directive.payload.end),
                            format!("{new} {route}"),
                        ));
                    } else {
                        edits.push(replacement(
                            line.offset(directive.fields[0].start..directive.fields[5].end),
                            new.to_string(),
                        ));
                    }
                } else {
                    for (i, name, before) in [(0, updated.from, id.from), (1, updated.to, id.to)] {
                        if name != before {
                            edits.push(replacement(
                                line.offset(directive.fields[i].clone()),
                                name.to_string(),
                            ));
                        }
                    }
                }
            }
            Key::Attached => {}
        }
    }
    migrate_class_styles(document, renames, &mut edits)?;
    Ok(edits)
}

fn migrate_class_styles(
    document: &Document<'_>,
    renames: &[(NodeName, NodeName)],
    edits: &mut Vec<TextEdit>,
) -> Result<(), SyncError> {
    if let Some(Diagram::Class(class)) = document.diagram() {
        let mut deleted = Vec::new();
        let mut fallback = BTreeMap::<usize, Vec<String>>::new();
        for style in class
            .styles
            .iter()
            .filter(|style| style.kind == StyleKind::Style)
        {
            let Some((target, props)) = class_style_parts(&style.text) else {
                continue;
            };
            let Some(new) = style
                .targets
                .first()
                .and_then(|name| renamed(name.as_str(), renames))
            else {
                continue;
            };
            let span = document.check(style.range, &style.text)?;
            let start = span.start;
            if mermaid_target(new.as_str()) {
                edits.push(replacement(
                    start + target.start..start + target.end,
                    new.to_string(),
                ));
            } else {
                delete_statement(document, style.range, span, &mut deleted, edits);
                fallback
                    .entry(style.range.end.line - 1)
                    .or_default()
                    .push(format!("%% @style {new} {}", &style.text[props]));
            }
        }
        for (i, comments) in fallback {
            let line = document.lines[i];
            let text = comments
                .iter()
                .map(|comment| format!("{}{comment}", line.indent()))
                .collect::<Vec<_>>()
                .join("\n");
            if deleted.contains(&i) {
                deleted.retain(|n| *n != i);
                edits.push(replacement(line.start..line.end(), text));
            } else {
                edits.push(line.after(&text));
            }
        }
        document.delete_lines(deleted, edits);
    }
    Ok(())
}
