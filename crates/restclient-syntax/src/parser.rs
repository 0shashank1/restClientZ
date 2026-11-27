//! Assembling documents and request blocks from structural lines.
//!
//! This pass composes the M2-T3/T4/T5/T6 helpers. Syntax diagnostics are added
//! in M2-T7; the parser is already tolerant because each helper returns
//! partial data instead of failing the document.

use crate::{
    diagnostics::diagnose_document, parse_body, parse_file_variable, parse_headers,
    parse_request_line, request_headers_start, split_blocks, Block, Diagnostic, Document, Item,
    LineKind, RequestBlock,
};

/// The parsed document plus all syntax diagnostics found while parsing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    /// The lossless-ish AST, even when diagnostics are present.
    pub document: Document,
    /// Syntax problems in source order where possible.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses one structural block into a request.
///
/// Returns `None` only when the block has no request line at all; malformed
/// headers or bodies still produce a request with whatever could be parsed.
#[must_use = "parse_request_block returns the parsed request"]
pub fn parse_request_block(source: &str, block: &Block) -> Option<RequestBlock> {
    let request_line = parse_request_line(source, block)?;
    let header_start = request_headers_start(source, block)?;
    let header_block = parse_headers(source, &block.lines, header_start);
    let body = parse_body(
        source,
        &block.lines,
        header_block.next_line,
        &header_block.headers,
    );

    Some(RequestBlock {
        span: block.span,
        name: block.name.clone(),
        directives: block.directives.clone(),
        method: request_line.method,
        target: request_line.target,
        version: request_line.version,
        headers: header_block.headers,
        body,
    })
}

/// Parses a complete `.http` document and reports syntax problems.
///
/// This is the parser's full contract from `prompt.md` §5.1: the AST is always
/// returned, even when the source is malformed. Semantic diagnostics are added
/// later by `restclient-core`.
#[must_use = "parse_document_with_diagnostics returns the AST and diagnostics"]
pub fn parse_document_with_diagnostics(source: &str) -> ParseResult {
    let document = build_document(source);
    let diagnostics = diagnose_document(source, &document);
    ParseResult {
        document,
        diagnostics,
    }
}

/// Parses a complete `.http` document in source order, discarding diagnostics.
///
/// File variables are collected from the lines before each block's request
/// line; they remain unresolved templates for `restclient-core`. Blocks with
/// no request line contribute only their file variables.
#[must_use = "parse_document returns the parsed document"]
pub fn parse_document(source: &str) -> Document {
    build_document(source)
}

/// Shared AST builder used by both public document entry points.
fn build_document(source: &str) -> Document {
    let mut items = Vec::new();
    for block in split_blocks(source) {
        let request_at = block
            .lines
            .iter()
            .position(|line| line.kind == LineKind::Text)
            .unwrap_or(block.lines.len());
        for line in &block.lines[..request_at] {
            if let Some(variable) = parse_file_variable(source, line) {
                items.push(Item::FileVariable(variable));
            }
        }
        if let Some(request) = parse_request_block(source, &block) {
            items.push(Item::Request(Box::new(request)));
        }
    }
    Document {
        items,
        source_len: source.len(),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::{parse_document, parse_document_with_diagnostics, parse_request_block};
    use crate::{split_blocks, Body, Item, Method, TemplatePart};

    #[test]
    fn assembles_request_with_headers_and_raw_body() {
        let source = concat!(
            "### login\n",
            "# @name login\n",
            "# @no-redirect\n",
            "POST {{host}}/login\n",
            "Content-Type: application/json\n",
            "\n",
            "{\"user\":\"{{user}}\"}\n"
        );
        let block = &split_blocks(source)[0];
        let request = parse_request_block(source, block).expect("request");
        assert_eq!(
            request.name.as_ref().map(|name| name.value.as_str()),
            Some("login")
        );
        assert_eq!(request.directives.len(), 2);
        assert_eq!(request.method.value, Method::Post);
        assert_eq!(request.headers.len(), 1);
        assert_eq!(
            request
                .header("content-type")
                .map(|h| h.name.value.as_str()),
            Some("Content-Type")
        );
        let Body::Raw(template) = &request.body.expect("body").value else {
            panic!("expected raw body");
        };
        assert!(template.parts.iter().any(|part| matches!(
            part,
            TemplatePart::Variable(var) if var.span.text(source) == "{{user}}"
        )));
    }

    #[test]
    fn url_continuations_are_not_parsed_as_headers_or_body() {
        let source = "GET /a\n  ?q=1\n&b=2\nHost: example.com\n\n";
        let block = &split_blocks(source)[0];
        let request = parse_request_block(source, block).expect("request");
        assert_eq!(request.headers.len(), 1);
        assert!(request.header("host").is_some());
        assert_eq!(request.target.span.text(source), "/a\n  ?q=1\n&b=2");
        assert!(request.body.is_none());
    }

    #[test]
    fn assembles_multipart_request() {
        let source = concat!(
            "POST /upload\n",
            "Content-Type: multipart/form-data; boundary=bound\n",
            "\n",
            "--bound\n",
            "Content-Disposition: form-data; name=\"meta\"\n",
            "\n",
            "ok\n",
            "--bound--\n"
        );
        let block = &split_blocks(source)[0];
        let request = parse_request_block(source, block).expect("request");
        let Body::Multipart { boundary, parts } = &request.body.expect("body").value else {
            panic!("expected multipart body");
        };
        assert_eq!(boundary, "bound");
        assert_eq!(parts.len(), 1);
    }

    #[test]
    fn document_keeps_file_variables_and_requests_in_source_order() {
        let source = concat!(
            "@host = https://example.com\n",
            "@base = {{host}}/v1\n",
            "\n",
            "### one\n",
            "GET {{base}}/a\n",
            "\n",
            "### two\n",
            "@token = abc\n",
            "GET {{host}}/b?t={{token}}\n"
        );
        let document = parse_document(source);
        assert_eq!(document.source_len, source.len());
        assert_eq!(document.items.len(), 5);
        let names: Vec<_> = document
            .items
            .iter()
            .filter_map(|item| match item {
                Item::FileVariable(variable) => Some(variable.name.value.as_str()),
                Item::Request(_) => None,
            })
            .collect();
        assert_eq!(names, vec!["host", "base", "token"]);
        let requests: Vec<_> = document.requests().collect();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].target.span.text(source), "{{base}}/a");
        assert_eq!(
            requests[1].target.span.text(source),
            "{{host}}/b?t={{token}}"
        );
    }

    #[test]
    fn variable_only_document_has_no_requests() {
        let source = "@a = 1\n@b = \\{{literal}}\n";
        let document = parse_document(source);
        assert_eq!(document.items.len(), 2);
        assert_eq!(document.requests().count(), 0);
    }

    #[test]
    fn full_parser_result_keeps_ast_and_diagnostics() {
        let source = "GET /a?q={{oops\n";
        let result = parse_document_with_diagnostics(source);
        assert_eq!(result.document.source_len, source.len());
        assert_eq!(result.document.requests().count(), 1);
        assert_eq!(result.diagnostics.len(), 1);
    }
}
