use std::ops::Range;

/// A count of UTF-16 code units from the start of the source.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Utf16Offset(pub usize);

/// A position in the original source, independent of UTF-8 byte indexing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Pos {
    /// One-based line number.
    pub line: usize,
    /// Zero-based UTF-16 column.
    pub col: usize,
    /// Zero-based UTF-16 offset.
    pub offset: Utf16Offset,
}

/// A half-open range in the original source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Span {
    /// Inclusive start.
    pub start: Pos,
    /// Exclusive end.
    pub end: Pos,
}

#[derive(Clone, Copy, Debug)]
struct LineStart {
    byte: usize,
    offset: Utf16Offset,
}

/// Owned source and the index used to convert between byte and UTF-16 positions.
#[derive(Clone, Debug)]
pub struct SourceText {
    text: String,
    lines: Vec<LineStart>,
}

impl SourceText {
    /// Index the text without normalizing its contents.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let mut lines = vec![LineStart {
            byte: 0,
            offset: Utf16Offset(0),
        }];
        let (mut byte, mut offset) = (0, 0);
        for line in text.split_inclusive('\n') {
            byte += line.len();
            offset += line.encode_utf16().count();
            if line.ends_with('\n') {
                lines.push(LineStart {
                    byte,
                    offset: Utf16Offset(offset),
                });
            }
        }
        Self { text, lines }
    }

    /// Borrow the unchanged input.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Convert an offset to a byte index, or return `None` outside scalar boundaries.
    #[must_use]
    pub fn byte_offset(&self, offset: Utf16Offset) -> Option<usize> {
        let n = self.lines.partition_point(|line| line.offset <= offset);
        let start = self.lines[n - 1];
        let end = self.lines.get(n).map_or(self.text.len(), |line| line.byte);
        let line = &self.text[start.byte..end];
        let mut remaining = offset.0 - start.offset.0;
        if line.is_ascii() {
            return (remaining <= line.len()).then(|| start.byte + remaining);
        }
        for (byte, ch) in line.char_indices() {
            if remaining == 0 {
                return Some(start.byte + byte);
            }
            remaining = remaining.checked_sub(ch.len_utf16())?;
        }
        (remaining == 0).then_some(end)
    }

    /// Convert a byte index to a UTF-16 offset, or return `None` outside scalar boundaries.
    #[must_use]
    pub fn utf16_offset(&self, byte: usize) -> Option<Utf16Offset> {
        self.position(byte).map(|p| p.offset)
    }

    /// Compute the line, column and offset for a byte index at a scalar boundary.
    #[must_use]
    pub fn position(&self, byte: usize) -> Option<Pos> {
        self.text
            .is_char_boundary(byte)
            .then(|| self.scanned_position(byte))
    }

    /// Convert a half-open byte range, or return `None` if either boundary is invalid.
    #[must_use]
    pub fn span(&self, bytes: Range<usize>) -> Option<Span> {
        if bytes.start > bytes.end {
            return None;
        }
        Some(Span {
            start: self.position(bytes.start)?,
            end: self.position(bytes.end)?,
        })
    }

    /// Borrow the original UTF-8 segment selected by the span's UTF-16 offsets.
    /// Returns `None` for a reversed range, an out-of-bounds offset, or a split surrogate pair.
    #[must_use]
    pub fn slice(&self, span: Span) -> Option<&str> {
        self.text
            .get(self.byte_offset(span.start.offset)?..self.byte_offset(span.end.offset)?)
    }

    // The scanner starts from valid byte slices of this source, never external byte indices.
    pub(super) fn scanned_position(&self, byte: usize) -> Pos {
        let line = self.lines.partition_point(|start| start.byte <= byte);
        let start = self.lines[line - 1];
        let col = self.text[start.byte..byte].encode_utf16().count();
        Pos {
            line,
            col,
            offset: Utf16Offset(start.offset.0 + col),
        }
    }

    pub(super) fn line_bytes(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().map(|start| start.byte)
    }
}

impl AsRef<str> for SourceText {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
