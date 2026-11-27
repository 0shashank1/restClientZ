//! Splitting a document into request blocks on `###` separators.
//!
//! A block owns every line up to the next separator. The first block may lack
//! a separator (file variables and unnamed requests before the first `###`).
//! Later passes (M2-T4…T7) turn each block's lines into a `RequestBlock`; this
//! pass only establishes boundaries, names and directives.

use crate::{lex_lines, lexer::separator_title, Directive, Line, LineKind, Span, Spanned};

/// A structural region of a `.http` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Span from the separator (or first line) to the end of the block.
    pub span: Span,
    /// Span of the `###` separator, absent for the first block of a file.
    pub separator: Option<Span>,
    /// Title written after the separator, e.g. `### login`.
    pub title: Option<Spanned<String>>,
    /// Lines belonging to the block, excluding the separator itself.
    pub lines: Vec<Line>,
    /// `# @name` value, taken from the first name directive in the block.
    pub name: Option<Spanned<String>>,
    /// All recognised directives in source order.
    pub directives: Vec<Directive>,
}

impl Block {
    /// Creates an empty block, optionally introduced by a separator.
    #[must_use]
    pub fn new(separator: Option<Span>, title: Option<Spanned<String>>) -> Self {
        let start = separator.map_or(0, |span| span.start);
        Self {
            span: Span::new(start, start),
            separator,
            title,
            lines: Vec::new(),
            name: None,
            directives: Vec::new(),
        }
    }

    /// Finalises spans and collects directives from the accumulated lines.
    fn finish(mut self) -> Self {
        let mut end = self.separator.map_or(0, |span| span.end);
        for line in &self.lines {
            end = line.span.end;
            if let Some(directive) = &line.directive {
                if self.name.is_none() && directive.kind == crate::DirectiveKind::Name {
                    self.name = directive.argument_span.map(|span| {
                        Spanned::new(directive.argument.clone().unwrap_or_default(), span)
                    });
                }
                self.directives.push(directive.clone());
            }
        }
        let start = self.separator.map_or_else(
            || self.lines.first().map_or(0, |line| line.span.start),
            |span| span.start,
        );
        self.span = Span::new(start, end);
        self
    }
}

/// Splits `source` into blocks, preserving all bytes and line boundaries.
///
/// The returned blocks never overlap and, when concatenated with their
/// separator lines, cover the whole source. This is the structural basis for
/// both the Rust parser and the cross-parser boundary test (M1-T7b).
#[must_use = "split_blocks returns the structural view of the document"]
pub fn split_blocks(source: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Option<Block> = None;

    for line in lex_lines(source) {
        if line.kind == LineKind::Separator {
            if let Some(block) = current.take() {
                blocks.push(block.finish());
            }
            let title = separator_title(source, &line);
            current = Some(Block::new(Some(line.span), title));
        } else {
            current
                .get_or_insert_with(|| Block::new(None, None))
                .lines
                .push(line);
        }
    }

    if let Some(block) = current.take() {
        blocks.push(block.finish());
    }
    if blocks.is_empty() {
        blocks.push(Block::new(None, None).finish());
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::split_blocks;
    use crate::{DirectiveKind, LineKind, Span};

    #[test]
    fn splits_on_separators_and_keeps_the_leading_region() {
        let source =
            "@host = https://example.com\n### one\nGET {{host}}/a\n### two\nPOST {{host}}/b\n";
        let blocks = split_blocks(source);
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].separator, None);
        assert_eq!(blocks[0].lines.len(), 1);
        assert_eq!(blocks[0].lines[0].kind, LineKind::FileVariable);
        let separator_start = source.find("### one").unwrap_or(0);
        assert_eq!(
            blocks[1].separator,
            Some(Span::new(
                separator_start,
                separator_start + "### one\n".len()
            ))
        );
        assert_eq!(blocks[1].lines.len(), 1);
        assert_eq!(blocks[2].lines.len(), 1);
    }

    #[test]
    fn block_spans_are_contiguous_and_cover_the_source() {
        let source = "### first\r\n# @name login\r\nGET http://x\r\n###\r\nPOST http://y";
        let blocks = split_blocks(source);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].span.start, 0);
        assert_eq!(
            blocks[0].span.end,
            blocks[1].separator.map_or(0, |s| s.start)
        );
        assert_eq!(blocks[1].span.end, source.len());
    }

    #[test]
    fn names_and_directives_are_collected_in_order() {
        let source = "### named\n# @name login\n# @no-redirect\n// @note hello\nGET http://x\n";
        let blocks = split_blocks(source);
        assert_eq!(blocks.len(), 1);
        let block = &blocks[0];
        assert_eq!(
            block.name.as_ref().map(|name| name.value.as_str()),
            Some("login")
        );
        assert_eq!(
            block.title.as_ref().map(|title| title.value.as_str()),
            Some("named")
        );
        assert_eq!(block.directives.len(), 3);
        assert_eq!(block.directives[0].kind, DirectiveKind::Name);
        assert_eq!(block.directives[1].kind, DirectiveKind::NoRedirect);
        assert_eq!(block.directives[2].kind, DirectiveKind::Note);
        assert_eq!(
            block.directives[0].argument_span.map(|s| s.text(source)),
            Some("login")
        );
    }

    #[test]
    fn a_separator_at_start_does_not_create_an_empty_block() {
        let blocks = split_blocks("### only\nGET http://x\n");
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].separator.is_some());
    }

    #[test]
    fn empty_source_yields_one_empty_block() {
        let blocks = split_blocks("");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].span, Span::new(0, 0));
        assert_eq!(blocks[0].lines.len(), 1);
        assert_eq!(blocks[0].lines[0].kind, crate::LineKind::Blank);
    }
}
