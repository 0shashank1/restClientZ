//! Request-line parsing and multi-line URL continuation (M2-T4).
//!
//! The request line is the first non-comment, non-blank text line of a block.
//! A method is optional (GET is implied); a trailing `HTTP/x.y` token is a
//! version. Lines that start with `?`, `&` or whitespace immediately after
//! the request line continue the URL and are appended without separators.

use crate::{
    lexer::line_text, parse_template, Block, Line, LineKind, Method, RequestLine, Span, Spanned,
    Template, TemplatePart,
};

/// Parses the request line of `block`, including continuation lines.
///
/// Returns `None` when the block has no request line at all (for example a
/// file-variable-only region). An incomplete request line still yields a
/// `RequestLine` so M2-T7 can attach a diagnostic to its span.
#[must_use = "parse_request_line returns the parsed request line"]
pub fn parse_request_line(source: &str, block: &Block) -> Option<RequestLine> {
    let start = block
        .lines
        .iter()
        .position(|line| line.kind == LineKind::Text)?;
    let line = &block.lines[start];
    let text = line_text(source, line);
    let trimmed = text.trim_start();
    let base = line.content.start + (text.len() - trimmed.len());

    let token_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    let first_token = &trimmed[..token_end];
    let (method, target_start, rest) = if let Some(method) = known_method(first_token) {
        let after_method = &trimmed[token_end..];
        let rest = after_method.trim_start();
        let target_start = base + token_end + (after_method.len() - rest.len());
        (method, target_start, rest)
    } else if first_token.is_empty() || looks_like_target(first_token) {
        (Method::Get, base, trimmed)
    } else {
        let after_method = &trimmed[token_end..];
        let rest = after_method.trim_start();
        let target_start = base + token_end + (after_method.len() - rest.len());
        (Method::Custom(first_token.to_owned()), target_start, rest)
    };

    let (version, target_text) = split_version(rest, target_start);
    if target_text.is_empty() {
        return None;
    }
    let mut target = parse_template(
        source,
        Span::new(target_start, target_start + target_text.len()),
    );
    let mut end = line.span.end;
    let mut target_end = target_start + target_text.len();

    for continuation in block.lines.iter().skip(start + 1) {
        if !is_continuation(source, continuation) {
            break;
        }
        let content = line_text(source, continuation);
        let content = content.trim_start();
        let offset =
            continuation.content.start + (line_text(source, continuation).len() - content.len());
        append_template(
            &mut target,
            parse_template(source, Span::new(offset, offset + content.len())),
        );
        end = continuation.span.end;
        target_end = continuation.content.end;
    }

    Some(RequestLine {
        span: Span::new(line.span.start, end),
        method: Spanned::new(method, Span::new(base, base + token_end)),
        target: Spanned::new(target, Span::new(target_start, target_end)),
        version,
    })
}

/// Returns the index of the first line after the request line and its URL
/// continuations. Later passes start header parsing at this index.
#[must_use = "request_headers_start is a line-index query"]
pub fn request_headers_start(source: &str, block: &Block) -> Option<usize> {
    let start = block
        .lines
        .iter()
        .position(|line| line.kind == LineKind::Text)?;
    let continuations = block
        .lines
        .iter()
        .skip(start + 1)
        .take_while(|line| is_continuation(source, line))
        .count();
    Some(start + 1 + continuations)
}

/// Recognises the fixed HTTP verbs from `prompt.md`; custom verbs are kept.
fn known_method(token: &str) -> Option<Method> {
    match token.to_ascii_uppercase().as_str() {
        "GET" => Some(Method::Get),
        "HEAD" => Some(Method::Head),
        "POST" => Some(Method::Post),
        "PUT" => Some(Method::Put),
        "PATCH" => Some(Method::Patch),
        "DELETE" => Some(Method::Delete),
        "OPTIONS" => Some(Method::Options),
        "TRACE" => Some(Method::Trace),
        "CONNECT" => Some(Method::Connect),
        _ => None,
    }
}

/// True when the first token is a URL rather than a custom method.
fn looks_like_target(token: &str) -> bool {
    token.starts_with("http://")
        || token.starts_with("https://")
        || token.starts_with('/')
        || token.starts_with("{{")
        || token.starts_with('?')
}

/// Splits a trailing `HTTP/x[.y]` token off the target text.
fn split_version(rest: &str, target_start: usize) -> (Option<Spanned<String>>, &str) {
    let lowered = rest.to_ascii_lowercase();
    let Some(index) = lowered.rfind("http/") else {
        return (None, rest.trim_end());
    };
    if index > 0 && !rest.as_bytes()[index - 1].is_ascii_whitespace() {
        return (None, rest.trim_end());
    }
    let candidate = &rest[index..];
    if !is_version_token(candidate) {
        return (None, rest.trim_end());
    }
    let start = target_start + index;
    let version = Spanned::new(
        candidate.to_owned(),
        Span::new(start, start + candidate.len()),
    );
    (Some(version), rest[..index].trim_end())
}

/// Validates `HTTP/<digits>[.<digits>]`.
fn is_version_token(token: &str) -> bool {
    if !token
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("HTTP/"))
    {
        return false;
    }
    let version = &token[5..];
    let mut parts = version.split('.');
    let Some(major) = parts.next() else {
        return false;
    };
    if major.is_empty() || !major.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        Some(minor) => {
            !minor.is_empty()
                && minor.bytes().all(|byte| byte.is_ascii_digit())
                && parts.next().is_none()
        }
        None => true,
    }
}

/// True when a line immediately following the request line continues its URL.
fn is_continuation(source: &str, line: &Line) -> bool {
    if line.kind != LineKind::Text {
        return false;
    }
    let content = line_text(source, line);
    if content.is_empty() {
        return false;
    }
    let first = content.chars().next().unwrap_or(' ');
    first == '?' || first == '&' || first.is_whitespace()
}

/// Appends the parts of `extra` to `target`, merging adjacent literal text.
fn append_template(target: &mut Template, extra: Template) {
    for part in extra.parts {
        match (target.parts.last_mut(), part) {
            (Some(TemplatePart::Text(existing)), TemplatePart::Text(appended)) => {
                existing.push_str(&appended);
            }
            (_, part) => target.parts.push(part),
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)] // tests fail loudly when a fixture has no request line
mod tests {
    use super::parse_request_line;
    use crate::{split_blocks, Method, Span, TemplatePart};

    fn target_text(source: &str, line: &crate::RequestLine) -> String {
        line.target
            .value
            .parts
            .iter()
            .map(|part| match part {
                TemplatePart::Text(text) => text.clone(),
                TemplatePart::Variable(var) => var.span.text(source).to_owned(),
            })
            .collect()
    }

    #[test]
    fn parses_explicit_and_implicit_get() {
        let source = "GET http://example.com/a\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(line.method.value, Method::Get);
        assert_eq!(target_text(source, &line), "http://example.com/a");
        assert!(line.version.is_none());

        let source = "https://example.com/b\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(line.method.value, Method::Get);
        assert_eq!(line.target.value.parts.len(), 1);
    }

    #[test]
    fn parses_method_version_and_variables() {
        let source = "POST {{host}}/api?q={{ version }} HTTP/1.1\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(line.method.value, Method::Post);
        assert_eq!(line.method.span.text(source), "POST");
        assert_eq!(
            line.version.as_ref().map(|v| v.value.as_str()),
            Some("HTTP/1.1")
        );
        assert_eq!(target_text(source, &line), "{{host}}/api?q={{ version }}");
        assert_eq!(
            line.target.span.text(source),
            "{{host}}/api?q={{ version }}"
        );
    }

    #[test]
    fn parses_custom_methods() {
        let source = "PROPFIND /dav/file\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(line.method.value.name(), "PROPFIND");
        assert_eq!(target_text(source, &line), "/dav/file");
    }

    #[test]
    fn appends_whitespace_and_query_continuations() {
        let source = "GET https://example.com/a\n  ?q=1\n&b=2\nHost: example.com\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(target_text(source, &line), "https://example.com/a?q=1&b=2");
        assert_eq!(line.target.span, Span::new(4, 37));
        assert_eq!(
            line.span.text(source),
            "GET https://example.com/a\n  ?q=1\n&b=2\n"
        );
    }

    #[test]
    fn stops_continuation_at_blank_line_and_ignores_comments() {
        let source = "GET /a\n?x=1\n\n?q=2\n# comment\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(target_text(source, &line), "/a?x=1");
    }

    #[test]
    fn comment_only_block_has_no_request_line() {
        let source = "# @name login\n# comment\n";
        let block = &split_blocks(source)[0];
        assert!(parse_request_line(source, block).is_none());
    }

    #[test]
    fn handles_crlf_and_emoji_in_target() {
        let source = "GET /😀 HTTP/1.1\r\n?q=1\r\n";
        let block = &split_blocks(source)[0];
        let line = parse_request_line(source, block).expect("request line");
        assert_eq!(target_text(source, &line), "/😀?q=1");
        assert_eq!(
            line.version.as_ref().map(|v| v.value.as_str()),
            Some("HTTP/1.1")
        );
    }
}
