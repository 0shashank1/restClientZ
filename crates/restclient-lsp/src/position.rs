//! Conversions between the parser's byte spans and LSP UTF-16 positions.
//!
//! All mapping goes through [`LineIndex`] from `restclient-syntax` so the LSP
//! and CLI share exactly the same rules for emoji, CRLF and out-of-range input.

use restclient_syntax::{LineIndex, Position as SyntaxPosition, Span};
use tower_lsp_server::ls_types::{Position, Range};

/// Converts a syntax position into an LSP position.
#[must_use]
pub fn to_lsp_position(position: SyntaxPosition) -> Position {
    Position::new(position.line, position.character)
}

/// Converts an LSP position into a syntax position.
#[must_use]
pub fn from_lsp_position(position: Position) -> SyntaxPosition {
    SyntaxPosition::new(position.line, position.character)
}

/// Maps a byte offset to its LSP UTF-16 position.
#[must_use]
pub fn byte_to_lsp_position(index: &LineIndex, source: &str, byte: usize) -> Position {
    to_lsp_position(index.byte_to_position(source, byte))
}

/// Maps a byte span to an LSP range.
#[must_use]
pub fn byte_span_to_lsp_range(index: &LineIndex, source: &str, span: Span) -> Range {
    Range::new(
        byte_to_lsp_position(index, source, span.start),
        byte_to_lsp_position(index, source, span.end),
    )
}

/// Maps an LSP range to a byte span.
#[must_use]
pub fn lsp_range_to_byte_span(index: &LineIndex, source: &str, range: Range) -> Span {
    Span::new(
        index.position_to_byte(source, from_lsp_position(range.start)),
        index.position_to_byte(source, from_lsp_position(range.end)),
    )
}

#[cfg(test)]
#[allow(clippy::panic)] // fixed fixtures must fail loudly
mod tests {
    use restclient_syntax::LineIndex;
    use tower_lsp_server::ls_types::{Position, Range};

    use super::{byte_span_to_lsp_range, byte_to_lsp_position, lsp_range_to_byte_span};
    use restclient_syntax::Span;

    #[test]
    fn emoji_ranges_use_utf16_units() {
        let source = "GET a😀b HTTP/1.1\nHost: x";
        let index = LineIndex::new(source);
        let span = Span::new(4, 9); // a😀
        let range = byte_span_to_lsp_range(&index, source, span);
        assert_eq!(range.start, Position::new(0, 4));
        assert_eq!(range.end, Position::new(0, 7));
        assert_eq!(lsp_range_to_byte_span(&index, source, range), span);
    }

    #[test]
    fn crlf_positions_are_clamped_to_line_content() {
        let source = "abc\r\n😀x\r\nlast";
        let index = LineIndex::new(source);
        assert_eq!(byte_to_lsp_position(&index, source, 3), Position::new(0, 3));
        assert_eq!(byte_to_lsp_position(&index, source, 9), Position::new(1, 2));
        assert_eq!(
            lsp_range_to_byte_span(
                &index,
                source,
                Range::new(Position::new(1, 2), Position::new(1, 3))
            ),
            Span::new(9, 10)
        );
    }
}
