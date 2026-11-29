use super::source::{Span, bare, unquoted};
use super::*;
use merman_model::families::class::ClassDiagramModel;
use std::collections::HashMap;

pub(super) fn project<'a>(
    source: &Source<'a>,
    model: ClassDiagramModel,
    lines: impl Iterator<Item = Span<'a>>,
) -> Result<(ClassDiagram, Vec<Unsupported>)> {
    let mut out = ClassDiagram::default();
    let mut unsupported = Vec::new();
    let mut class_source: HashMap<&str, (ClassRange, Vec<Member>)> = HashMap::new();
    let mut relations = Vec::new();
    let mut scopes = Vec::new();

    for item in lines.flat_map(chunks) {
        let (keyword, args) = item.word();
        let body = matches!(scopes.last(), Some(Scope::Class { .. }));
        if item.text == "}" {
            match scopes.pop() {
                Some(Scope::Class { name, start }) => {
                    let range = &mut class_source.entry(name).or_default().0;
                    if range
                        .head
                        .is_some_and(|head| head.start.offset == source.range(start).start.offset)
                    {
                        range.statement = Some(source.range(source.span(start.start, item.end())));
                    }
                }
                Some(Scope::Namespace { name, start }) => {
                    out.namespaces.push(Namespace {
                        name,
                        range: source.range(source.span(start, item.end())),
                    });
                }
                Some(Scope::Metadata) | None => {}
            }
        } else if matches!(scopes.last(), Some(Scope::Metadata)) {
            continue;
        } else if let Some(Scope::Class { name, .. }) = scopes.last() {
            class_source
                .entry(name)
                .or_default()
                .1
                .push(member(item.text, source.range(item)));
        } else {
            match keyword.text {
                "class" => {
                    let (name, after_name) = class_name(args);
                    let after_head = if after_name.text.starts_with('[') {
                        unquoted(after_name.text)
                            .find(|&(_, ch)| ch == ']')
                            .map_or(after_name, |(i, _)| after_name.split(i + 1).1.trim())
                    } else {
                        after_name
                    };
                    let head = source.span(item.start, after_head.start).trim();
                    let range = &mut class_source.entry(name).or_default().0;
                    if range.head.is_none() {
                        // Jison's GENERICTYPE span ends before the closing tilde.
                        let head_end = head.end() - usize::from(head.text.ends_with('~'));
                        let head_range = source.range(source.span(head.start, head_end));
                        range.head = Some(head_range);
                        range.statement = Some(if after_head.text.is_empty() {
                            head_range
                        } else {
                            source.range(item)
                        });
                    }
                    if let Some(style) = after_head.after(":::") {
                        let value = style
                            .split(
                                style
                                    .text
                                    .find(|c: char| c.is_whitespace() || c == '{')
                                    .unwrap_or(style.text.len()),
                            )
                            .0;
                        out.styles.push(Style {
                            kind: StyleKind::CssClass,
                            targets: vec![name.into()],
                            style_name: Some(value.text.into()),
                            text: source.span(after_head.start, value.end()).text.into(),
                            range: source.range(source.span(after_head.start, value.end())),
                        });
                    }
                    if item.text.ends_with('{') {
                        scopes.push(Scope::Class { name, start: item });
                    }
                }
                "namespace" if item.text.ends_with('{') => {
                    let (id, _) = class_name(args);
                    let name = match scopes.last() {
                        Some(Scope::Namespace { name, .. }) => format!("{name}.{id}"),
                        _ => id.into(),
                    };
                    scopes.push(Scope::Namespace {
                        name,
                        start: item.start,
                    });
                }
                "direction" => {
                    let direction = match args.text {
                        "TB" => Some("TB"),
                        "BT" => Some("BT"),
                        "LR" => Some("LR"),
                        "RL" => Some("RL"),
                        _ => None,
                    };
                    out.direction = out.direction.or(direction);
                }
                "style" | "classDef" | "cssClass" => {
                    out.styles.push(style(source, item, keyword.text, args))
                }
                "note" | "click" | "link" | "callback" => {
                    unsupported.push(source.unsupported(
                        if keyword.text == "note" {
                            "note"
                        } else {
                            "click"
                        },
                        item,
                    ));
                }
                _ if item.text.starts_with("accTitle")
                    || item.text.starts_with("accDescr")
                    || item.text.starts_with("<<") => {}
                _ => {
                    let (name, after_name) = class_name(item);
                    if let Some(text) = after_name.after(":") {
                        class_source
                            .entry(name)
                            .or_default()
                            .1
                            .push(member(text.text, source.range(item)));
                    } else if unquoted(after_name.text)
                        .take_while(|&(_, c)| c != ':')
                        .any(|(i, _)| {
                            let rest = &after_name.text[i..];
                            rest.starts_with("--") || rest.starts_with("..")
                        })
                    {
                        relations.push(source.range(item));
                    }
                }
            }
        }
        // Struct opens outside the recognized class/namespace/member productions are metadata.
        if !body
            && item.text.ends_with('{')
            && (item.text.starts_with("accDescr") || item.text.starts_with("accTitle"))
        {
            scopes.push(Scope::Metadata);
        }
    }
    out.namespaces.sort_by_key(|n| n.range.start.offset);

    for (_, node) in model.classes {
        let name = restore_entities(&node.id);
        let (range, members) = class_source.remove(name.as_str()).unwrap_or_default();
        out.classes.push(Class {
            name,
            label: restore_entities(&node.label),
            generic: nonempty(&node.type_param),
            annotations: node
                .annotations
                .iter()
                .map(|a| restore_entities(a))
                .collect(),
            namespace: node.parent.map(|p| restore_entities(&p)),
            declared: range.head.is_some(),
            range,
            members,
        });
    }
    if model.relations.len() != relations.len() {
        return Err(diagnostic(
            "Could not recover source ranges for all class relations",
        ));
    }
    let endpoint = |id: &str, end| {
        if end == RelationEnd::Lollipop
            && let Some(i) = model.interfaces.iter().find(|i| i.id == id)
        {
            return restore_entities(&i.label);
        }
        restore_entities(id)
    };
    for (index, (relation, range)) in model.relations.into_iter().zip(relations).enumerate() {
        let from_end = relation_end(relation.relation.type1);
        let to_end = relation_end(relation.relation.type2);
        out.relations.push(Relation {
            index,
            from: endpoint(&relation.id1, from_end),
            to: endpoint(&relation.id2, to_end),
            from_end,
            to_end,
            line: if relation.relation.line_type == 1 {
                RelationLine::Dotted
            } else {
                RelationLine::Solid
            },
            label: nonempty(&relation.title),
            from_cardinality: relation
                .relation_title_1
                .as_deref()
                .filter(|&c| c != "none")
                .and_then(nonempty),
            to_cardinality: relation
                .relation_title_2
                .as_deref()
                .filter(|&c| c != "none")
                .and_then(nonempty),
            range,
        });
    }
    Ok((out, unsupported))
}

enum Scope<'a> {
    Class { name: &'a str, start: Span<'a> },
    Namespace { name: String, start: usize },
    Metadata,
}

// Split structural punctuation, but leave quoted labels and inline member/relationship text opaque.
fn chunks(line: Span<'_>) -> Vec<Span<'_>> {
    let mut result = Vec::new();
    let mut start = 0;
    for (i, ch) in unquoted(line.text) {
        match ch {
            '{' if matches!(
                line.text[start..i].split_whitespace().next(),
                Some("class" | "namespace" | "accDescr" | "accTitle")
            ) =>
            {
                result.push(line.split(i + 1).0.split(start).1.trim());
                start = i + 1;
            }
            '}' | ';' => {
                let before = line.split(i).0.split(start).1.trim();
                if !before.text.is_empty() {
                    result.push(before);
                }
                if ch == '}' {
                    result.push(line.split(i + 1).0.split(i).1);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = line.split(start).1.trim();
    if !tail.text.is_empty() {
        let tail = if matches!(tail.word().0.text, "style" | "classDef") && tail.text.ends_with(';')
        {
            tail.split(tail.text.len() - 1).0.trim()
        } else {
            tail
        };
        result.push(tail);
    }
    result
}

fn class_name(item: Span<'_>) -> (&str, Span<'_>) {
    let end = item
        .text
        .strip_prefix('`')
        .and_then(|s| s.find('`'))
        .map_or_else(
            || {
                item.text
                    .char_indices()
                    .find(|&(i, c)| {
                        let suffix = &item.text[i..];
                        c.is_whitespace()
                            || matches!(
                                c,
                                '~' | '[' | ':' | '<' | '>' | '*' | '(' | '{' | '}' | '"' | '#'
                            )
                            || suffix.starts_with("--")
                            || suffix.starts_with("..")
                            || suffix.starts_with("o--")
                            || suffix.starts_with("o..")
                    })
                    .map_or(item.text.len(), |(i, _)| i)
            },
            |i| i + 2,
        );
    let (name, rest) = item.split(end);
    // A generic suffix is part of the declaration head, not part of its identity.
    let rest = if let Some(generic) = rest.text.strip_prefix('~') {
        let end = generic
            .find(['[', '{', ':', '<', '>', '"'])
            .unwrap_or(generic.len());
        generic[..end]
            .rfind('~')
            .map_or(rest, |i| rest.split(i + 2).1)
    } else {
        rest
    };
    (bare(name.text, '`'), rest.trim())
}

fn style(source: &Source<'_>, item: Span<'_>, keyword: &str, args: Span<'_>) -> Style {
    let kind = match keyword {
        "style" => StyleKind::Style,
        "classDef" => StyleKind::ClassDef,
        _ => StyleKind::CssClass,
    };
    let (targets, style_name) = if keyword == "cssClass" {
        let (targets, value) = args
            .text
            .rsplit_once(char::is_whitespace)
            .unwrap_or((args.text, ""));
        (bare(targets.trim(), '"'), Some(value.into()))
    } else {
        (args.word().0.text, None)
    };
    Style {
        kind,
        targets: targets.split(',').map(|t| t.trim().into()).collect(),
        style_name,
        text: item.text.into(),
        range: source.range(item),
    }
}

fn member(text: &str, range: Range) -> Member {
    Member {
        kind: if text.contains('(') {
            MemberKind::Method
        } else {
            MemberKind::Field
        },
        visibility: text
            .chars()
            .next()
            .filter(|&c| "+-#~".contains(c))
            .map(|c| c.to_string())
            .unwrap_or_default(),
        text: text.into(),
        range,
    }
}

fn relation_end(end: i32) -> RelationEnd {
    match end {
        0 => RelationEnd::Aggregation,
        1 => RelationEnd::Extension,
        2 => RelationEnd::Composition,
        3 => RelationEnd::Dependency,
        4 => RelationEnd::Lollipop,
        _ => RelationEnd::None,
    }
}

fn nonempty(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| restore_entities(s))
}
