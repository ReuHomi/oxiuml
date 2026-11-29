use super::adapter::ClassFacts;
use super::source::{Lexeme, bare, unquoted};
use super::{
    ClassDiagram, ClassRange, Direction, Member, MemberKind, Namespace, NodeName, Result, Source,
    Span, Style, StyleKind, UnsupportedFeature, Visibility, alignment_error,
};
use std::collections::HashMap;

pub(super) fn project<'a>(
    source: &Source<'a>,
    model: ClassFacts,
    lines: impl Iterator<Item = Lexeme<'a>>,
) -> Result<ClassDiagram> {
    let mut out = ClassDiagram::default();
    let mut class_source: HashMap<&str, (ClassRange, Vec<Member>)> = HashMap::new();
    let mut relations = Vec::new();
    let mut scopes = Vec::new();

    for item in lines.flat_map(chunks) {
        let (keyword, args) = item.word();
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
                Some(Scope::Namespace { name, start }) if scopes.is_empty() => {
                    out.namespaces.push(Namespace {
                        name,
                        range: source.range(source.span(start, item.end())),
                    });
                }
                Some(Scope::Metadata | Scope::Namespace { .. }) | None => {}
            }
        } else if matches!(scopes.last(), Some(Scope::Metadata)) {
            // Accessibility descriptions are outside the schema-1 model.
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
                    let range = &mut class_source.entry(name).or_default().0;
                    out.styles
                        .extend(declaration(source, item, name, after_name, range));
                    if item.text.ends_with('{') {
                        scopes.push(Scope::Class { name, start: item });
                    }
                }
                "namespace" if item.text.ends_with('{') => scopes.push(Scope::Namespace {
                    name: class_name(args).0.into(),
                    start: item.start,
                }),
                "direction" => out.direction = out.direction.or(direction(args.text)),
                "style" | "classDef" | "cssClass" => {
                    out.styles.push(style(source, item, keyword.text, args));
                }
                "note" | "click" | "link" | "callback" => {
                    out.unsupported.push(source.unsupported(
                        if keyword.text == "note" {
                            UnsupportedFeature::Note
                        } else {
                            UnsupportedFeature::Click
                        },
                        item,
                    ));
                }
                _ if item.text.starts_with("accTitle") || item.text.starts_with("accDescr") => {
                    if item.text.ends_with('{') {
                        scopes.push(Scope::Metadata);
                    }
                }
                _ if item.text.starts_with("<<") => {}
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
                        relations.push(relation_range(source, item));
                    }
                }
            }
        }
    }
    locate_classes(&mut out, model, class_source, relations)?;
    Ok(out)
}

fn direction(text: &str) -> Option<Direction> {
    Some(match text {
        "TB" => Direction::Tb,
        "BT" => Direction::Bt,
        "LR" => Direction::Lr,
        "RL" => Direction::Rl,
        _ => return None,
    })
}

fn locate_classes(
    out: &mut ClassDiagram,
    model: ClassFacts,
    mut class_source: HashMap<&str, (ClassRange, Vec<Member>)>,
    relations: Vec<Span>,
) -> Result<()> {
    out.classes = model
        .nodes
        .into_iter()
        .map(|mut node| {
            let (range, members) = class_source.remove(node.name.as_str()).unwrap_or_default();
            node.declared = range.head.is_some();
            node.range = range;
            node.members = members;
            node
        })
        .collect();
    if model.relations.len() != relations.len() {
        return Err(alignment_error());
    }
    out.relations = model
        .relations
        .into_iter()
        .zip(relations)
        .enumerate()
        .map(|(index, (fact, range))| fact.locate(index, range))
        .collect();
    Ok(())
}

fn declaration(
    source: &Source<'_>,
    item: Lexeme<'_>,
    name: &str,
    after_name: Lexeme<'_>,
    range: &mut ClassRange,
) -> Option<Style> {
    let after_head = if after_name.text.starts_with('[') {
        unquoted(after_name.text)
            .find(|&(_, ch)| ch == ']')
            .map_or(after_name, |(i, _)| after_name.split(i + 1).1.trim())
    } else {
        after_name
    };
    let head = source.span(item.start, after_head.start).trim();
    if range.head.is_none() {
        // Jison's GENERICTYPE span ends before the closing tilde.
        let head_end = head.end() - usize::from(head.text.ends_with(['~', '`']));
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
        return Some(Style {
            kind: StyleKind::CssClass,
            targets: vec![name.into()],
            style_name: Some(value.text.into()),
            text: source.span(after_head.start, value.end()).text.into(),
            range: source.range(source.span(after_head.start, value.end())),
        });
    }
    None
}

// Jison ranges start or end at the literal lexer token, not the ignored backtick.
fn relation_range(source: &Source<'_>, item: Lexeme<'_>) -> Span {
    let labeled = unquoted(item.text).any(|(_, ch)| ch == ':');
    let start = item.start + usize::from(item.text.starts_with('`'));
    let end = item.end() - usize::from(!labeled && item.text.ends_with(['`', '~']));
    source.range(source.span(start, end))
}

enum Scope<'a> {
    Class { name: &'a str, start: Lexeme<'a> },
    Namespace { name: NodeName, start: usize },
    Metadata,
}

// Split structural punctuation, but leave quoted labels and inline member/relationship text opaque.
fn chunks(line: Lexeme<'_>) -> Vec<Lexeme<'_>> {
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

fn class_name(item: Lexeme<'_>) -> (&str, Lexeme<'_>) {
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

fn style(source: &Source<'_>, item: Lexeme<'_>, keyword: &str, args: Lexeme<'_>) -> Style {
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

fn member(text: &str, range: Span) -> Member {
    Member {
        kind: if text.contains('(') {
            MemberKind::Method
        } else {
            MemberKind::Field
        },
        visibility: match text.as_bytes().first() {
            Some(b'+') => Visibility::Public,
            Some(b'-') => Visibility::Private,
            Some(b'#') => Visibility::Protected,
            Some(b'~') => Visibility::Package,
            _ => Visibility::Unspecified,
        },
        text: text.into(),
        range,
    }
}
