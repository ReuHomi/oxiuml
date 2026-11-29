use std::ops::Range;

use oxiuml_syntax::{Block, RelationEnd, RelationLine, Statement};

use crate::{
    Anchor, Color, DirectivePoint, DirectiveSize, FontSize, RelationId, Route, Side,
    StatementTarget, Style,
};

pub(crate) fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ')
}

pub(crate) fn edge_space(c: char) -> bool {
    space(c)
        || matches!(
            c,
            '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
}

pub(crate) fn name_ok(s: &str) -> bool {
    !s.is_empty() && !s.contains(edge_space)
}

pub(crate) fn signed(s: &str) -> Option<i32> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn unsigned(s: &str) -> Option<i32> {
    (!s.starts_with('-')).then(|| signed(s)).flatten()
}

fn positive(s: &str) -> Option<i32> {
    unsigned(s).filter(|&i| i > 0)
}

fn end(s: &str) -> Option<RelationEnd> {
    match s {
        "none" => Some(RelationEnd::None),
        "extension" => Some(RelationEnd::Extension),
        "composition" => Some(RelationEnd::Composition),
        "aggregation" => Some(RelationEnd::Aggregation),
        "dependency" => Some(RelationEnd::Dependency),
        _ => None,
    }
}

pub(crate) fn valid_id(id: &RelationId) -> bool {
    name_ok(id.from.as_str())
        && name_ok(id.to.as_str())
        && id.ordinal >= 0
        && id.from_end != RelationEnd::Lollipop
        && id.to_end != RelationEnd::Lollipop
}

fn relation_id(values: &[&str]) -> Option<RelationId> {
    let &[from, to, from_end, to_end, line, ordinal] = values else {
        return None;
    };
    let id = RelationId {
        from: from.into(),
        to: to.into(),
        from_end: end(from_end)?,
        to_end: end(to_end)?,
        line: match line {
            "solid" => RelationLine::Solid,
            "dotted" => RelationLine::Dotted,
            _ => return None,
        },
        ordinal: unsigned(ordinal)?,
    };
    valid_id(&id).then_some(id)
}

fn anchor(s: &str) -> Option<Anchor> {
    let (side, offset) = s.split_once(':')?;
    Some(Anchor {
        side: match side {
            "top" => Side::Top,
            "bottom" => Side::Bottom,
            "left" => Side::Left,
            "right" => Side::Right,
            _ => return None,
        },
        offset: unsigned(offset)?,
    })
}

fn bend(s: &&str) -> Option<DirectivePoint> {
    let (x, y) = s.split_once(',')?;
    Some(DirectivePoint {
        x: signed(x)?,
        y: signed(y)?,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Layout,
    Size,
    Font,
    Route,
    Style,
}

impl Kind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Layout => "layout",
            Self::Size => "size",
            Self::Font => "font",
            Self::Route => "route",
            Self::Style => "style",
        }
    }
}

#[derive(Debug)]
pub(crate) enum Key<'a> {
    Named(&'a str),
    Relation(RelationId),
    Attached,
}

#[derive(Debug)]
pub(crate) enum Value<'a> {
    Point(DirectivePoint),
    Size(DirectiveSize),
    Font(FontSize),
    Route(Route),
    Properties(&'a str),
}

#[derive(Debug)]
pub(crate) struct Directive<'a> {
    pub kind: Kind,
    pub key: Key<'a>,
    pub value: Value<'a>,
    /// Field byte ranges in the original line, excluding the directive keyword.
    pub fields: Vec<Range<usize>>,
    /// Properties or route data through the last non-edge-space character.
    pub payload: Range<usize>,
}

fn field_ranges(line: &str, body_at: usize) -> Vec<Range<usize>> {
    let mut at = body_at;
    line[body_at..]
        .split(space)
        .filter_map(|field| {
            let end = at + field.len();
            let range = at..end;
            at = end.saturating_add(1);
            (!field.is_empty()).then_some(range)
        })
        .collect()
}

pub(crate) fn syntax(line: &str) -> Option<(Kind, Vec<Range<usize>>, usize)> {
    let s = line.trim_matches(edge_space);
    let offset = line.len() - line.trim_start_matches(edge_space).len();
    let introducer = s.strip_prefix("%%")?;
    let directive = introducer.trim_start_matches(space);
    let n = directive.find(space)?;
    let kind = match &directive[..n] {
        "@layout" => Kind::Layout,
        "@size" => Kind::Size,
        "@font" => Kind::Font,
        "@route" => Kind::Route,
        "@style" => Kind::Style,
        _ => return None,
    };
    let end = offset + s.len();
    let fields = field_ranges(&line[..end], end - directive.len() + n);
    Some((kind, fields, end))
}

pub(crate) fn directive(line: &str, sequence: bool) -> Option<Directive<'_>> {
    let (kind, fields, end) = syntax(line)?;
    let words: Vec<_> = fields.iter().map(|r| &line[r.clone()]).collect();
    let named = |name: &str| name_ok(name);
    let (key, value, payload) = match (kind, words.as_slice()) {
        (Kind::Layout, &[name, x, y]) if named(name) => (
            Key::Named(name),
            Value::Point(DirectivePoint {
                x: signed(x)?,
                y: signed(y)?,
            }),
            1,
        ),
        (Kind::Size, &[name, w, h]) if named(name) => (
            Key::Named(name),
            Value::Size(DirectiveSize {
                width: positive(w)?.try_into().ok()?,
                height: positive(h)?.try_into().ok()?,
            }),
            1,
        ),
        (Kind::Font, &[name, n]) if named(name) => {
            (Key::Named(name), Value::Font(FontSize(positive(n)?)), 1)
        }
        (Kind::Font, [id @ .., n]) if !sequence => (
            Key::Relation(relation_id(id)?),
            Value::Font(FontSize(positive(n)?)),
            6,
        ),
        (Kind::Route, [id @ .., from, to]) if !sequence && id.len() == 6 => (
            Key::Relation(relation_id(id)?),
            Value::Route(Route {
                from: anchor(from)?,
                bends: vec![],
                to: anchor(to)?,
            }),
            6,
        ),
        (Kind::Route, [.., to]) if !sequence && words.len() > 8 => {
            let id = relation_id(&words[..6])?;
            let route = Route {
                from: anchor(words[6])?,
                bends: words[7..words.len() - 1]
                    .iter()
                    .map(bend)
                    .collect::<Option<_>>()?,
                to: anchor(to)?,
            };
            (Key::Relation(id), Value::Route(route), 6)
        }
        (Kind::Style, [first, ..]) => {
            // In the attached form an initial property key may be followed by spaced
            // punctuation. Indexed targets have a colon but not a CSS property key.
            let first_key = first.split_once(':').map_or(*first, |(key, _)| key);
            let attached = sequence
                && (matches!(first_key, "fill" | "stroke")
                    || (first.contains(':')
                        && !matches!(
                            first_key,
                            "lifeline" | "message" | "activation" | "frame" | "divider" | "note"
                        )));
            let relation = (!sequence && words.len() >= 7)
                .then(|| relation_id(&words[..6]))
                .flatten();
            let (key, n) = if let Some(id) = relation {
                (Key::Relation(id), 6)
            } else if attached {
                (Key::Attached, 0)
            } else if named(first) {
                (Key::Named(first), 1)
            } else {
                return None;
            };
            let props = &line[fields.get(n)?.start..end];
            (key, Value::Properties(props), n)
        }
        _ => return None,
    };
    let payload = fields.get(payload)?.start..end;
    Some(Directive {
        kind,
        key,
        value,
        fields,
        payload,
    })
}

pub(crate) fn sequence_key(word: &str) -> Option<StatementTarget> {
    let (kind, index) = word.split_once(':')?;
    if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let i = index.parse().ok()?;
    match kind {
        "message" => Some(StatementTarget::Message(i)),
        "activation" => Some(StatementTarget::Activation(i)),
        "frame" => Some(StatementTarget::Frame(i)),
        "divider" => Some(StatementTarget::Divider(i)),
        "note" => Some(StatementTarget::Note(i)),
        _ => None,
    }
}

pub(crate) fn statement_key(i: usize, statement: &Statement) -> Option<StatementTarget> {
    match statement {
        Statement::Message { to: Some(_), .. } => Some(StatementTarget::Message(i)),
        Statement::Activate { .. } => Some(StatementTarget::Activation(i)),
        Statement::BlockStart { block, .. } if *block != Block::Rect => {
            Some(StatementTarget::Frame(i))
        }
        Statement::BlockDivider { .. } => Some(StatementTarget::Divider(i)),
        Statement::Note { .. } => Some(StatementTarget::Note(i)),
        Statement::Message { to: None, .. }
        | Statement::BlockStart { .. }
        | Statement::Deactivate { .. }
        | Statement::BlockEnd { .. } => None,
    }
}

pub(crate) fn stroke_only(key: StatementTarget) -> bool {
    matches!(
        key,
        StatementTarget::Message(_) | StatementTarget::Divider(_)
    )
}

pub(crate) fn synthetic_activation(i: usize, statements: &[Statement]) -> bool {
    i.checked_sub(1)
        .and_then(|j| statements.get(j))
        .zip(statements.get(i))
        .is_some_and(|(previous, current)| {
            matches!(previous, Statement::Message { .. })
                && matches!(current, Statement::Activate { .. })
                && previous.span() == current.span()
        })
}

pub(crate) fn color(value: &str) -> Color {
    let lower = value.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#')
        && hex.len() == 3
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let expanded: String = hex.chars().flat_map(|c| [c, c]).collect();
        return Color(format!("#{expanded}"));
    }
    Color(match lower.as_str() {
        "dark_gray" | "darkgrey" => "darkgray".into(),
        "light_gray" | "lightgrey" => "lightgray".into(),
        "grey" => "gray".into(),
        _ => lower,
    })
}

pub(crate) fn writable_color(color: &Color) -> bool {
    let s = color.as_str();
    s.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit()))
        || s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && s.bytes().all(|c| c.is_ascii_alphabetic() || c == b'_')
}

pub(crate) fn legacy_color(color: &Color) -> bool {
    let s = color.as_str();
    if matches!(
        s,
        "red"
            | "green"
            | "blue"
            | "yellow"
            | "magenta"
            | "white"
            | "black"
            | "orange"
            | "cyan"
            | "darkgray"
            | "gray"
            | "lightgray"
            | "pink"
            | "transparent"
            | "none"
    ) {
        return true;
    }
    let (negative, number) = s
        .strip_prefix('-')
        .map_or((false, s.strip_prefix('+').unwrap_or(s)), |n| (true, n));
    let (radix, digits) = if let Some(hex) = number
        .strip_prefix('#')
        .or_else(|| number.strip_prefix("0x"))
    {
        (16, hex)
    } else if let Some(octal) = number.strip_prefix('0').filter(|n| !n.is_empty()) {
        (8, octal)
    } else {
        (10, number)
    };
    if digits.starts_with(['+', '-']) {
        return false;
    }
    let limit = u32::from(negative) + i32::MAX.unsigned_abs();
    u32::from_str_radix(digits, radix).is_ok_and(|n| n <= limit)
}

pub(crate) fn properties(text: &str, strict: bool, line_only: bool) -> Style {
    let mut style = Style::default();
    for item in text.split(',') {
        let Some((key, value)) = item.split_once(':') else {
            continue;
        };
        let value = color(value.trim());
        if value.as_str().is_empty() || strict && !legacy_color(&value) {
            continue;
        }
        match key.trim() {
            "fill" if !line_only => style.fill = Some(value),
            "stroke" => style.stroke = Some(value),
            _ => {}
        }
    }
    style
}

pub(crate) fn class_style_parts(text: &str) -> Option<(Range<usize>, Range<usize>)> {
    let trimmed = text.trim_end_matches(edge_space);
    let trimmed = trimmed
        .strip_suffix(';')
        .unwrap_or(trimmed)
        .trim_end_matches(edge_space);
    let fields = field_ranges(trimmed, 0);
    Some((fields.get(1)?.clone(), fields.get(2)?.start..trimmed.len()))
}

pub(crate) fn mermaid_target(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !matches!(
            name,
            "style"
                | "classDef"
                | "classDiagram"
                | "namespace"
                | "class"
                | "cssClass"
                | "callback"
                | "link"
                | "click"
                | "note"
                | "href"
                | "call"
                | "_self"
                | "_blank"
                | "_parent"
                | "_top"
                | "o"
        )
}
