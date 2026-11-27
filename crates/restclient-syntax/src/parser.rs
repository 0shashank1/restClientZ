//! Assembling a `RequestBlock` from structural lines (M2-T5).
//!
//! This pass composes the M2-T3/T4/T5 helpers. File-variable declarations and
//! syntax diagnostics are added in M2-T6/T7; the parser is already tolerant
//! because each helper returns partial data instead of failing the document.

use crate::{
    parse_body, parse_headers, parse_request_line, request_headers_start, Block, RequestBlock,
};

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

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::parse_request_block;
    use crate::{split_blocks, Body, Method, TemplatePart};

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
}
