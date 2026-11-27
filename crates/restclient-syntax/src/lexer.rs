//! Line-oriented lexing for `.http` documents.
//!
//! This module only classifies whole lines. It does not interpret request
//! lines, headers or bodies (M2-T4/T5); its job is to give the later parsing
//! passes unambiguous line spans and to recognise comments, `###` separators
//! and `# @directive` lines (M2-T3).

use crate::{Directive, DirectiveKind, Span, Spanned};

/// The structural kind of a source line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LineKind {
    /// A `###` separator, which starts a new request block.
    Separator,
    /// A `#` or `//` comment, possibly carrying a directive.
    Comment,
    /// An `@name = value` file-variable declaration.
    FileVariable,
    /// A line containing only whitespace.
    Blank,
    /// Any other line: a request line, header or body content.
    Text,
}

/// One source line with byte spans for both the whole line and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Span including the line ending, if present.
    pub span: Span,
    /// Span excluding the line ending and trailing whitespace.
    pub content: Span,
    /// Structural classification of the line.
    pub kind: LineKind,
    /// Directive parsed from a comment line, if any.
    pub directive: Option<Directive>,
}

/// Splits `source` into lines without allocating strings.
///
/// Only `LF` ends a line; a preceding `CR` is treated as part of the line
/// ending and excluded from [`Line::content`]. An empty source yields one
/// empty line so block splitting always has a span to work with.
#[must_use = "lex_lines returns the structural view of the document"]
pub fn lex_lines(source: &str) -> Vec<Line> {
    if source.is_empty() {
        return vec![Line {
            span: Span::new(0, 0),
            content: Span::new(0, 0),
            kind: LineKind::Blank,
            directive: None,
        }];
    }

    let mut lines = Vec::new();
    let mut start = 0usize;
    for (offset, byte) in source.bytes().enumerate() {
        if byte != b'\n' {
            continue;
        }
        lines.push(make_line(source, start, offset + 1));
        start = offset + 1;
    }
    if start < source.len() {
        lines.push(make_line(source, start, source.len()));
    }
    lines
}

/// Builds one line from its half-open byte range.
fn make_line(source: &str, start: usize, end: usize) -> Line {
    let mut content_end = end;
    if content_end > start && source.as_bytes().get(content_end - 1) == Some(&b'\n') {
        content_end -= 1;
    }
    if content_end > start && source.as_bytes().get(content_end - 1) == Some(&b'\r') {
        content_end -= 1;
    }
    while content_end > start
        && source
            .as_bytes()
            .get(content_end - 1)
            .is_some_and(u8::is_ascii_whitespace)
    {
        content_end -= 1;
    }
    // Leading whitespace stays in the content span: indentation carries
    // meaning for URL continuations and body bytes (D-023).
    let content = Span::new(start, content_end);
    let text = content.text(source);
    let trimmed = text.trim();
    let (kind, directive) = if trimmed.starts_with("###") {
        (LineKind::Separator, None)
    } else if trimmed.starts_with('@') && trimmed.contains('=') {
        (LineKind::FileVariable, None)
    } else if let Some(rest) = trimmed
        .strip_prefix("//")
        .or_else(|| trimmed.strip_prefix('#'))
    {
        let marker_len = if trimmed.starts_with("//") { 2 } else { 1 };
        let leading = text.len() - trimmed.len();
        let comment_start = content.start + leading + marker_len;
        let directive = parse_directive(comment_start, rest);
        (LineKind::Comment, directive)
    } else if trimmed.is_empty() {
        (LineKind::Blank, None)
    } else {
        (LineKind::Text, None)
    };

    Line {
        span: Span::new(start, end),
        content,
        kind,
        directive,
    }
}

/// Parses a `# @directive [argument]` or `// @directive [argument]` line.
///
/// `rest` is the text after the comment marker; `comment_start` is the byte
/// offset of that text, used to compute the directive span. Unrecognised
/// directive names are left as ordinary comments.
fn parse_directive(comment_start: usize, rest: &str) -> Option<Directive> {
    let leading = rest.len() - rest.trim_start().len();
    let marker = rest.trim_start().strip_prefix('@')?;
    let name_len = marker
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count();
    if name_len == 0 {
        return None;
    }
    let name = &marker[..name_len];
    let kind = match name {
        "name" => DirectiveKind::Name,
        "no-redirect" => DirectiveKind::NoRedirect,
        "no-cookie-jar" => DirectiveKind::NoCookieJar,
        "note" => DirectiveKind::Note,
        "env" => DirectiveKind::Env,
        "prompt" => DirectiveKind::Prompt,
        _ => return None,
    };

    let argument = marker[name_len..].trim();
    let directive_start = comment_start + leading;
    let whitespace_len = marker[name_len..].len() - argument.len();
    let argument_start = directive_start + 1 + name_len + whitespace_len;
    let argument_end = argument_start + argument.len();
    Some(Directive {
        span: Span::new(directive_start, argument_end),
        kind,
        argument: (!argument.is_empty()).then(|| argument.to_owned()),
        argument_span: (!argument.is_empty()).then_some(Span::new(argument_start, argument_end)),
    })
}

/// Returns the text of a line's content span.
#[must_use = "use this helper instead of slicing raw byte offsets"]
pub fn line_text<'a>(source: &'a str, line: &Line) -> &'a str {
    line.content.text(source)
}

/// Returns the title following a `###` separator, if present.
#[must_use = "separator titles are optional"]
pub fn separator_title(source: &str, line: &Line) -> Option<Spanned<String>> {
    if line.kind != LineKind::Separator {
        return None;
    }
    let text = line_text(source, line);
    let after_hashes = text.trim_start_matches('#');
    if !after_hashes.starts_with(char::is_whitespace) {
        return None;
    }
    let title = after_hashes.trim();
    if title.is_empty() {
        return None;
    }
    let start = line.content.start + (text.len() - title.len());
    Some(Spanned::new(
        title.to_owned(),
        Span::new(start, start + title.len()),
    ))
}

#[cfg(test)]
mod tests {
    use super::{lex_lines, line_text, separator_title, DirectiveKind, LineKind};

    #[test]
    fn lexes_lf_crlf_and_final_line_without_newline() {
        let source = "### one\r\nGET http://x\nlast";
        let lines = lex_lines(source);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].span, super::Span::new(0, 9));
        assert_eq!(line_text(source, &lines[0]), "### one");
        assert_eq!(lines[1].span, super::Span::new(9, 22));
        assert_eq!(line_text(source, &lines[1]), "GET http://x");
        assert_eq!(lines[2].span, super::Span::new(22, 26));
        assert_eq!(lines[2].kind, LineKind::Text);
    }

    #[test]
    fn classifies_comments_directives_variables_and_separators() {
        let source = "###\n@host = https://example.com\n# @name login\n// @no-cookie-jar\n# plain\n// plain\n\nGET http://x\n";
        let lines = lex_lines(source);
        let kinds: Vec<_> = lines.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds,
            vec![
                LineKind::Separator,
                LineKind::FileVariable,
                LineKind::Comment,
                LineKind::Comment,
                LineKind::Comment,
                LineKind::Comment,
                LineKind::Blank,
                LineKind::Text,
            ]
        );
        assert_eq!(
            lines[2].directive.as_ref().map(|d| d.kind),
            Some(DirectiveKind::Name)
        );
        assert_eq!(
            lines[2]
                .directive
                .as_ref()
                .and_then(|d| d.argument.as_deref()),
            Some("login")
        );
        assert_eq!(
            lines[3].directive.as_ref().map(|d| d.kind),
            Some(DirectiveKind::NoCookieJar)
        );
        assert!(lines[4].directive.is_none());
    }

    #[test]
    fn directive_spans_point_at_the_at_sign() {
        let source = "# @name login\n";
        let lines = lex_lines(source);
        assert!(lines[0].directive.is_some());
        assert_eq!(
            lines[0].directive.as_ref().map(|directive| directive.span),
            Some(super::Span::new(2, 13))
        );
        assert_eq!(
            lines[0].directive.as_ref().map(|d| d.span.text(source)),
            Some("@name login")
        );
    }

    #[test]
    fn separator_titles_keep_source_byte_offsets() {
        let source = "### 😀 named\nGET http://x\n";
        let lines = lex_lines(source);
        let title = separator_title(source, &lines[0]);
        assert!(title.is_some());
        let title = title.as_ref();
        assert_eq!(title.map(|t| t.value.as_str()), Some("😀 named"));
        assert_eq!(title.map(|t| t.span.text(source)), Some("😀 named"));
    }

    #[test]
    fn empty_source_has_one_empty_line() {
        let lines = lex_lines("");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].kind, LineKind::Blank);
        assert_eq!(lines[0].span, super::Span::new(0, 0));
    }
}
