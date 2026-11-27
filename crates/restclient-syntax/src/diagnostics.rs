//! Syntax diagnostics for `.http` documents (M2-T7).
//!
//! Diagnostics are byte-span based and independent of LSP types. Semantic
//! problems (unresolved variables, cycles, unknown request names) belong to
//! `restclient-core`; this module only reports malformed syntax that the
//! parser can recognise without I/O.

use std::collections::HashSet;

use crate::{
    body::{media_type, parse_boundary},
    header_value_text, line_text, parse_file_variable, parse_request_line, request_headers_start,
    split_blocks,
    template::utf8_width,
    Body, Document, Line, LineKind, Span,
};

/// How strongly a diagnostic should be presented to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Severity {
    /// The construct cannot be parsed as intended.
    Error,
    /// The construct is valid but suspicious or unsupported by Zed.
    Warning,
    /// Optional information that does not block sending.
    Hint,
}

/// Stable machine-readable identifier for a syntax diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DiagnosticCode {
    /// `{{` has no matching `}}`.
    UnclosedVariable,
    /// `{{}}` contains no expression.
    EmptyVariable,
    /// An `@name = value` line could not be parsed.
    MalformedFileVariable,
    /// A `# @directive` name is not recognised.
    UnknownDirective,
    /// More than one request uses the same `@name`.
    DuplicateRequestName,
    /// A block contains comments or directives but no request line.
    MissingRequestLine,
    /// A request line has a method but no target.
    MissingRequestTarget,
    /// A header line starts with `:`.
    EmptyHeaderName,
    /// A header name contains whitespace.
    InvalidHeaderName,
    /// `multipart/form-data` has no usable `boundary` parameter.
    MultipartBoundaryMissing,
    /// Multipart body has no matching `--boundary`/`--boundary--` delimiters.
    MultipartDelimitersMissing,
    /// A multipart body has no `--boundary--` closing delimiter.
    MultipartNotClosed,
}

impl DiagnosticCode {
    /// Returns the stable string used in LSP diagnostics and CLI output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnclosedVariable => "unclosed-variable",
            Self::EmptyVariable => "empty-variable",
            Self::MalformedFileVariable => "malformed-file-variable",
            Self::UnknownDirective => "unknown-directive",
            Self::DuplicateRequestName => "duplicate-request-name",
            Self::MissingRequestLine => "missing-request-line",
            Self::MissingRequestTarget => "missing-request-target",
            Self::EmptyHeaderName => "empty-header-name",
            Self::InvalidHeaderName => "invalid-header-name",
            Self::MultipartBoundaryMissing => "multipart-boundary-missing",
            Self::MultipartDelimitersMissing => "multipart-delimiters-missing",
            Self::MultipartNotClosed => "multipart-not-closed",
        }
    }
}

/// One syntax diagnostic with a byte span into the original source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Byte span covering the offending source text.
    pub span: Span,
    /// Presentation severity.
    pub severity: Severity,
    /// Stable identifier for this kind of problem.
    pub code: DiagnosticCode,
    /// Human-readable explanation.
    pub message: String,
}

impl Diagnostic {
    /// Creates a diagnostic. Kept private so all messages stay consistent.
    fn new(span: Span, severity: Severity, code: DiagnosticCode, message: &str) -> Self {
        Self {
            span,
            severity,
            code,
            message: message.to_owned(),
        }
    }
}

/// Computes syntax diagnostics for a parsed document.
///
/// This function never panics and never modifies the AST. Diagnostics are
/// grouped by check (block structure, templates, then request-wide checks);
/// callers that need source order should sort by [`Diagnostic::span`].
#[must_use = "diagnose_document returns the syntax diagnostics"]
pub fn diagnose_document(source: &str, document: &Document) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for block in split_blocks(source) {
        let request_at = block
            .lines
            .iter()
            .position(|line| line.kind == LineKind::Text);
        let variable_end = request_at.unwrap_or(block.lines.len());

        for line in &block.lines[..variable_end] {
            if line.kind == LineKind::FileVariable && parse_file_variable(source, line).is_none() {
                diagnostics.push(Diagnostic::new(
                    line.content,
                    Severity::Error,
                    DiagnosticCode::MalformedFileVariable,
                    "expected `@name = value` with a name made of letters, digits, `_` or `-`",
                ));
            }
        }

        for line in &block.lines {
            if line.kind == LineKind::Comment {
                if let Some(span) = unknown_directive_span(source, line) {
                    diagnostics.push(Diagnostic::new(
                        span,
                        Severity::Warning,
                        DiagnosticCode::UnknownDirective,
                        "unrecognised request directive",
                    ));
                }
            }
        }

        match request_at {
            None => {
                let has_content = block.lines.iter().any(|line| line.kind != LineKind::Blank);
                let has_variable = block
                    .lines
                    .iter()
                    .any(|line| line.kind == LineKind::FileVariable);
                if has_content && !has_variable {
                    diagnostics.push(Diagnostic::new(
                        block.span,
                        Severity::Warning,
                        DiagnosticCode::MissingRequestLine,
                        "this block has no request line",
                    ));
                }
            }
            Some(index) => {
                if parse_request_line(source, &block).is_none() {
                    diagnostics.push(Diagnostic::new(
                        block.lines[index].content,
                        Severity::Error,
                        DiagnosticCode::MissingRequestTarget,
                        "expected a URL after the HTTP method",
                    ));
                }
                if let Some(header_start) = request_headers_start(source, &block) {
                    diagnose_headers(source, &block.lines, header_start, &mut diagnostics);
                }
            }
        }
    }

    diagnose_templates(source, &mut diagnostics);
    diagnose_requests(source, document, &mut diagnostics);
    diagnostics
}

/// Reports malformed header names in the header region of one block.
fn diagnose_headers(source: &str, lines: &[crate::Line], start: usize, out: &mut Vec<Diagnostic>) {
    let mut index = start;
    while let Some(line) = lines.get(index) {
        if line.kind == LineKind::Blank {
            break;
        }
        if line.kind == LineKind::Comment {
            index += 1;
            continue;
        }
        let text = line_text(source, line);
        let trimmed = text.trim_start();
        if trimmed.is_empty() {
            index += 1;
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            index += 1;
            continue;
        };
        let name = trimmed[..colon].trim();
        if name.is_empty() {
            out.push(Diagnostic::new(
                line.content,
                Severity::Error,
                DiagnosticCode::EmptyHeaderName,
                "header name must not be empty",
            ));
        } else if name.bytes().any(|byte| byte.is_ascii_whitespace()) {
            out.push(Diagnostic::new(
                line.content,
                Severity::Error,
                DiagnosticCode::InvalidHeaderName,
                "header name must not contain whitespace",
            ));
        }
        index += 1;
    }
}

/// Reports unclosed and empty variable templates on non-comment lines.
fn diagnose_templates(source: &str, out: &mut Vec<Diagnostic>) {
    for line in crate::lex_lines(source) {
        if line.kind == LineKind::Comment {
            continue;
        }
        let text = line_text(source, &line);
        let mut cursor = 0usize;
        while cursor < text.len() {
            if text[cursor..].starts_with("\\{{") {
                cursor += 3;
                continue;
            }
            if text[cursor..].starts_with("{{") {
                if let Some(close_relative) = text[cursor + 2..].find("}}") {
                    let close = cursor + 2 + close_relative;
                    if text[cursor + 2..close].trim().is_empty() {
                        out.push(Diagnostic::new(
                            Span::new(line.content.start + cursor, line.content.start + close + 2),
                            Severity::Error,
                            DiagnosticCode::EmptyVariable,
                            "variable expression must not be empty",
                        ));
                    }
                    cursor = close + 2;
                    continue;
                }
                out.push(Diagnostic::new(
                    Span::new(line.content.start + cursor, line.content.end),
                    Severity::Error,
                    DiagnosticCode::UnclosedVariable,
                    "unclosed `{{`; expected a matching `}}`",
                ));
                break;
            }
            cursor += utf8_width(text.as_bytes()[cursor]);
        }
    }
}

/// Reports duplicate names and malformed multipart declarations.
fn diagnose_requests(source: &str, document: &Document, out: &mut Vec<Diagnostic>) {
    let mut names = HashSet::new();
    for request in document.requests() {
        if let Some(name) = &request.name {
            if !names.insert(name.value.as_str()) {
                out.push(Diagnostic::new(
                    name.span,
                    Severity::Error,
                    DiagnosticCode::DuplicateRequestName,
                    "duplicate request name; use a unique `# @name`",
                ));
            }
        }
        diagnose_multipart(source, request, out);
    }
}

/// Checks multipart Content-Type parameters against the parsed body.
fn diagnose_multipart(source: &str, request: &crate::RequestBlock, out: &mut Vec<Diagnostic>) {
    let Some(header) = request.header("content-type") else {
        return;
    };
    let value = header_value_text(source, header);
    if !media_type(&value).eq_ignore_ascii_case("multipart/form-data") {
        return;
    }
    let Some(boundary) = parse_boundary(&value) else {
        out.push(Diagnostic::new(
            header.value.span,
            Severity::Error,
            DiagnosticCode::MultipartBoundaryMissing,
            "multipart/form-data requires a `boundary` parameter",
        ));
        return;
    };

    match &request.body {
        Some(body) => match &body.value {
            Body::Multipart { .. } => {
                let closing = format!("--{boundary}--");
                let has_closing = body
                    .span
                    .text(source)
                    .lines()
                    .any(|line| line.trim() == closing);
                if !has_closing {
                    out.push(Diagnostic::new(
                        body.span,
                        Severity::Error,
                        DiagnosticCode::MultipartNotClosed,
                        "multipart body has no closing `--boundary--` delimiter",
                    ));
                }
            }
            _ => out.push(Diagnostic::new(
                body.span,
                Severity::Error,
                DiagnosticCode::MultipartDelimitersMissing,
                "multipart body has no `--boundary` delimiters",
            )),
        },
        None => out.push(Diagnostic::new(
            header.value.span,
            Severity::Error,
            DiagnosticCode::MultipartDelimitersMissing,
            "multipart body has no `--boundary` delimiters",
        )),
    }
}

/// Returns the span of an unrecognised `# @directive` name, if any.
fn unknown_directive_span(source: &str, line: &Line) -> Option<Span> {
    let text = line_text(source, line);
    let trimmed = text.trim_start();
    let after_marker = trimmed
        .strip_prefix("//")
        .or_else(|| trimmed.strip_prefix('#'))?;
    let rest = after_marker.trim_start();
    let marker = rest.strip_prefix('@')?;
    let name_len = marker
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count();
    if name_len == 0 {
        return None;
    }
    let name = &marker[..name_len];
    if matches!(
        name,
        "name" | "no-redirect" | "no-cookie-jar" | "note" | "env" | "prompt"
    ) {
        return None;
    }
    let leading_text = text.len() - trimmed.len();
    let marker_len = trimmed.len() - after_marker.len();
    let comment_whitespace = after_marker.len() - rest.len();
    let start = line.content.start + leading_text + marker_len + comment_whitespace;
    Some(Span::new(start, start + 1 + name_len))
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::{diagnose_document, DiagnosticCode, Severity};
    use crate::{parse_document, parse_document_with_diagnostics};

    fn codes(source: &str) -> Vec<(DiagnosticCode, String)> {
        let document = parse_document(source);
        diagnose_document(source, &document)
            .into_iter()
            .map(|diagnostic| (diagnostic.code, diagnostic.message))
            .collect()
    }

    fn error_codes(source: &str) -> Vec<DiagnosticCode> {
        let document = parse_document(source);
        diagnose_document(source, &document)
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    #[test]
    fn reports_unclosed_and_empty_variables() {
        assert!(error_codes("GET /a?q={{oops\n").contains(&DiagnosticCode::UnclosedVariable));
        assert!(error_codes("GET /a?q={{}}\n").contains(&DiagnosticCode::EmptyVariable));
        let document = parse_document("GET /a?q=\\{{literal}}\n");
        assert_eq!(
            diagnose_document("GET /a?q=\\{{literal}}\n", &document).len(),
            0
        );
    }

    #[test]
    fn reports_malformed_file_variables_and_unknown_directives() {
        let source = "@bad name = x\n# @bogus value\nGET /a\n";
        let found = codes(source);
        assert!(found
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::MalformedFileVariable));
        assert!(found
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::UnknownDirective));
        let valid = "@host = https://example.com\n# @env staging\nGET {{host}}/a\n";
        assert_eq!(codes(valid).len(), 0);
    }

    #[test]
    fn reports_duplicate_names_and_missing_request_parts() {
        let source = concat!(
            "### one\n",
            "# @name login\n",
            "GET /a\n",
            "### two\n",
            "# @name login\n",
            "GET /b\n",
            "### three\n",
            "# note only\n"
        );
        let found = codes(source);
        assert_eq!(
            found
                .iter()
                .filter(|(code, _)| *code == DiagnosticCode::DuplicateRequestName)
                .count(),
            1
        );
        assert!(found
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::MissingRequestLine));

        let missing_target = error_codes("GET\n");
        assert!(missing_target.contains(&DiagnosticCode::MissingRequestTarget));
    }

    #[test]
    fn reports_invalid_header_names() {
        assert!(error_codes("GET /a\n: value\n").contains(&DiagnosticCode::EmptyHeaderName));
        assert!(
            error_codes("GET /a\nBad Name: value\n").contains(&DiagnosticCode::InvalidHeaderName)
        );
        assert_eq!(codes("GET /a\nX-Name: value\n").len(), 0);
    }

    #[test]
    fn reports_multipart_problems() {
        let no_boundary = "POST /a\nContent-Type: multipart/form-data\n\n--bound\n";
        assert!(error_codes(no_boundary).contains(&DiagnosticCode::MultipartBoundaryMissing));

        let no_delimiters = "POST /a\nContent-Type: multipart/form-data; boundary=b\n\nraw\n";
        assert!(error_codes(no_delimiters).contains(&DiagnosticCode::MultipartDelimitersMissing));

        let not_closed = "POST /a\nContent-Type: multipart/form-data; boundary=b\n\n--b\nname: x\n";
        assert!(error_codes(not_closed).contains(&DiagnosticCode::MultipartNotClosed));

        let closed = "POST /a\nContent-Type: multipart/form-data; boundary=b\n\n--b\n\nok\n--b--\n";
        assert_eq!(error_codes(closed).len(), 0);
    }

    #[test]
    fn fixtures_produce_no_diagnostics() {
        for source in [
            include_str!("../../../tests/fixtures/http/queries.http"),
            include_str!("../../../tests/fixtures/http/variables.http"),
        ] {
            let document = parse_document(source);
            let diagnostics = diagnose_document(source, &document);
            assert_eq!(diagnostics.len(), 0);
        }
    }

    #[test]
    fn empty_and_odd_sources_do_not_panic() {
        for source in ["", "\n", "###\n", "\u{0}\u{0}", "GET /{{a", "{{\u{0}"] {
            let document = parse_document(source);
            let _ = diagnose_document(source, &document);
        }
    }

    #[test]
    fn arbitrary_sources_never_panic_and_diagnostic_spans_stay_in_bounds() {
        // A deterministic smoke test; M2-T8 adds proptest and fuzz targets.
        let alphabet = [
            'G', 'E', 'T', 'P', '@', '=', ':', '{', '}', '\\', '\n', '\r', ' ', '😀', '\u{0}',
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let alphabet_len = u64::try_from(alphabet.len()).unwrap_or(1);
        for _ in 0..500 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = (state % 96) as usize;
            let mut source = String::new();
            for _ in 0..length {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let index = usize::try_from(state % alphabet_len).unwrap_or(0);
                source.push(alphabet[index]);
            }

            let result = parse_document_with_diagnostics(&source);
            assert_eq!(result.document.source_len, source.len());
            for diagnostic in result.diagnostics {
                assert!(diagnostic.span.start <= diagnostic.span.end);
                assert!(diagnostic.span.end <= source.len());
                assert!(source.is_char_boundary(diagnostic.span.start));
                assert!(source.is_char_boundary(diagnostic.span.end));
            }
        }
    }
}
