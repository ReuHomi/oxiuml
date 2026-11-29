use super::{Comment, SourceText, Span, Unsupported, UnsupportedFeature};

#[derive(Clone, Copy)]
pub(super) struct Lexeme<'a> {
    pub text: &'a str,
    pub start: usize,
}

impl Lexeme<'_> {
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
        self.trim_matches(char::is_whitespace)
    }

    fn trim_matches(self, space: fn(char) -> bool) -> Self {
        let start = self.text.len() - self.text.trim_start_matches(space).len();
        let rest = self.split(start).1;
        Self {
            text: rest.text.trim_end_matches(space),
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
    pub input: &'a SourceText,
    lines: Vec<Lexeme<'a>>,
}

impl<'a> Source<'a> {
    pub fn new(input: &'a SourceText) -> Self {
        let lines = input
            .as_str()
            .split('\n')
            .zip(input.line_bytes())
            .map(|(text, start)| Lexeme { text, start })
            .collect();
        Self { input, lines }
    }

    // The bridge recognizes a front matter block only at byte zero.
    pub fn front_matter(&self) -> Option<Lexeme<'a>> {
        let marker = |s: &str| s.trim_end_matches([' ', '\t']) == "---";
        if !self.lines.first().is_some_and(|l| marker(l.text)) {
            return None;
        }
        self.lines
            .iter()
            .skip(2)
            .find(|l| marker(l.text))
            .map(|l| self.span(0, l.end()))
    }

    pub fn code(&self) -> impl Iterator<Item = Lexeme<'a>> + '_ {
        let skip_end = self.front_matter().map(Lexeme::end);
        let mut directive = false;
        self.lines
            .iter()
            .copied()
            .filter(move |s| skip_end.is_none_or(|end| s.start > end))
            .filter_map(move |s| {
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
            // Match ECMAScript `\s` and trim(), not Unicode White_Space (which
            // includes U+0085 instead of U+FEFF).
            .map(|s| s.trim_matches(|c| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())))
            .filter(|s| s.text.starts_with("%%") && !s.text.starts_with("%%{"))
            .map(|s| Comment {
                text: s.text.into(),
                span: self.range(s),
            })
            .collect()
    }

    pub fn span(&self, start: usize, end: usize) -> Lexeme<'a> {
        Lexeme {
            text: &self.input.as_str()[start..end],
            start,
        }
    }

    pub fn range(&self, lexeme: Lexeme<'_>) -> Span {
        Span {
            start: self.input.scanned_position(lexeme.start),
            end: self.input.scanned_position(lexeme.end()),
        }
    }

    pub fn line_range(&self, lexeme: Lexeme<'_>) -> Span {
        self.range(self.lines[self.input.scanned_position(lexeme.start).line - 1].trim())
    }

    pub fn unsupported(&self, feature: UnsupportedFeature, lexeme: Lexeme<'_>) -> Unsupported {
        Unsupported {
            feature,
            range: self.range(lexeme),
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
