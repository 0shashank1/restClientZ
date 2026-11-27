//! Header-block parsing (M2-T5).
//!
//! Headers run from the first line after the request line up to the first
//! blank line. Comment lines inside the block are ignored. A line without a
//! colon is treated as the start of the body so later diagnostics can report
//! a malformed header without losing the rest of the request.

use crate::{lexer::line_text, parse_template, Header, Line, LineKind, Span, Spanned};

/// Result of parsing a header block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderBlock {
    /// Headers in source order.
    pub headers: Vec<Header>,
    /// Index of the first line after the blank separator (the body start).
    pub next_line: usize,
}

/// Parses headers from `lines[start..]`.
#[must_use = "parse_headers returns the parsed header block"]
pub fn parse_headers(source: &str, lines: &[Line], start: usize) -> HeaderBlock {
    let mut headers = Vec::new();
    let mut index = start;
    while index < lines.len() {
        let line = &lines[index];
        if line.kind == LineKind::Blank {
            index += 1;
            break;
        }
        if line.kind == LineKind::Comment {
            index += 1;
            continue;
        }
        let content = line_text(source, line);
        let trimmed = content.trim_start();
        let leading = content.len() - trimmed.len();
        let Some(colon) = trimmed.find(':') else {
            break;
        };
        let name = trimmed[..colon].trim();
        if name.is_empty() {
            break;
        }
        let name_start = line.content.start + leading;
        let value_start = name_start + colon + 1;
        let value_text = trimmed[colon + 1..].trim_start();
        let value_offset = value_start + (trimmed[colon + 1..].len() - value_text.len());
        headers.push(Header {
            span: Span::new(line.content.start, line.content.end),
            name: Spanned::new(
                name.to_owned(),
                Span::new(name_start, name_start + name.len()),
            ),
            value: Spanned::new(
                parse_template(source, Span::new(value_offset, line.content.end)),
                Span::new(value_offset, line.content.end),
            ),
        });
        index += 1;
    }
    HeaderBlock {
        headers,
        next_line: index,
    }
}

/// Returns the concatenated literal text of a header value.
///
/// Variables contribute their exact source text, so the returned value is
/// faithful to what the user wrote (including whitespace inside the braces).
#[must_use = "header_value_text is a query helper"]
pub fn header_value_text(source: &str, header: &Header) -> String {
    header
        .value
        .value
        .parts
        .iter()
        .map(|part| match part {
            crate::TemplatePart::Text(text) => text.as_str(),
            crate::TemplatePart::Variable(var) => var.span.text(source),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{header_value_text, parse_headers};
    use crate::{split_blocks, Span};

    #[test]
    fn parses_headers_up_to_the_blank_line() {
        let source = "GET /a\nHost: example.com\nX-Token: {{token}}\n\nbody\n";
        let block = &split_blocks(source)[0];
        let result = parse_headers(source, &block.lines, 1);
        assert_eq!(result.headers.len(), 2);
        assert_eq!(result.headers[0].name.value, "Host");
        assert_eq!(result.headers[0].span.text(source), "Host: example.com");
        assert_eq!(header_value_text(source, &result.headers[1]), "{{token}}");
        assert_eq!(result.next_line, 4);
        assert_eq!(line_text_at(source, &block.lines[result.next_line]), "body");
    }

    #[test]
    fn comments_between_headers_are_skipped() {
        let source = "GET /a\n# note\nA: 1\n// another\nB: 2\n\n";
        let block = &split_blocks(source)[0];
        let result = parse_headers(source, &block.lines, 1);
        assert_eq!(result.headers.len(), 2);
        assert_eq!(result.headers[0].name.value, "A");
        assert_eq!(result.headers[1].value.span, Span::new(33, 34));
    }

    #[test]
    fn a_line_without_a_colon_starts_the_body() {
        let source = "POST /a\nA: 1\nnot-a-header\nB: 2\n";
        let block = &split_blocks(source)[0];
        let result = parse_headers(source, &block.lines, 1);
        assert_eq!(result.headers.len(), 1);
        assert_eq!(result.next_line, 2);
    }

    #[test]
    fn empty_header_value_is_allowed() {
        let source = "GET /a\nX-Empty:\n\n";
        let block = &split_blocks(source)[0];
        let result = parse_headers(source, &block.lines, 1);
        assert_eq!(result.headers.len(), 1);
        assert_eq!(header_value_text(source, &result.headers[0]), "");
        assert_eq!(result.headers[0].value.span, Span::new(15, 15));
    }

    fn line_text_at<'a>(source: &'a str, line: &crate::Line) -> &'a str {
        crate::line_text(source, line)
    }
}
