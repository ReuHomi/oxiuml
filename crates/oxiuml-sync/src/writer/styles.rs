use oxiuml_syntax::{ClassDiagram, Diagram, NodeName, StyleKind};

use crate::grammar::{
    Key, Kind, Value, class_style_parts, edge_space, mermaid_target, name_ok, properties,
    sequence_key, statement_key, stroke_only, writable_color,
};
use crate::reader::{attached_target, class_colors};
use crate::{ColorChange, StatementTarget, Style, StyleChange, SyncError, Target, TextEdit};

use super::{Document, layout, replacement};

fn apply_patch(props: &str, patch: &StyleChange, sets: bool) -> String {
    let changes = [("fill", &patch.fill), ("stroke", &patch.stroke)];
    let mut found = [false; 2];
    let mut output = Vec::new();
    for item in props.split(',').filter(|_| !props.is_empty()) {
        let key = item.split_once(':').map_or(item, |(key, _)| key).trim();
        let Some(i) = changes.iter().position(|&(p, _)| p == key) else {
            output.push(item.to_owned());
            continue;
        };
        match changes[i].1 {
            ColorChange::Reset => {}
            ColorChange::Set(color) if sets => {
                if !found[i] {
                    let indent = &item[..item.len() - item.trim_start().len()];
                    let color = color.as_str().replace('_', "");
                    output.push(format!("{indent}{key}:{color}"));
                    found[i] = true;
                }
            }
            ColorChange::Keep | ColorChange::Set(_) => output.push(item.to_owned()),
        }
    }
    if sets {
        for (i, (key, change)) in changes.into_iter().enumerate() {
            if let ColorChange::Set(color) = change
                && !found[i]
            {
                output.push(format!("{key}:{}", color.as_str().replace('_', "")));
            }
        }
    }
    output.join(",").trim().to_owned()
}

fn sequence_label(key: StatementTarget) -> String {
    let kind = match key {
        StatementTarget::Message(_) => "message",
        StatementTarget::Activation(_) => "activation",
        StatementTarget::Frame(_) => "frame",
        StatementTarget::Divider(_) => "divider",
        StatementTarget::Note(_) => "note",
    };
    format!("{kind}:{}", key.index())
}

fn comment_style(
    document: &Document<'_>,
    label: &str,
    patch: &StyleChange,
    statement: Option<StatementTarget>,
) -> Result<Vec<TextEdit>, SyncError> {
    let mut attach = None;
    if let Some(key) = statement {
        let Some(Diagram::Sequence(seq)) = document.diagram() else {
            return Err(SyncError::InvalidTarget);
        };
        let stmt = seq
            .statements
            .get(key.index())
            .ok_or(SyncError::InvalidTarget)?;
        if statement_key(key.index(), stmt) != Some(key) {
            return Err(SyncError::InvalidTarget);
        }
        let line = stmt.span().start.line - 1;
        // A synthetic activation or a later semicolon-separated statement cannot
        // be distinguished from the first statement by an above-line comment.
        if line
            > document
                .declaration()
                .ok_or(SyncError::MissingDeclaration)?
            && attached_target(&seq.statements, line) == Some(key)
        {
            attach = Some(line);
        }
    }
    let as_line = statement.is_some_and(stroke_only);
    if as_line && patch.fill != ColorChange::Keep {
        return Err(SyncError::InvalidTarget);
    }
    let mut edits = Vec::new();
    let mut delete = Vec::new();
    let mut first = false;
    let mut has_attached = false;
    for (i, line, directive) in document.directives() {
        let Value::Properties(props) = directive.value else {
            continue;
        };
        let matched = match &directive.key {
            Key::Attached => attach == Some(i + 1),
            Key::Named(key) => {
                label == *key || statement.is_some_and(|s| sequence_key(key) == Some(s))
            }
            Key::Relation(id) => label == id.to_string(),
        };
        if !matched {
            continue;
        }
        let valid = properties(props, true, as_line) != Style::default();
        let attached = matches!(directive.key, Key::Attached);
        // An adjacent style may have only unknown properties; adding a supported
        // property to it preserves both the adjacency and the unknown data.
        let use_here = if attached {
            let use_here = !has_attached;
            has_attached = true;
            use_here
        } else if attach.is_none() && !first && valid {
            first = true;
            true
        } else {
            false
        };
        let patch = if !attached && attach.is_some() {
            // Remove precisely the supplied legacy properties when migrating them.
            let remove = |c: &ColorChange| {
                if *c == ColorChange::Keep {
                    ColorChange::Keep
                } else {
                    ColorChange::Reset
                }
            };
            StyleChange {
                fill: remove(&patch.fill),
                stroke: remove(&patch.stroke),
            }
        } else {
            patch.clone()
        };
        let updated = apply_patch(props, &patch, use_here);
        if updated == props {
            continue;
        }
        if updated.is_empty() {
            delete.push(i);
        } else {
            edits.push(replacement(line.offset(directive.payload), updated));
        }
    }
    let add = apply_patch("", patch, true);
    if !add.is_empty() && !first && !has_attached {
        if let Some(i) = attach {
            let line = document.lines[i];
            // If a preceding indexed directive is deleted, its range ends exactly at this insertion.
            edits.push(replacement(
                line.start..line.start,
                format!("{}%% @style {add}\n", line.indent()),
            ));
        } else {
            edits.push(layout::insert(
                document,
                Kind::Style,
                &format!("{label} {add}"),
            )?);
        }
    }
    document.delete_lines(delete, &mut edits);
    Ok(edits)
}

fn reaches(patch: &StyleChange, got: Option<Style>) -> bool {
    let got = got.unwrap_or_default();
    let ok = |change: &ColorChange, value: Option<crate::Color>| {
        matches!(change, ColorChange::Keep | ColorChange::Reset)
            || matches!(change, ColorChange::Set(color) if Some(color) == value.as_ref())
    };
    ok(&patch.fill, got.fill) && ok(&patch.stroke, got.stroke)
}

pub(super) fn delete_statement(
    document: &Document<'_>,
    span: oxiuml_syntax::Span,
    range: std::ops::Range<usize>,
    delete: &mut Vec<usize>,
    edits: &mut Vec<TextEdit>,
) {
    let first = span.start.line - 1;
    let last = span.end.line - 1;
    let whole = document.source.as_str()[document.lines[first].start..range.start]
        .trim_matches(edge_space)
        .is_empty()
        && document.source.as_str()[range.end..document.lines[last].end()]
            .chars()
            .all(|c| c == ';' || edge_space(c));
    if whole {
        delete.extend(first..=last);
    } else {
        edits.push(replacement(range, ""));
    }
}

fn class_style(
    document: &Document<'_>,
    class: &ClassDiagram,
    name: &NodeName,
    patch: &StyleChange,
) -> Result<Vec<TextEdit>, SyncError> {
    let own = |style: &oxiuml_syntax::Style| {
        style.kind == StyleKind::Style && style.targets.contains(name)
    };
    let last = class.styles.iter().rposition(own);
    let mut append = !apply_patch("", patch, true).is_empty();
    if let Some(last) = last
        && append
    {
        let style = &class.styles[last];
        if let Some((_, props)) = class_style_parts(&style.text) {
            let updated = format!(
                "{}{}",
                &style.text[..props.start],
                apply_patch(&style.text[props], patch, true)
            );
            let resolved = class_colors(class.styles.iter().enumerate().map(|(i, s)| {
                (
                    s,
                    if i == last {
                        updated.as_str()
                    } else {
                        s.text.as_str()
                    },
                )
            }));
            append = !reaches(patch, resolved.get(name).cloned());
        }
    }
    let mut delete = Vec::new();
    let mut edits = Vec::new();
    for (i, style) in class.styles.iter().enumerate().filter(|(_, s)| own(s)) {
        let Some((_, props)) = class_style_parts(&style.text) else {
            continue;
        };
        let old = &style.text[props.clone()];
        let updated = apply_patch(old, patch, !append && last == Some(i));
        if updated == old {
            continue;
        }
        let range = document.check(style.range, &style.text)?;
        if updated.is_empty() {
            delete_statement(document, style.range, range, &mut delete, &mut edits);
        } else {
            edits.push(replacement(
                (range.start + props.start)..(range.start + props.end),
                updated,
            ));
        }
    }
    if append {
        let anchor = class
            .styles
            .iter()
            .rfind(|s| matches!(s.kind, StyleKind::Style | StyleKind::ClassDef));
        let i = if let Some(anchor) = anchor {
            document.check(anchor.range, &anchor.text)?;
            anchor.range.end.line - 1
        } else {
            document
                .body_lines()
                .rfind(|(_, line)| !line.text.trim_matches(edge_space).is_empty())
                .map(|(i, _)| i)
                .ok_or(SyncError::MissingDeclaration)?
        };
        let line = document.lines[i];
        let indent = if document.declaration() == Some(i) && anchor.is_none() {
            ""
        } else {
            line.indent()
        };
        let new = format!("{indent}style {name} {}", apply_patch("", patch, true));
        if delete.contains(&i) {
            delete.retain(|n| *n != i);
            edits.push(replacement(line.start..line.end(), new));
        } else {
            edits.push(line.after(&new));
        }
    }
    document.delete_lines(delete, &mut edits);
    Ok(edits)
}

pub(super) fn restyle(
    document: &Document<'_>,
    target: &Target,
    patch: &StyleChange,
) -> Result<Vec<TextEdit>, SyncError> {
    if [&patch.fill, &patch.stroke]
        .into_iter()
        .any(|c| matches!(c, ColorChange::Set(c) if !writable_color(c)))
    {
        return Err(SyncError::InvalidValue);
    }
    if patch == &StyleChange::default() {
        return Ok(Vec::new());
    }
    match target {
        Target::Class(name) if name_ok(name.as_str()) && !document.sequence() => {
            if mermaid_target(name.as_str()) {
                let Some(Diagram::Class(class)) = document.diagram() else {
                    return Err(SyncError::MissingDeclaration);
                };
                // Existing fallback comments override Mermaid colors. Remove only
                // properties supplied by this patch before writing the native form.
                let reset = |c: &ColorChange| {
                    if *c == ColorChange::Keep {
                        ColorChange::Keep
                    } else {
                        ColorChange::Reset
                    }
                };
                let removals = StyleChange {
                    fill: reset(&patch.fill),
                    stroke: reset(&patch.stroke),
                };
                let mut edits = comment_style(document, name.as_str(), &removals, None)?;
                edits.extend(class_style(document, class, name, patch)?);
                Ok(edits)
            } else {
                comment_style(document, name.as_str(), patch, None)
            }
        }
        Target::Participant(name) | Target::Lifeline(name)
            if name_ok(name.as_str()) && document.sequence() =>
        {
            let label = if matches!(target, Target::Lifeline(_)) {
                format!("lifeline:{name}")
            } else if sequence_key(name.as_str()).is_some()
                || name.as_str().starts_with("lifeline:")
            {
                return Err(SyncError::InvalidTarget);
            } else {
                name.to_string()
            };
            comment_style(document, &label, patch, None)
        }
        Target::Statement(key) => comment_style(document, &sequence_label(*key), patch, Some(*key)),
        Target::Relation(id) if crate::grammar::valid_id(id) && !document.sequence() => {
            comment_style(document, &id.to_string(), patch, None)
        }
        _ => Err(SyncError::InvalidTarget),
    }
}
