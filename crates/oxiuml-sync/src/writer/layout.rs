use crate::grammar::{self, Key, Kind, Value};
use crate::{Change, FontSize, SyncError, Target, TextEdit};

use super::{Document, replacement};

pub(super) fn insert(
    document: &Document<'_>,
    kind: Kind,
    payload: &str,
) -> Result<TextEdit, SyncError> {
    let matches = |wanted| {
        document
            .directives()
            .rfind(|(_, _, d)| d.kind == wanted)
            .map(|(i, _, _)| i)
    };
    let anchor = matches(kind)
        .or_else(|| {
            (kind != Kind::Layout)
                .then(|| {
                    document.body_lines().rev().find_map(|(i, line)| {
                        let (tag, fields, _) = grammar::syntax(line.text)?;
                        let layout_syntax = tag == Kind::Layout
                            && fields.len() == 3
                            && fields[1..]
                                .iter()
                                .all(|r| numeral(&line.text[r.clone()], true));
                        let other_syntax = tag == Kind::Size
                            && fields.len() == 3
                            && fields[1..]
                                .iter()
                                .all(|r| numeral(&line.text[r.clone()], false))
                            || tag == Kind::Font
                                && fields.len() == 2
                                && numeral(&line.text[fields[1].clone()], false);
                        let valid_box = matches!(tag, Kind::Size | Kind::Font)
                            && grammar::directive(line.text, document.sequence()).is_some();
                        (layout_syntax
                            || valid_box
                            || matches!(kind, Kind::Route | Kind::Style) && other_syntax)
                            .then_some(i)
                    })
                })
                .flatten()
        })
        .or_else(|| document.declaration())
        .ok_or(SyncError::MissingDeclaration)?;
    Ok(document.lines[anchor].after(&format!("%% @{} {payload}", kind.label())))
}

fn numeral(s: &str, signed: bool) -> bool {
    let digits = if signed {
        s.strip_prefix('-').unwrap_or(s)
    } else {
        s
    };
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

type LayoutEdit<'a> = (
    Kind,
    Option<&'a oxiuml_syntax::NodeName>,
    Option<&'a crate::RelationId>,
    Vec<String>,
);

fn parts(sequence: bool, change: &Change) -> Result<LayoutEdit<'_>, SyncError> {
    Ok(match change {
        Change::Moved(name, point) => (
            Kind::Layout,
            Some(name),
            None,
            vec![point.x.to_string(), point.y.to_string()],
        ),
        Change::Resized(name, size) => {
            if ![size.width, size.height]
                .iter()
                .all(|n| (1..=i32::MAX.unsigned_abs()).contains(n))
            {
                return Err(SyncError::InvalidValue);
            }
            (
                Kind::Size,
                Some(name),
                None,
                vec![size.width.to_string(), size.height.to_string()],
            )
        }
        Change::FontChanged(target, font) => {
            if font.0 <= 0 {
                return Err(SyncError::InvalidValue);
            }
            let values = if *font == FontSize::default() {
                vec![]
            } else {
                vec![font.0.to_string()]
            };
            match target {
                Target::Class(name) if !sequence => (Kind::Font, Some(name), None, values),
                Target::Participant(name) if sequence => (Kind::Font, Some(name), None, values),
                Target::Relation(id) if !sequence => (Kind::Font, None, Some(id), values),
                _ => return Err(SyncError::InvalidTarget),
            }
        }
        Change::Rerouted(id, route) => {
            if route.from.offset < 0 || route.to.offset < 0 {
                return Err(SyncError::InvalidValue);
            }
            if sequence {
                return Err(SyncError::InvalidTarget);
            }
            (Kind::Route, None, Some(id), vec![route.to_string()])
        }
        Change::RouteReset(id) => (Kind::Route, None, Some(id), vec![]),
        Change::Restyled(..) | Change::Renamed(..) | Change::TextEdited(_) => {
            return Err(SyncError::InvalidTarget);
        }
    })
}

/// Whether [`change`] plans this edit. It must not use spans of the parsed model.
pub(super) fn handles(change: &Change) -> bool {
    matches!(
        change,
        Change::Moved(..)
            | Change::Resized(..)
            | Change::FontChanged(..)
            | Change::Rerouted(..)
            | Change::RouteReset(..)
    )
}

pub(super) fn change(document: &Document<'_>, change: &Change) -> Result<Vec<TextEdit>, SyncError> {
    let (kind, name, id, values) = parts(document.sequence(), change)?;
    if name.is_some_and(|n| !grammar::name_ok(n.as_str()))
        || id.is_some_and(|id| !grammar::valid_id(id))
    {
        return Err(SyncError::InvalidTarget);
    }
    let mut matching = document.directives().filter(|(_, _, d)| {
        d.kind == kind
            && match &d.key {
                Key::Named(key) => name.is_some_and(|name| name.as_str() == *key),
                Key::Relation(key) => id == Some(key),
                Key::Attached => false,
            }
    });
    if values.is_empty() {
        let mut edits = Vec::new();
        document.delete_lines(matching.map(|(i, _, _)| i).collect(), &mut edits);
        return Ok(edits);
    }
    if let Some((_, line, old)) = matching.next() {
        if let Value::Route(_) = old.value {
            let range = old.fields[0].start..old.payload.end;
            let id = id.ok_or(SyncError::InvalidTarget)?;
            return Ok(vec![replacement(
                line.offset(range),
                format!("{id} {}", values[0]),
            )]);
        }
        let start = if id.is_some() { 6 } else { 1 };
        return Ok(old
            .fields
            .into_iter()
            .skip(start)
            .zip(values)
            .map(|(r, text)| replacement(line.offset(r), text))
            .collect());
    }
    let key = name.map_or_else(
        || id.map_or_else(String::new, ToString::to_string),
        ToString::to_string,
    );
    Ok(vec![insert(
        document,
        kind,
        &format!("{key} {}", values.join(" ")),
    )?])
}
