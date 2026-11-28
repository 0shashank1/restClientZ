//! Folding ranges for request blocks.
//!
//! Each `###`-separated block folds from its separator line through the last
//! non-blank line of the block. Trailing blank lines are excluded so folding a
//! block does not hide the whitespace that leads into the next request. Only
//! blocks that actually have a separator produce a range: a leading region
//! without a separator has nothing to fold from.

use restclient_syntax::{split_blocks, LineKind};
use tower_lsp_server::ls_types::FoldingRange;

use crate::DocumentSnapshot;

/// Computes non-overlapping folding ranges for one document snapshot.
///
/// Lines are taken from the snapshot's shared [`restclient_syntax::LineIndex`],
/// so CRLF and UTF-8 content do not affect the reported line numbers.
#[must_use]
pub fn folding_ranges(snapshot: &DocumentSnapshot) -> Vec<FoldingRange> {
    let text = snapshot.text();
    let index = snapshot.line_index();
    split_blocks(text)
        .iter()
        .filter_map(|block| {
            let separator = block.separator?;
            let last = block
                .lines
                .iter()
                .rev()
                .find(|line| line.kind != LineKind::Blank)?;
            let start_line = index.byte_to_position(text, separator.start).line;
            let end_line = index.byte_to_position(text, last.span.start).line;
            (end_line > start_line).then_some(FoldingRange {
                start_line,
                start_character: None,
                end_line,
                end_character: None,
                kind: None,
                collapsed_text: None,
            })
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use tower_lsp_server::ls_types::{
        DidOpenTextDocumentParams, FoldingRange, TextDocumentItem, Uri,
    };

    use super::folding_ranges;
    use crate::{DocumentSnapshot, DocumentStore};

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let document_uri = Uri::from_str("file:///tmp/folding.http").expect("valid file URI");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&document_uri).expect("open document")
    }

    fn spans(ranges: &[FoldingRange]) -> Vec<(u32, u32)> {
        ranges
            .iter()
            .map(|range| (range.start_line, range.end_line))
            .collect()
    }

    #[test]
    fn separators_produce_one_non_overlapping_range_per_block() {
        let text = concat!(
            "### one\n",
            "# @name login\n",
            "POST https://example.test/login HTTP/1.1\n",
            "Content-Type: application/json\n",
            "\n",
            "{}\n",
            "\n",
            "### two\n",
            "GET /health HTTP/1.1\n"
        );
        let ranges = folding_ranges(&snapshot(text));
        assert_eq!(spans(&ranges), vec![(0, 5), (7, 8)]);
    }

    #[test]
    fn leading_region_without_separator_is_not_foldable() {
        let text = concat!(
            "@host = https://example.test\n",
            "\n",
            "### one\n",
            "GET {{host}}/a HTTP/1.1\n"
        );
        let ranges = folding_ranges(&snapshot(text));
        assert_eq!(spans(&ranges), vec![(2, 3)]);
    }

    #[test]
    fn crlf_and_trailing_blank_lines_are_handled() {
        let text = "### one\r\nGET /one HTTP/1.1\r\n\r\n### two\r\nPOST /two HTTP/1.1\r\n\r\n\r\n";
        let ranges = folding_ranges(&snapshot(text));
        assert_eq!(spans(&ranges), vec![(0, 1), (3, 4)]);
    }

    #[test]
    fn trailing_blank_block_produces_no_range() {
        let text = "### one\nGET /one HTTP/1.1\n### empty\n\n\n";
        let ranges = folding_ranges(&snapshot(text));
        assert_eq!(spans(&ranges), vec![(0, 1)]);
    }

    #[test]
    fn empty_document_has_no_ranges() {
        assert_eq!(folding_ranges(&snapshot("")), Vec::new());
    }

    #[test]
    fn single_line_block_is_not_folded() {
        let ranges = folding_ranges(&snapshot("### one\nGET /one HTTP/1.1"));
        assert_eq!(spans(&ranges), vec![(0, 1)]);
        let ranges = folding_ranges(&snapshot("### one\n"));
        assert_eq!(ranges, Vec::new());
    }
}
