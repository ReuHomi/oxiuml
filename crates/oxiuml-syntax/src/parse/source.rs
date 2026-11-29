use super::{Comment, Diagnostic, Position, Range, Unsupported};

#[derive(Clone, Copy)]
pub(super) struct Span<'a> {
    pub text: &'a str,
    pub start: usize,
}

impl<'a> Span<'a> {
    pub fn end(self) -> usize {
        self.start + self.text.len()
    }

    pub fn split(self, at: usize) -> (Self, Self) {
        (
            Self {
                text: &self.text[..at],
                ..self
            },
            Self {
                text: &self.text[at..],
                start: self.start + at,
            },
        )
    }

    pub fn trim(self) -> Self {
        let start = self.text.len() - self.text.trim_start().len();
        let rest = self.split(start).1;
        Self {
            text: rest.text.trim_end(),
            ..rest
        }
    }

    pub fn word(self) -> (Self, Self) {
        let (word, rest) = self.split(
            self.text
                .find(char::is_whitespace)
                .unwrap_or(self.text.len()),
        );
        (word, rest.trim())
    }

    pub fn after(self, prefix: &str) -> Option<Self> {
        self.text
            .starts_with(prefix)
            .then(|| self.split(prefix.len()).1.trim())
    }
}

pub(super) struct Source<'a> {
    pub input: &'a str,
    lines: Vec<(Span<'a>, usize)>,
}

impl<'a> Source<'a> {
    pub fn new(input: &'a str) -> Self {
        let (mut byte, mut offset) = (0, 0);
        let lines = input
            .split('\n')
            .map(|text| {
                let line = (Span { text, start: byte }, offset);
                byte += text.len() + 1;
                offset += text.encode_utf16().count() + 1;
                line
            })
            .collect();
        Self { input, lines }
    }

    pub fn code(&self) -> impl Iterator<Item = Span<'a>> + '_ {
        let frontmatter =
            if self.input.starts_with("---") && self.lines[0].0.text.trim_end() == "---" {
                self.lines
                    .iter()
                    .skip(1)
                    .position(|(s, _)| s.text.trim_end() == "---")
                    .map_or(0, |i| i + 2)
            } else {
                0
            };
        let mut directive = false;
        self.lines
            .iter()
            .skip(frontmatter)
            .filter_map(move |(s, _)| {
                let s = s.trim();
                if directive || s.text.starts_with("%%{") {
                    directive = !s.text.contains("}%%");
                    None
                } else if s.text.is_empty() || s.text.starts_with("%%") {
                    None
                } else {
                    Some(s)
                }
            })
    }

    pub fn comments(&self) -> Vec<Comment> {
        self.lines
            .iter()
            .map(|(s, _)| s.trim())
            .filter(|s| s.text.starts_with("%%") && !s.text.starts_with("%%{"))
            .map(|s| Comment {
                text: s.text.into(),
                range: self.range(s),
            })
            .collect()
    }

    fn position(&self, byte: usize) -> Position {
        let line = self.lines.partition_point(|(s, _)| s.start <= byte);
        let (s, offset) = self.lines[line - 1];
        let col = self.input[s.start..byte].encode_utf16().count();
        Position {
            line,
            col,
            offset: offset + col,
        }
    }

    pub fn span(&self, start: usize, end: usize) -> Span<'a> {
        Span {
            text: &self.input[start..end],
            start,
        }
    }

    pub fn range(&self, span: Span<'_>) -> Range {
        Range {
            start: self.position(span.start),
            end: self.position(span.end()),
        }
    }

    pub fn line_range(&self, span: Span<'_>) -> Range {
        self.range(self.lines[self.position(span.start).line - 1].0.trim())
    }

    pub fn error(
        &self,
        span: Span<'_>,
        expected: Vec<&'static str>,
        found: Option<&'static str>,
    ) -> Diagnostic {
        let range = self.range(span);
        Diagnostic {
            message: format!("Parse error on line {}:", range.start.line),
            range: Some(range),
            expected,
            found,
        }
    }

    pub fn unsupported(&self, feature: &'static str, span: Span<'_>) -> Unsupported {
        Unsupported {
            feature,
            range: self.range(span),
        }
    }
}

/// Byte positions outside quoted strings and Mermaid's `#entity;` escapes.
pub(super) fn unquoted(input: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quote = None;
    let mut escaped = false;
    let mut entity_end = 0;
    input.char_indices().filter(move |&(i, ch)| {
        if i < entity_end {
            return false;
        }
        if let Some(q) = quote {
            if !escaped && ch == q {
                quote = None;
            }
            escaped = !escaped && ch == '\\';
            false
        } else if matches!(ch, '"' | '`') {
            quote = Some(ch);
            escaped = false;
            false
        } else if ch == '#' {
            let len = input[i + 1..]
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if len > 0 && input.as_bytes().get(i + len + 1) == Some(&b';') {
                entity_end = i + len + 2;
            }
            true
        } else {
            true
        }
    })
}

pub(super) fn bare(text: &str, quote: char) -> &str {
    text.strip_prefix(quote)
        .and_then(|s| s.strip_suffix(quote))
        .unwrap_or(text)
}
