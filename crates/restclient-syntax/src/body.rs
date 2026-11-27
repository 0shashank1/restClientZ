//! Body parsing (M2-T5): raw text, file includes, form fields and multipart.
//!
//! Body bytes are kept verbatim: raw bodies are templates over the original
//! source span, including line endings and leading whitespace. Structured
//! bodies (form and multipart) are detected from the `Content-Type` header;
//! a file include is detected from the first body line regardless of headers.

use crate::{
    headers::{header_value_text, parse_headers},
    lexer::line_text,
    parse_template, Body, Field, Header, Line, LineKind, Part, Span, Spanned, Template,
};

/// Parses the body beginning at `start`, using `headers` to detect forms and
/// multipart bodies.
///
/// A file include takes precedence over `Content-Type`; multipart is only
/// recognised when the boundary delimiters are actually present, so an
/// incomplete upload degrades to a raw body instead of losing bytes.
#[must_use = "parse_body returns the parsed request body"]
pub fn parse_body(
    source: &str,
    lines: &[Line],
    start: usize,
    headers: &[Header],
) -> Option<Spanned<Body>> {
    parse_body_inner(source, lines, start, headers, true)
}

/// Inner parser; `allow_multipart` is false for multipart part bodies so a
/// nested boundary cannot recurse indefinitely.
fn parse_body_inner(
    source: &str,
    lines: &[Line],
    start: usize,
    headers: &[Header],
    allow_multipart: bool,
) -> Option<Spanned<Body>> {
    lines.get(start)?;
    let content_type = headers
        .iter()
        .find(|header| header.is("content-type"))
        .map(|header| header_value_text(source, header));

    if let Some(file) = parse_file_include(source, lines, start) {
        return Some(file);
    }

    if allow_multipart {
        if let Some(boundary) = content_type.as_deref().and_then(parse_boundary) {
            if lines[start..]
                .iter()
                .any(|line| is_boundary(line_text(source, line), &boundary))
            {
                return Some(parse_multipart(source, lines, start, &boundary));
            }
        }
    }

    if content_type.as_deref().is_some_and(|value| {
        media_type(value).eq_ignore_ascii_case("application/x-www-form-urlencoded")
    }) {
        let fields = parse_form_fields(source, lines, start);
        if !fields.is_empty() {
            let span = body_span(lines, start);
            return Some(Spanned::new(Body::Form(fields), span));
        }
    }

    let span = body_span(lines, start);
    Some(Spanned::new(Body::Raw(parse_template(source, span)), span))
}

/// Span covering every body line from `start` through the last line, with line
/// endings included so raw bodies round-trip exactly.
fn body_span(lines: &[Line], start: usize) -> Span {
    let start_offset = lines[start].span.start;
    let end = lines.last().map_or(start_offset, |line| line.span.end);
    Span::new(start_offset, end)
}

/// Parses `< ./path`, `<@ ./path` and `<@latin1 ./path` file includes.
fn parse_file_include(source: &str, lines: &[Line], start: usize) -> Option<Spanned<Body>> {
    let mut index = start;
    while lines
        .get(index)
        .is_some_and(|line| line.kind == LineKind::Comment)
    {
        index += 1;
    }
    let line = lines.get(index)?;
    if line.kind != LineKind::Text {
        return None;
    }

    let content = line_text(source, line);
    let (trimmed, leading) = trim_start_offset(content);
    let trimmed_start = line.content.start + leading;

    let (process_vars, encoding, path, path_abs) = if let Some(rest) = trimmed.strip_prefix("<@") {
        let rest_abs = trimmed_start + 2;
        let (after, after_ws) = trim_start_offset(rest);
        let after_abs = rest_abs + after_ws;
        match after.find(char::is_whitespace) {
            Some(space) if is_encoding_name(&after[..space]) => {
                let encoding = after[..space].to_owned();
                let (rest_path, path_ws) = trim_start_offset(&after[space..]);
                if rest_path.is_empty() {
                    return None;
                }
                (true, Some(encoding), rest_path, after_abs + space + path_ws)
            }
            _ => {
                if after.is_empty() {
                    return None;
                }
                (true, None, after, after_abs)
            }
        }
    } else {
        let rest = trimmed.strip_prefix('<')?;
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let (path, path_ws) = trim_start_offset(rest);
        if path.is_empty() {
            return None;
        }
        (false, None, path, trimmed_start + 1 + path_ws)
    };

    let path_span = Span::new(path_abs, path_abs + path.len());
    let end = lines.last().map_or(line.span.end, |last| last.span.end);
    Some(Spanned::new(
        Body::File {
            path: parse_template(source, path_span),
            process_vars,
            encoding,
        },
        Span::new(lines[start].span.start, end),
    ))
}

/// True for a short token that can be a file encoding, e.g. `latin1`.
///
/// Path-like tokens (`.`, `/`, `{{`) are deliberately excluded so
/// `<@{{path}}` keeps the whole expression as the path.
fn is_encoding_name(token: &str) -> bool {
    !token.is_empty()
        && !matches!(token.chars().next(), Some('.' | '/' | '{'))
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Parses `application/x-www-form-urlencoded` fields.
///
/// Continuation lines ending in `&` are handled by splitting every body line
/// on `&`; empty segments from trailing separators are ignored.
fn parse_form_fields(source: &str, lines: &[Line], start: usize) -> Vec<Field> {
    let mut fields = Vec::new();
    for line in lines.iter().skip(start) {
        if line.kind == LineKind::Blank || line.kind == LineKind::Comment {
            continue;
        }
        let content = line_text(source, line);
        let mut consumed = 0usize;
        for segment in content.split('&') {
            let segment_start = consumed;
            consumed += segment.len() + 1;
            let (part, leading) = trim_start_offset(segment);
            if part.is_empty() {
                continue;
            }
            let Some(equals) = part.find('=') else {
                continue;
            };
            let name = part[..equals].trim();
            if name.is_empty() {
                continue;
            }
            let part_abs = line.content.start + segment_start + leading;
            fields.push(Field {
                span: Span::new(part_abs, part_abs + part.len()),
                name: Spanned::new(name.to_owned(), Span::new(part_abs, part_abs + name.len())),
                value: parse_template(
                    source,
                    Span::new(part_abs + equals + 1, part_abs + part.len()),
                ),
            });
        }
    }
    fields
}

/// Extracts `boundary=...` from a `multipart/form-data` Content-Type.
pub(crate) fn parse_boundary(content_type: &str) -> Option<String> {
    let mut values = content_type.split(';');
    if !values
        .next()
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("multipart/form-data"))
    {
        return None;
    }
    for parameter in values {
        let Some((key, value)) = parameter.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("boundary") {
            continue;
        }
        let boundary = value.trim().trim_matches('"');
        if !boundary.is_empty() {
            return Some(boundary.to_owned());
        }
    }
    None
}

/// Returns the media type before any `;` parameters.
pub(crate) fn media_type(content_type: &str) -> &str {
    content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
}

/// True when a line opens or closes a multipart part.
fn is_boundary(text: &str, boundary: &str) -> bool {
    let text = text.trim();
    let marker = format!("--{boundary}");
    text == marker || text == format!("{marker}--")
}

/// True when a line closes the multipart body.
fn is_closing_boundary(text: &str, boundary: &str) -> bool {
    text.trim() == format!("--{boundary}--")
}

/// Parses all parts between `--boundary` and `--boundary--` delimiters.
fn parse_multipart(source: &str, lines: &[Line], start: usize, boundary: &str) -> Spanned<Body> {
    let body_start = lines[start].span.start;
    let mut index = start;
    let mut parts = Vec::new();

    while index < lines.len() {
        if is_closing_boundary(line_text(source, &lines[index]), boundary) {
            index += 1;
            break;
        }
        if !is_boundary(line_text(source, &lines[index]), boundary) {
            index += 1;
            continue;
        }

        let delimiter_start = lines[index].span.start;
        index += 1;
        let part_start = index;
        while index < lines.len() && !is_boundary(line_text(source, &lines[index]), boundary) {
            index += 1;
        }
        let part_lines = &lines[part_start..index];
        let part_end = part_lines
            .last()
            .map_or(delimiter_start, |line| line.span.end);

        let headers = parse_headers(source, part_lines, 0);
        let body = if headers.next_line < part_lines.len() {
            parse_body_inner(
                source,
                part_lines,
                headers.next_line,
                &headers.headers,
                false,
            )
        } else {
            None
        }
        .unwrap_or_else(|| {
            Spanned::new(
                Body::Raw(Template::default()),
                Span::new(part_end, part_end),
            )
        });

        parts.push(Part {
            span: Span::new(delimiter_start, part_end),
            headers: headers.headers,
            body,
        });
    }

    let end = if index > 0 {
        lines[index - 1].span.end
    } else {
        body_start
    };
    Spanned::new(
        Body::Multipart {
            boundary: boundary.to_owned(),
            parts,
        },
        Span::new(body_start, end),
    )
}

/// Removes leading whitespace and returns its byte count.
fn trim_start_offset(text: &str) -> (&str, usize) {
    let trimmed = text.trim_start();
    (trimmed, text.len() - trimmed.len())
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::parse_body;
    use crate::{split_blocks, Body, LineKind, TemplatePart};

    fn template_text(source: &str, template: &crate::Template) -> String {
        template
            .parts
            .iter()
            .map(|part| match part {
                TemplatePart::Text(text) => text.as_str(),
                TemplatePart::Variable(var) => var.span.text(source),
            })
            .collect()
    }

    fn body_text(source: &str, body: &crate::Spanned<crate::Body>) -> String {
        match &body.value {
            Body::Raw(template) => template_text(source, template),
            _ => String::new(),
        }
    }

    #[test]
    fn parses_raw_body_with_variables_and_exact_bytes() {
        let source = "POST /a\nContent-Type: application/json\n\n{\"id\": \"{{id}}\"}\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        assert!(matches!(body.value, Body::Raw(_)));
        assert_eq!(body_text(source, &body), "{\"id\": \"{{id}}\"}\n");
        assert_eq!(body.span.text(source), "{\"id\": \"{{id}}\"}\n");
    }

    #[test]
    fn parses_all_file_include_forms() {
        for (line, process, encoding, path) in [
            ("< ./payload.json", false, None, "./payload.json"),
            ("<@ ./payload.json", true, None, "./payload.json"),
            (
                "<@latin1 ./payload.json",
                true,
                Some("latin1"),
                "./payload.json",
            ),
        ] {
            let source = format!("POST /a\n\n{line}\n");
            let block = split_blocks(&source).remove(0);
            let header_block = crate::parse_headers(&source, &block.lines, 1);
            let body = parse_body(
                &source,
                &block.lines,
                header_block.next_line,
                &header_block.headers,
            )
            .unwrap();
            match body.value {
                Body::File {
                    path: parsed_path,
                    process_vars,
                    encoding: parsed_encoding,
                } => {
                    assert!(process_vars == process, "{line}");
                    assert_eq!(parsed_encoding.as_deref(), encoding, "{line}");
                    assert_eq!(
                        parsed_path
                            .parts
                            .iter()
                            .map(|part| match part {
                                TemplatePart::Text(text) => text.as_str(),
                                TemplatePart::Variable(var) => var.span.text(&source),
                            })
                            .collect::<String>(),
                        path,
                        "{line}"
                    );
                }
                other => panic!("expected file include, got {other:?}"),
            }
        }
    }

    #[test]
    fn xml_body_is_not_confused_with_a_file_include() {
        let source = "POST /a\nContent-Type: application/xml\n\n<root>ok</root>\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        assert_eq!(body_text(source, &body), "<root>ok</root>\n");
    }

    #[test]
    fn parses_multiline_form_fields() {
        let source = "POST /login\nContent-Type: application/x-www-form-urlencoded\n\nuser=dev&\npass={{password}}&\nremember=true\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        let Body::Form(fields) = body.value else {
            panic!("expected form body");
        };
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[0].name.value, "user");
        assert_eq!(template_text(source, &fields[0].value), "dev");
        assert_eq!(fields[1].name.value, "pass");
        assert_eq!(template_text(source, &fields[1].value), "{{password}}");
        assert_eq!(fields[2].name.value, "remember");
        assert_eq!(template_text(source, &fields[2].value), "true");
    }

    #[test]
    fn parses_single_line_form_fields() {
        let source =
            "POST /a\nContent-Type: application/x-www-form-urlencoded; charset=utf-8\n\na=1&b=2\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        let Body::Form(fields) = body.value else {
            panic!("expected form body");
        };
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[1].name.value, "b");
        assert_eq!(fields[1].span.text(source), "b=2");
        assert_eq!(template_text(source, &fields[1].value), "2");
    }

    #[test]
    fn parses_multipart_parts_with_headers_and_file_include() {
        let source = concat!(
            "POST /upload\n",
            "Content-Type: multipart/form-data; boundary=\"bound\"\n",
            "\n",
            "--bound\n",
            "Content-Disposition: form-data; name=\"meta\"\n",
            "\n",
            "{\"version\":\"{{version}}\"}\n",
            "--bound\n",
            "Content-Disposition: form-data; name=\"file\"; filename=\"payload.json\"\n",
            "Content-Type: application/json\n",
            "\n",
            "< ./payload.json\n",
            "--bound--\n"
        );
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        let Body::Multipart { boundary, parts } = body.value else {
            panic!("expected multipart body");
        };
        assert_eq!(boundary, "bound");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].headers.len(), 1);
        assert!(parts[0]
            .headers
            .iter()
            .any(|header| header.is("content-disposition")));
        assert_eq!(
            body_text_for(source, &parts[0].body),
            "{\"version\":\"{{version}}\"}\n"
        );
        assert!(matches!(parts[1].body.value, Body::File { .. }));
        assert_eq!(parts[1].headers.len(), 2);
        assert_eq!(parts[1].span.text(source).lines().next(), Some("--bound"));
    }

    #[test]
    fn raw_body_without_blank_separator_is_preserved() {
        let source = "POST /a\nA: 1\nraw body\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        assert_eq!(header_block.next_line, 2);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        assert_eq!(body_text(source, &body), "raw body\n");
    }

    #[test]
    fn no_body_returns_none() {
        let source = "GET /a\nA: 1\n\n";
        let block = &split_blocks(source)[0];
        let header_block = crate::parse_headers(source, &block.lines, 1);
        assert!(parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers
        )
        .is_none());
    }

    #[test]
    fn comments_before_file_include_are_skipped() {
        let source = "POST /a\n\n# payload\n< ./payload.json\n";
        let block = &split_blocks(source)[0];
        assert_eq!(block.lines[2].kind, LineKind::Comment);
        let header_block = crate::parse_headers(source, &block.lines, 1);
        let body = parse_body(
            source,
            &block.lines,
            header_block.next_line,
            &header_block.headers,
        )
        .unwrap();
        assert!(matches!(body.value, Body::File { .. }));
    }

    fn body_text_for(source: &str, body: &crate::Spanned<Body>) -> String {
        body_text(source, body)
    }
}
