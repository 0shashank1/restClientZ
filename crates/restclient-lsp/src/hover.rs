//! Hover for variables, headers and named-request response previews (M8-T3).
//!
//! Resolved values are always passed through [`ResolvedValue::masked`], and
//! response previews only expose structure and metadata: body scalars are
//! replaced with `***` before they reach a hover payload. Missing or invalid
//! expressions produce no hover rather than invented text.

use std::collections::BTreeMap;

use restclient_core::{parse_request_variable, Resolver, MASK, SYSTEM_VARIABLES};
use restclient_syntax::{parse_document, Span};
use serde_json::Value;
use tower_lsp_server::ls_types::{Hover, HoverContents, MarkupContent, MarkupKind, Position};

use crate::{
    completion::{is_header_name, request_name},
    position::from_lsp_position,
    runtime::NativeSystemProvider,
    DocumentSnapshot, ExecutionRecord, Settings,
};

const HEADER_DOCS: &[(&str, &str)] = &[
    (
        "Accept",
        "Advertises the media types the client can handle, for example `application/json`.",
    ),
    (
        "Accept-Charset",
        "Advertises acceptable character encodings, for example `utf-8`.",
    ),
    (
        "Authorization",
        "Carries credentials such as `Basic` or `Bearer`. Values are secrets and stay masked in hover.",
    ),
    (
        "Cache-Control",
        "Controls caching with directives such as `no-cache`, `no-store` or `max-age`.",
    ),
    (
        "Content-Type",
        "Describes the request body media type, optionally with a `charset`.",
    ),
    ("Cookie", "Sends stored cookies with the request. Values stay masked."),
    ("Host", "Sets the target host and optional port for the request."),
    ("User-Agent", "Identifies the client making the request."),
    (
        "X-Request-Type",
        "REST Client hint used to select JSON, XML or GraphQL handling.",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Expression,
    HeaderName,
    RequestName,
}

struct Target<'a> {
    kind: TargetKind,
    text: &'a str,
    span: Span,
}

fn locate(line: &str, line_start: usize, cursor: usize) -> Option<Target<'_>> {
    let offset = cursor.saturating_sub(line_start);
    let before = line.get(..offset)?;
    let after = line.get(offset..)?;

    if let Some(open) = before.rfind("{{") {
        if let Some(close) = after.find("}}") {
            let start = open + 2;
            let end = offset + close;
            if end > start {
                return Some(Target {
                    kind: TargetKind::Expression,
                    text: line.get(start..end)?,
                    span: Span::new(line_start + open, line_start + end + 2),
                });
            }
        }
    }

    let trimmed = line.trim();
    if let Some(name) = request_name(trimmed) {
        if let Some(index) = line.find(name) {
            if offset >= index && offset <= index + name.len() {
                return Some(Target {
                    kind: TargetKind::RequestName,
                    text: name,
                    span: Span::new(line_start + index, line_start + index + name.len()),
                });
            }
        }
    }

    if let Some(colon) = line.find(':') {
        if offset <= colon {
            let name = line.get(..colon)?.trim();
            let leading = line.len() - line.trim_start().len();
            if is_header_name(name) && offset >= leading && offset <= leading + name.len() {
                return Some(Target {
                    kind: TargetKind::HeaderName,
                    text: name,
                    span: Span::new(line_start + leading, line_start + leading + name.len()),
                });
            }
        }
    }
    None
}

fn header_doc(name: &str) -> Option<String> {
    HEADER_DOCS
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, documentation)| format!("**{name}**\n\n{documentation}"))
}

fn redact(value: &mut Value) {
    match value {
        Value::Array(items) => {
            for item in items {
                redact(item);
            }
        }
        Value::Object(entries) => {
            for (_, child) in entries {
                redact(child);
            }
        }
        Value::Null => {}
        _ => *value = Value::String(MASK.to_owned()),
    }
}

fn redacted_json_preview(body: &[u8]) -> Option<String> {
    let mut value: Value = serde_json::from_slice(body).ok()?;
    redact(&mut value);
    let text = serde_json::to_string(&value).ok()?;
    Some(text.chars().take(240).collect())
}

fn response_preview(record: &ExecutionRecord) -> String {
    let name = record.name.as_deref().unwrap_or("request");
    let mut lines = vec![
        format!("**{name} — last response**"),
        format!(
            "status {} · {} ms · {} bytes{}",
            record.response.status,
            record.response.timing.total.as_millis(),
            record.response.body.len(),
            if record.response.truncated {
                " (truncated)"
            } else {
                ""
            }
        ),
    ];
    if let Some(preview) = redacted_json_preview(&record.response.body) {
        lines.push(format!("body structure: `{preview}`"));
    }
    lines.join("\n\n")
}

fn expression_hover(
    expression: &str,
    source: &str,
    settings: &Settings,
    records: &[ExecutionRecord],
) -> Option<String> {
    let expression = expression.trim();
    if parse_request_variable(expression).is_ok() {
        let owner = expression.split('.').next().unwrap_or_default();
        let record = records
            .iter()
            .rev()
            .find(|record| record.name.as_deref() == Some(owner))?;
        return Some(response_preview(record));
    }

    let document = parse_document(source);
    let resolver = Resolver::from_document(&document, settings.environment_set())
        .with_system_provider(NativeSystemProvider::new(BTreeMap::new()));
    let value = resolver.resolve(expression).ok()?;
    let mut lines = Vec::new();
    if expression.starts_with('$') {
        let head = expression.split_whitespace().next().unwrap_or_default();
        if let Some((_, description)) = SYSTEM_VARIABLES.iter().find(|(name, _)| head == *name) {
            lines.push(format!("**{head}** — {description}"));
        }
    }
    lines.push(format!("value: `{}`", value.masked()));
    Some(lines.join("\n\n"))
}

/// Builds a hover for the token under `position`, or `None` when the position
/// has no documented token or resolvable value.
///
/// Environment, request-variable and system-variable values are masked before
/// they enter the result; response previews redact every body scalar.
#[must_use]
pub fn hover_at(
    snapshot: &DocumentSnapshot,
    position: Position,
    settings: &Settings,
    records: &[ExecutionRecord],
) -> Option<Hover> {
    let source = snapshot.text();
    let index = snapshot.line_index();
    let cursor = index.position_to_byte(source, from_lsp_position(position));
    let line = index.line_byte_range(source, position.line)?;
    let target = locate(source.get(line.start..line.end)?, line.start, cursor)?;
    let value = match target.kind {
        TargetKind::HeaderName => header_doc(target.text),
        TargetKind::RequestName => records
            .iter()
            .rev()
            .find(|record| record.name.as_deref() == Some(target.text))
            .map(response_preview),
        TargetKind::Expression => expression_hover(target.text, source, settings, records),
    }?;
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value,
        }),
        range: Some(snapshot.byte_range(target.span)),
    })
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::{collections::BTreeMap, str::FromStr, time::Duration};

    use restclient_http::{PreparedRequest, RawResponse};
    use tower_lsp_server::ls_types::{
        DidOpenTextDocumentParams, Hover, HoverContents, Position, TextDocumentItem, Uri,
    };

    use super::hover_at;
    use crate::{DocumentSnapshot, DocumentStore, ExecutionRecord, Settings};

    const URI: &str = "file:///hover.http";

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let uri = Uri::from_str(URI).expect("valid uri");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "http".into(),
                version: 1,
                text: text.into(),
            },
        });
        store.snapshot(&uri).expect("open document")
    }

    fn settings_with_token(value: &str) -> Settings {
        let mut settings = Settings::default();
        settings.environments.insert(
            "dev".to_owned(),
            BTreeMap::from([("token".to_owned(), value.to_owned())]),
        );
        settings.active_environment = Some("dev".to_owned());
        settings
    }

    fn contents(hover: Option<Hover>) -> String {
        match hover.expect("hover").contents {
            HoverContents::Markup(markup) => markup.value,
            HoverContents::Scalar(text) => format!("{text:?}"),
            HoverContents::Array(_) => "array".to_owned(),
        }
    }

    fn response_record() -> ExecutionRecord {
        let mut response = RawResponse::new(
            200,
            "OK",
            "HTTP/1.1",
            br#"{"token":"secret-value","count":7}"#,
        );
        response.timing.total = Duration::from_millis(42);
        ExecutionRecord {
            id: "login".to_owned(),
            name: Some("login".to_owned()),
            request: PreparedRequest::new("POST", "https://example.test/login"),
            response,
        }
    }

    #[test]
    fn header_hover_documents_common_headers() {
        let document = snapshot("GET / HTTP/1.1\nAccept: application/json\n");
        let hover = hover_at(&document, Position::new(1, 2), &Settings::default(), &[]);
        let text = contents(hover);
        assert!(text.contains("**Accept**"));
        assert!(text.contains("media types"));
    }

    #[test]
    fn secret_environment_value_is_masked() {
        let document = snapshot("GET / HTTP/1.1\nAuthorization: Bearer {{token}}\n");
        let settings = settings_with_token("hover-secret-value");
        let hover = hover_at(&document, Position::new(1, 27), &settings, &[]);
        let text = contents(hover);
        assert!(text.contains("value: `***`"));
        assert!(!text.contains("hover-secret-value"));
    }

    #[test]
    fn public_file_variable_resolves() {
        let document = snapshot("@host = https://example.test\nGET {{host}} HTTP/1.1\n");
        let hover = hover_at(&document, Position::new(1, 8), &Settings::default(), &[]);
        assert!(contents(hover).contains("https://example.test"));
    }

    #[test]
    fn system_variable_hover_shows_documentation() {
        let document = snapshot("GET / HTTP/1.1\nX-Trace: {{$guid}}\n");
        let hover = hover_at(&document, Position::new(1, 12), &Settings::default(), &[]);
        let text = contents(hover);
        assert!(text.contains("**$guid**"));
        assert!(text.contains("random GUID"));
    }

    #[test]
    fn unresolved_expression_has_no_hover() {
        let document = snapshot("GET / HTTP/1.1\nX-Token: {{missing}}\n");
        assert!(hover_at(&document, Position::new(1, 12), &Settings::default(), &[]).is_none());
    }

    #[test]
    fn named_request_preview_redacts_body_values() {
        let document = snapshot("# @name login\nPOST /login HTTP/1.1\n");
        let hover = hover_at(
            &document,
            Position::new(0, 10),
            &Settings::default(),
            &[response_record()],
        );
        let text = contents(hover);
        assert!(text.contains("status 200"));
        assert!(text.contains("42 ms"));
        assert!(text.contains("***"));
        assert!(!text.contains("secret-value"));
    }

    #[test]
    fn request_variable_hover_uses_named_record() {
        let document = snapshot("GET / HTTP/1.1\nX-Token: {{login.response.body.$.token}}\n");
        let hover = hover_at(
            &document,
            Position::new(1, 14),
            &Settings::default(),
            &[response_record()],
        );
        let text = contents(hover);
        assert!(text.contains("**login — last response**"));
        assert!(!text.contains("secret-value"));
    }

    #[test]
    fn hover_snapshots_are_stable() {
        let document = snapshot(concat!(
            "@host = https://example.test\n",
            "# @name login\n",
            "POST {{host}}/login HTTP/1.1\n",
            "Content-Type: application/json\n",
            "Authorization: Bearer {{token}}\n",
            "X-Trace: {{$guid}}\n",
        ));

        insta::assert_snapshot!(
            "hover_header_name",
            contents(hover_at(
                &document,
                Position::new(3, 2),
                &Settings::default(),
                &[]
            ))
        );
        insta::assert_snapshot!(
            "hover_secret_environment_value",
            contents(hover_at(
                &document,
                Position::new(4, 27),
                &settings_with_token("snapshot-secret"),
                &[]
            ))
        );
        insta::assert_snapshot!(
            "hover_file_variable",
            contents(hover_at(
                &document,
                Position::new(2, 11),
                &Settings::default(),
                &[]
            ))
        );
        let system = contents(hover_at(
            &document,
            Position::new(5, 13),
            &Settings::default(),
            &[],
        ));
        let documentation = system
            .lines()
            .next()
            .expect("system hover has documentation")
            .to_owned();
        insta::assert_snapshot!("hover_system_variable", documentation);
        insta::assert_snapshot!(
            "hover_named_response",
            contents(hover_at(
                &document,
                Position::new(1, 10),
                &Settings::default(),
                &[response_record()],
            ))
        );
    }
}
