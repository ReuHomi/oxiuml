use std::fmt::{self, Display, Formatter};

use crate::element::ElementKind;

use super::{
    ArrowEnd, Color, FontSize, GroupName, HorizontalAlign, Line, LineStyle, Panel, UmletColor,
    VerticalAlign,
};

mod text;

impl Panel {
    /// Read the supported `UMLet` panel facets for `kind`.
    ///
    /// Lines are LF or CRLF. Comments are omitted; known settings are processed
    /// in source order, independently of the position of visible text. An
    /// unsupported facet or value has no typed effect and remains visible text.
    #[must_use]
    pub fn parse_umlet(kind: ElementKind, input: &str) -> Self {
        let mut panel = Self::for_kind(kind);
        if input.is_empty() {
            return panel;
        }
        let relation = kind == ElementKind::Relation;
        let mut inherited = Vec::new();
        for raw in input.split('\n') {
            let raw = raw.strip_suffix('\r').unwrap_or(raw);
            if raw.starts_with("//") || panel.read_setting(raw, relation) {
                continue;
            }
            if !relation {
                if raw == "-" {
                    inherited.push(panel.lines.len());
                }
                if let Some(style) = separator(raw) {
                    panel.lines.push(Line::Separator(style));
                    continue;
                }
            }
            panel.lines.push(text::parse_line(raw, relation));
        }
        for i in inherited {
            panel.lines[i] = Line::Separator(panel.line);
        }
        panel
    }

    /// Write canonical reference text for this kind's applicable settings.
    ///
    /// Normalizations: LF endings, no comments, one value per setting, default
    /// layer omitted, lowercase six-digit RGB or canonical named colors,
    /// normalized size notation, `--` for explicit solid separators, and fixed
    /// setting/format-marker order. Relations write `lt=`, then endpoint text,
    /// then central labels. Other common settings follow the visible lines.
    ///
    /// `\!` is a test-codec escape for typed text with no exact literal `UMLet`
    /// spelling, such as a plain `fg=red` label or formatted empty text. In
    /// that literal form, `\\`, `\n`, and `\r` encode backslash, LF, and CR.
    #[must_use]
    pub fn to_umlet(&self, kind: ElementKind) -> String {
        let relation = kind == ElementKind::Relation;
        let mut raw = Vec::new();
        if relation {
            let start = end_token(self.start, &START_MARKS);
            let end = end_token(self.end, &END_MARKS);
            raw.push(format!("lt={start}{}{end}", stroke_token(self.line)));
            for (key, end_text) in [("m1", &self.m1), ("m2", &self.m2)] {
                if let Some(end_text) = end_text {
                    raw.push(format!("{key}={}", text::write_end(end_text)));
                }
            }
        }
        for line in &self.lines {
            raw.push(match line {
                Line::Text { text, format } => text::write_line(text, *format, relation),
                Line::Separator(style) => format!("-{}", stroke_token(*style)),
            });
        }
        if !relation && self.line != LineStyle::Solid {
            push_setting(&mut raw, "lt", stroke_token(self.line));
        }
        if let Some(color) = self.bg {
            push_setting(&mut raw, "bg", color);
        }
        if let Some(color) = self.fg {
            push_setting(&mut raw, "fg", color);
        }
        if let Some(size) = self.font_size {
            push_setting(&mut raw, "fontsize", size.get());
        }
        if self.layer != i32::from(relation) {
            push_setting(&mut raw, "layer", self.layer);
        }
        if let Some(align) = self.halign {
            push_setting(
                &mut raw,
                "halign",
                match align {
                    HorizontalAlign::Left => "left",
                    HorizontalAlign::Center => "center",
                    HorizontalAlign::Right => "right",
                },
            );
        }
        if let Some(align) = self.valign {
            push_setting(
                &mut raw,
                "valign",
                match align {
                    VerticalAlign::Top => "top",
                    VerticalAlign::Center => "center",
                    VerticalAlign::Bottom => "bottom",
                },
            );
        }
        if let Some(group) = &self.group {
            push_setting(&mut raw, "group", group.as_str());
        }
        if raw.len() == 1 && raw[0].is_empty() {
            return "\\!".into();
        }
        raw.join("\n")
    }

    fn read_setting(&mut self, raw: &str, relation: bool) -> bool {
        let Some((key, value)) = raw.split_once('=') else {
            return false;
        };
        match key {
            "lt" if relation => {
                let Some((start, line, end)) = relation_stroke(value) else {
                    return false;
                };
                (self.start, self.line, self.end) = (start, line, end);
            }
            "lt" => {
                let Some(line) = stroke(value) else {
                    return false;
                };
                self.line = line;
            }
            "bg" | "fg" => {
                let Some(color) = (if key == value {
                    Some(None)
                } else {
                    parse_color(value).map(Some)
                }) else {
                    return false;
                };
                if key == "bg" {
                    self.bg = color;
                } else {
                    self.fg = color;
                }
            }
            "fontsize" => {
                let Some(size) = value.trim().parse().ok().and_then(FontSize::new) else {
                    return false;
                };
                self.font_size = Some(size);
            }
            "layer" => {
                let Ok(layer) = value.trim().parse() else {
                    return false;
                };
                self.layer = layer;
            }
            "group" => {
                let Some(group) = GroupName::new(value) else {
                    return false;
                };
                self.group = Some(group);
            }
            "m1" if relation => self.m1 = Some(text::parse_end(value)),
            "m2" if relation => self.m2 = Some(text::parse_end(value)),
            "halign" => {
                self.halign = Some(match value {
                    "left" => HorizontalAlign::Left,
                    "center" => HorizontalAlign::Center,
                    "right" => HorizontalAlign::Right,
                    _ => return false,
                });
            }
            "valign" => {
                self.valign = Some(match value {
                    "top" => VerticalAlign::Top,
                    "center" => VerticalAlign::Center,
                    "bottom" => VerticalAlign::Bottom,
                    _ => return false,
                });
            }
            _ => return false,
        }
        true
    }
}

fn push_setting(lines: &mut Vec<String>, key: &str, value: impl Display) {
    lines.push(format!("{key}={value}"));
}

fn separator(raw: &str) -> Option<LineStyle> {
    raw.strip_prefix('-').and_then(|suffix| {
        if suffix.is_empty() {
            Some(LineStyle::Solid)
        } else {
            stroke(suffix)
        }
    })
}

const STROKES: [(&str, LineStyle); 3] = [
    ("..", LineStyle::Dotted),
    (".", LineStyle::Dashed),
    ("-", LineStyle::Solid),
];

const START_MARKS: [(&str, ArrowEnd); 7] = [
    ("<<<<<", ArrowEnd::FilledDiamond),
    ("<<<<", ArrowEnd::HollowDiamond),
    ("<<<", ArrowEnd::FilledTriangle),
    ("<<", ArrowEnd::HollowTriangle),
    ("<", ArrowEnd::Open),
    ("()", ArrowEnd::Circle),
    ("x", ArrowEnd::Cross),
];

const END_MARKS: [(&str, ArrowEnd); 7] = [
    (">>>>>", ArrowEnd::FilledDiamond),
    (">>>>", ArrowEnd::HollowDiamond),
    (">>>", ArrowEnd::FilledTriangle),
    (">>", ArrowEnd::HollowTriangle),
    (">", ArrowEnd::Open),
    ("()", ArrowEnd::Circle),
    ("x", ArrowEnd::Cross),
];

fn stroke_token(style: LineStyle) -> &'static str {
    match style {
        LineStyle::Solid => "-",
        LineStyle::Dashed => ".",
        LineStyle::Dotted => "..",
    }
}

fn stroke(raw: &str) -> Option<LineStyle> {
    STROKES
        .iter()
        .find_map(|&(token, style)| (raw == token).then_some(style))
}

fn end_token(mark: ArrowEnd, marks: &[(&'static str, ArrowEnd)]) -> &'static str {
    marks
        .iter()
        .find_map(|&(token, end)| (mark == end).then_some(token))
        .unwrap_or("")
}

fn relation_stroke(raw: &str) -> Option<(ArrowEnd, LineStyle, ArrowEnd)> {
    let (start, raw) = START_MARKS
        .iter()
        .find_map(|&(word, end)| raw.strip_prefix(word).map(|rest| (end, rest)))
        .unwrap_or((ArrowEnd::None, raw));
    let (line, raw) = STROKES
        .iter()
        .find_map(|&(word, line)| raw.strip_prefix(word).map(|rest| (line, rest)))?;
    let end = if raw.is_empty() {
        ArrowEnd::None
    } else {
        END_MARKS
            .iter()
            .find_map(|&(word, end)| (raw == word).then_some(end))?
    };
    Some((start, line, end))
}

fn parse_color(raw: &str) -> Option<Color> {
    if raw.eq_ignore_ascii_case("transparent") || raw.eq_ignore_ascii_case("none") {
        return Some(Color::Transparent);
    }
    if let Some(color) = UmletColor::from_name(raw) {
        return Some(Color::Named(color));
    }
    // Java Integer.decode permits a sign before the radix prefix and uses octal
    // for a leading 0. Keep its signed range and take the low 24 RGB bits.
    let (negative, digits) = raw.strip_prefix('-').map_or_else(
        || (false, raw.strip_prefix('+').unwrap_or(raw)),
        |digits| (true, digits),
    );
    let (radix, digits) = if let Some(hex) = digits
        .strip_prefix('#')
        .or_else(|| digits.strip_prefix("0x"))
        .or_else(|| digits.strip_prefix("0X"))
    {
        (16, hex)
    } else if digits.len() > 1 && digits.starts_with('0') {
        (8, &digits[1..])
    } else {
        (10, digits)
    };
    if digits.starts_with(['-', '+']) {
        return None;
    }
    let magnitude = i64::from_str_radix(digits, radix).ok()?;
    let integer = i32::try_from(if negative { -magnitude } else { magnitude }).ok()?;
    let [_, r, g, b] = integer.to_be_bytes();
    Some(Color::Rgb { r, g, b })
}

impl Display for Color {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Named(color) => f.write_str(color.name()),
            Self::Rgb { r, g, b } => write!(f, "#{r:02x}{g:02x}{b:02x}"),
            Self::Transparent => f.write_str("transparent"),
        }
    }
}
