use super::{DiagnosticKind, Result, source::Source};
use std::{borrow::Cow, collections::HashSet};

pub(super) struct Prepared<'a> {
    pub text: Cow<'a, str>,
    marks: [char; 2],
    // Prepared and original byte offsets just after each replaced character.
    ends: Vec<(usize, usize)>,
}

impl<'a> Prepared<'a> {
    pub fn new(source: &Source<'a>) -> Result<Self> {
        let input = source.input.as_str();
        let used: HashSet<_> = input
            .chars()
            .filter(|&c| ('\u{e000}'..='\u{f8ff}').contains(&c))
            .collect();
        let mut available = ('\u{e000}'..='\u{f8ff}').filter(|c| !used.contains(c));
        let mut next = || {
            available
                .next()
                .ok_or_else(|| DiagnosticKind::EntityMarkersExhausted.diagnostic())
        };
        let marks = [next()?, next()?];
        let front_matter = source.front_matter().map_or(0, super::source::Lexeme::end);
        let mut text = String::new();
        let mut ends = Vec::new();
        let mut copied = front_matter;
        // Mask the block without moving the byte boundaries of any following code.
        text.extend(
            input[..front_matter]
                .bytes()
                .map(|b| if b == b'\n' { '\n' } else { ' ' }),
        );
        for (offset, _) in input[front_matter..].match_indices('#') {
            let hash = front_matter + offset;
            let tail = &input[hash + 1..];
            let len = tail
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if len == 0 || tail.as_bytes().get(len) != Some(&b';') {
                continue;
            }
            text.push_str(&input[copied..hash]);
            text.push(marks[0]);
            ends.push((text.len(), hash + 1));
            text.push_str(&tail[..len]);
            text.push(marks[1]);
            copied = hash + 2 + len;
            ends.push((text.len(), copied));
        }
        let text = if copied == 0 {
            Cow::Borrowed(input)
        } else {
            text.push_str(&input[copied..]);
            Cow::Owned(text)
        };
        Ok(Self { text, marks, ends })
    }

    pub fn restore(&self, text: &str) -> String {
        text.replace(self.marks[0], "#").replace(self.marks[1], ";")
    }

    pub fn original_byte(&self, byte: usize) -> Option<usize> {
        if !self.text.is_char_boundary(byte) {
            return None;
        }
        let n = self.ends.partition_point(|&(end, _)| end <= byte);
        let (end, original) = n.checked_sub(1).map_or((0, 0), |i| self.ends[i]);
        Some(original + (byte - end))
    }
}

#[cfg(test)]
mod tests {
    use super::Prepared;
    use crate::{SourceText, parse::source::Source};

    #[test]
    fn first_unused_private_use_markers_round_trip() {
        let raw = "classDiagram\nclass `A\u{e000}\u{e002}#35;`\n";
        let text = SourceText::new(raw);
        let source = Source::new(&text);
        let prepared = Prepared::new(&source).unwrap();
        assert_eq!(prepared.marks, ['\u{e001}', '\u{e003}']);
        assert_eq!(
            prepared.text.encode_utf16().count(),
            raw.encode_utf16().count()
        );
        assert_eq!(prepared.restore(&prepared.text), raw);
        assert_eq!(prepared.original_byte(prepared.text.len()), Some(raw.len()));
    }
}
