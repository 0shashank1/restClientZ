//! Byte spans and UTF-16 position conversion.
//!
//! The parser works exclusively in byte offsets ([`Span`]) while the Language
//! Server Protocol addresses text with [`Position`], whose `character` is a
//! count of **UTF-16 code units** (not bytes, not scalar values). All
//! conversion goes through [`LineIndex`], built once per source document
//! (`AGENTS.md` architecture invariant 8).

use std::ops::Range;

/// A half-open byte range into the source document.
///
/// `start` is inclusive and `end` is exclusive. Both are byte offsets, so a
/// span may be used directly to index a `&str` as long as both ends are char
/// boundaries. [`Span::text`] clamps to boundaries defensively.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    /// Inclusive byte offset where the span starts.
    pub start: usize,
    /// Exclusive byte offset where the span ends.
    pub end: usize,
}

impl Span {
    /// Creates a span from byte offsets. No validation is performed; callers
    /// that build spans from untrusted input should clamp before slicing.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Returns the length of the span in bytes, or zero when it is inverted.
    #[must_use]
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Returns true when the span contains no bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.end <= self.start
    }

    /// Returns true when `offset` is in `[start, end)`.
    #[must_use]
    pub const fn contains(self, offset: usize) -> bool {
        offset >= self.start && offset < self.end
    }

    /// Returns the source slice covered by this span.
    ///
    /// Offsets outside the source or in the middle of a UTF-8 code point are
    /// moved to the preceding char boundary rather than causing a panic.
    #[must_use]
    pub fn text(self, source: &str) -> &str {
        let start = floor_char_boundary(source, self.start);
        let end = floor_char_boundary(source, self.end);
        source.get(start..end).unwrap_or("")
    }

    /// Converts the span into a standard byte range.
    #[must_use]
    pub const fn to_range(self) -> Range<usize> {
        Range {
            start: self.start,
            end: self.end,
        }
    }
}

/// An LSP text position: a zero-based line and a zero-based **UTF-16 code unit**
/// offset within that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    /// Zero-based line number.
    pub line: u32,
    /// Zero-based UTF-16 code unit offset within the line.
    pub character: u32,
}

impl Position {
    /// Creates a position from a line and a UTF-16 code unit offset.
    #[must_use]
    pub const fn new(line: u32, character: u32) -> Self {
        Self { line, character }
    }
}

/// Precomputed line offsets used for byte↔UTF-16 position conversion.
///
/// Each entry is the byte offset where a line starts; line `n` occupies
/// `line_starts[n]..line_starts[n + 1]` (or up to the source end for the final
/// line). A trailing newline therefore yields one additional empty line, as
/// in LSP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    /// Indexes `source`. Works for LF, CRLF and bare CR files: only `LF`
    /// starts a new line, which matches LSP's line-oriented addressing.
    #[must_use]
    pub fn new(source: &str) -> Self {
        let mut line_starts = vec![0];
        for (offset, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(offset + 1);
            }
        }
        Self { line_starts }
    }

    /// Number of lines, including a final empty line after a trailing newline.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Converts a byte offset to an LSP position.
    ///
    /// Offsets beyond the end of the source are clamped to the end, and
    /// offsets inside a UTF-8 code point are clamped to its start. An offset
    /// that points at the `\r` or `\n` of a CRLF pair maps to the end of the
    /// line's content.
    #[must_use]
    pub fn byte_to_position(&self, source: &str, offset: usize) -> Position {
        let offset = floor_char_boundary(source, offset.min(source.len()));
        let line_index = self
            .line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1);
        let line_start = self.line_starts[line_index];
        let utf16_offset = utf16_len(&source[line_start..offset]);
        Position::new(
            u32::try_from(line_index).unwrap_or(u32::MAX),
            u32::try_from(utf16_offset).unwrap_or(u32::MAX),
        )
    }

    /// Converts an LSP position to a byte offset.
    ///
    /// Lines past the end of the document clamp to the last line, and
    /// characters past the end of a line clamp to that line's end. A position
    /// in the middle of a surrogate pair clamps to the start of the character
    /// that contains it; byte offsets cannot address half a code point.
    #[must_use]
    pub fn position_to_byte(&self, source: &str, position: Position) -> usize {
        let requested_line = usize::try_from(position.line).unwrap_or(usize::MAX);
        let line_index = requested_line.min(self.line_starts.len() - 1);
        let start = self.line_starts[line_index];
        let next_start = self
            .line_starts
            .get(line_index + 1)
            .copied()
            .unwrap_or(source.len());
        let content_end = line_content_end(source, start, next_start);

        let target = usize::try_from(position.character).unwrap_or(usize::MAX);
        if target == 0 {
            return start;
        }

        let mut used = 0usize;
        for (offset, ch) in source[start..content_end].char_indices() {
            let units = ch.len_utf16();
            if used + units > target {
                return start + offset;
            }
            used += units;
            if used == target {
                return start + offset + ch.len_utf8();
            }
        }
        content_end
    }

    /// Returns the byte span of a line's content, excluding its line ending.
    ///
    /// Returns `None` when the line does not exist. For CRLF input, neither
    /// `\r` nor `\n` is part of the returned span.
    #[must_use]
    pub fn line_byte_range(&self, source: &str, line: u32) -> Option<Span> {
        let line_index = usize::try_from(line).ok()?;
        let start = *self.line_starts.get(line_index)?;
        let next_start = self
            .line_starts
            .get(line_index + 1)
            .copied()
            .unwrap_or(source.len());
        Some(Span::new(
            start,
            line_content_end(source, start, next_start),
        ))
    }
}

/// Returns the end of a line's content, dropping `LF` and a preceding `CR`.
fn line_content_end(source: &str, start: usize, next_start: usize) -> usize {
    if next_start > start && source.as_bytes().get(next_start - 1) == Some(&b'\n') {
        let without_lf = next_start - 1;
        if without_lf > start && source.as_bytes().get(without_lf - 1) == Some(&b'\r') {
            return without_lf - 1;
        }
        return without_lf;
    }
    next_start
}

/// Moves `offset` back to the nearest UTF-8 char boundary (or the source end).
fn floor_char_boundary(source: &str, offset: usize) -> usize {
    let mut candidate = offset.min(source.len());
    while candidate > 0 && !source.is_char_boundary(candidate) {
        candidate -= 1;
    }
    candidate
}

/// Counts UTF-16 code units in `text`.
fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

#[cfg(test)]
mod tests {
    use super::{LineIndex, Position, Span};

    #[test]
    fn span_slices_text_and_clamps_to_char_boundaries() {
        let source = "a😀b";
        let emoji_start = 1;
        let emoji_end = 5;
        assert_eq!(Span::new(emoji_start, emoji_end).text(source), "😀");
        assert_eq!(Span::new(0, 2).text(source), "a");
        assert_eq!(Span::new(100, 200).text(source), "");
        assert_eq!(Span::new(5, 1).text(source), "");
        assert!(Span::new(3, 4).contains(3));
        assert!(!Span::new(3, 4).contains(4));
        assert_eq!(Span::new(1, 5).len(), 4);
        assert_eq!(Span::new(4, 4).to_range(), 4..4);
    }

    #[test]
    fn crlf_line_ends_are_excluded_from_line_spans() {
        let source = "abc\r\nsecond\nthird";
        let index = LineIndex::new(source);
        assert_eq!(index.line_count(), 3);
        assert_eq!(index.line_byte_range(source, 0), Some(Span::new(0, 3)));
        assert_eq!(index.line_byte_range(source, 1), Some(Span::new(5, 11)));
        assert_eq!(index.line_byte_range(source, 2), Some(Span::new(12, 17)));
        assert_eq!(index.line_byte_range(source, 3), None);
    }

    #[test]
    fn trailing_newline_creates_an_empty_final_line() {
        let source = "one\n";
        let index = LineIndex::new(source);
        assert_eq!(index.line_count(), 2);
        assert_eq!(index.line_byte_range(source, 1), Some(Span::new(4, 4)));
        assert_eq!(index.byte_to_position(source, 4), Position::new(1, 0));
        assert_eq!(index.position_to_byte(source, Position::new(1, 0)), 4);
    }

    #[test]
    fn emoji_positions_count_utf16_units() {
        let source = "a😀b\nlast";
        let index = LineIndex::new(source);
        assert_eq!(index.byte_to_position(source, 0), Position::new(0, 0));
        assert_eq!(index.byte_to_position(source, 1), Position::new(0, 1));
        assert_eq!(index.byte_to_position(source, 5), Position::new(0, 3));
        assert_eq!(index.byte_to_position(source, 6), Position::new(0, 4));
        assert_eq!(index.byte_to_position(source, 7), Position::new(1, 0));
        assert_eq!(index.position_to_byte(source, Position::new(0, 1)), 1);
        assert_eq!(index.position_to_byte(source, Position::new(0, 2)), 1);
        assert_eq!(index.position_to_byte(source, Position::new(0, 3)), 5);
        assert_eq!(index.position_to_byte(source, Position::new(0, 4)), 6);
    }

    #[test]
    fn crlf_positions_round_trip_without_touching_line_endings() {
        let source = "abc\r\n😀x\r\nlast";
        let index = LineIndex::new(source);
        let cases = [
            (0, Position::new(0, 0)),
            (3, Position::new(0, 3)),
            (5, Position::new(1, 0)),
            (9, Position::new(1, 2)),
            (10, Position::new(1, 3)),
            (12, Position::new(2, 0)),
        ];
        for (byte, position) in cases {
            assert_eq!(index.byte_to_position(source, byte), position);
            assert_eq!(index.position_to_byte(source, position), byte);
        }
    }

    #[test]
    fn out_of_range_inputs_are_clamped_instead_of_panicking() {
        let source = "hi\nthere";
        let index = LineIndex::new(source);
        assert_eq!(
            index.byte_to_position(source, usize::MAX),
            Position::new(1, 5)
        );
        assert_eq!(index.position_to_byte(source, Position::new(99, 99)), 8);
        assert_eq!(index.position_to_byte(source, Position::new(0, 99)), 2);
        assert_eq!(index.byte_to_position("", usize::MAX), Position::new(0, 0));
        assert_eq!(
            LineIndex::new("").position_to_byte("", Position::new(3, 3)),
            0
        );
    }
}
