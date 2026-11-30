use crate::panel::{Format, Line};

use super::separator;

const LITERAL: &str = "\\!";

pub(super) fn parse_line(raw: &str, relation: bool) -> Line {
    let styled = if relation && !raw.starts_with(LITERAL) {
        relation_arrows(raw)
    } else {
        raw.into()
    };
    let mut raw: &str = &styled;
    let mut format = Format::default();
    while let Some(mark) = raw.chars().next().filter(|c| matches!(c, '_' | '*' | '/')) {
        let Some(inner) = raw
            .strip_prefix(mark)
            .and_then(|s| s.strip_suffix(mark))
            .filter(|s| !s.is_empty())
        else {
            break;
        };
        match mark {
            '_' => format.underline = true,
            '*' => format.bold = true,
            '/' => format.italic = true,
            _ => {}
        }
        raw = inner;
    }
    let text = raw
        .strip_prefix(LITERAL)
        .map_or_else(|| read_angles(raw), read_literal);
    Line::Text { text, format }
}

pub(super) fn write_line(text: &str, format: Format, relation: bool) -> String {
    let styled = wrap(&write_angles(text), format);
    // Keep UMLet spelling when it can carry the typed line exactly. If not,
    // use the codec's literal form rather than adding visible guard spaces.
    let reserved = styled.starts_with("//")
        || (!relation && separator(&styled).is_some())
        || styled.split_once('=').is_some_and(|(key, _)| {
            matches!(
                key,
                "lt" | "bg" | "fg" | "fontsize" | "layer" | "group" | "halign" | "valign"
            ) || (relation && matches!(key, "m1" | "m2"))
        });
    if !reserved
        && !styled.contains(['\r', '\n'])
        && parse_line(&styled, relation)
            == (Line::Text {
                text: text.into(),
                format,
            })
    {
        styled
    } else {
        wrap(&write_literal(text), format)
    }
}

fn wrap(text: &str, format: Format) -> String {
    let marks: String = [
        ('_', format.underline),
        ('*', format.bold),
        ('/', format.italic),
    ]
    .into_iter()
    .filter_map(|(mark, enabled)| enabled.then_some(mark))
    .collect();
    let closes: String = marks.chars().rev().collect();
    format!("{marks}{text}{closes}")
}

fn relation_arrows(raw: &str) -> String {
    let mut output = if let Some(rest) = raw.strip_prefix("< ") {
        format!("◄ {rest}")
    } else {
        raw.into()
    };
    for (token, symbol) in [(" >", '►'), (" ^", '▲'), (" v", '▼')] {
        if output.ends_with(token) {
            output.pop();
            output.push(symbol);
            break;
        }
    }
    output
}

fn read_angles(mut input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("\\<<") {
            output.push_str("<<");
            input = rest;
        } else if let Some(rest) = input.strip_prefix("\\>>") {
            output.push_str(">>");
            input = rest;
        } else if let Some(rest) = input.strip_prefix("<<") {
            output.push('«');
            input = rest;
        } else if let Some(rest) = input.strip_prefix(">>") {
            output.push('»');
            input = rest;
        } else if let Some(ch) = input.chars().next() {
            output.push(ch);
            input = &input[ch.len_utf8()..];
        }
    }
    output
}

fn write_angles(text: &str) -> String {
    text.replace("<<", "\\<<")
        .replace(">>", "\\>>")
        .replace('«', "<<")
        .replace('»', ">>")
}

pub(super) fn parse_end(raw: &str) -> String {
    if let Some(literal) = raw.strip_prefix(LITERAL) {
        return read_literal(literal);
    }
    let mut input = raw;
    let mut output = String::with_capacity(raw.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("\\\\n") {
            output.push_str("\\n");
            input = rest;
        } else if let Some(rest) = input.strip_prefix("\\n") {
            output.push('\n');
            input = rest;
        } else if let Some(ch) = input.chars().next() {
            output.push(ch);
            input = &input[ch.len_utf8()..];
        }
    }
    read_angles(&output)
}

pub(super) fn write_end(text: &str) -> String {
    let raw = write_angles(text)
        .replace("\\n", "\\\\n")
        .replace('\n', "\\n");
    if !raw.contains('\r') && parse_end(&raw) == text {
        raw
    } else {
        write_literal(text)
    }
}

fn write_literal(text: &str) -> String {
    format!(
        "{LITERAL}{}",
        text.replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}

fn read_literal(input: &str) -> String {
    let mut text = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        let escaped = if ch == '\\' {
            match chars.peek() {
                Some('\\') => Some('\\'),
                Some('n') => Some('\n'),
                Some('r') => Some('\r'),
                _ => None,
            }
        } else {
            None
        };
        if let Some(escaped) = escaped {
            chars.next();
            text.push(escaped);
        } else {
            text.push(ch);
        }
    }
    text
}
