//! Completion providers (M8-T1/T2, D-072/D-073).
//!
//! Method, header and header-value completions come from fixed tables and a
//! small line classifier. Interpolation completions use names collected from
//! the document and secret-free names supplied by the settings store; no
//! environment or file-variable *values* and no I/O are read, so this module
//! stays safe to call directly from the LSP message loop.

use std::collections::BTreeSet;

use restclient_core::SYSTEM_VARIABLES;
use restclient_syntax::Span;
use tower_lsp_server::ls_types::{
    CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Documentation,
    Position, Range, TextEdit,
};

use crate::{position::from_lsp_position, DocumentSnapshot};

const METHODS: &[&str] = &[
    "GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE",
];

const HEADERS: &[(&str, &str)] = &[
    ("Accept", "HTTP header"),
    ("Accept-Charset", "HTTP header"),
    ("Authorization", "HTTP header"),
    ("Cache-Control", "HTTP header"),
    ("Content-Type", "HTTP header"),
    ("Cookie", "HTTP header"),
    ("Host", "HTTP header"),
    ("User-Agent", "HTTP header"),
    ("X-Request-Type", "HTTP header"),
];

const VALUES: &[(&str, &[(&str, &str)])] = &[
    (
        "accept",
        &[
            ("application/json", "MIME type"),
            ("application/xml", "MIME type"),
            ("application/graphql", "MIME type"),
            ("text/plain", "MIME type"),
            ("text/html", "MIME type"),
            ("*/*", "MIME type"),
        ],
    ),
    (
        "content-type",
        &[
            ("application/json", "MIME type"),
            ("application/x-www-form-urlencoded", "MIME type"),
            ("multipart/form-data; boundary=", "MIME type"),
            ("text/plain; charset=utf-8", "MIME type"),
            ("application/xml", "MIME type"),
            ("application/graphql", "MIME type"),
        ],
    ),
    (
        "accept-charset",
        &[
            ("utf-8", "charset"),
            ("iso-8859-1", "charset"),
            ("us-ascii", "charset"),
        ],
    ),
    (
        "authorization",
        &[
            ("Basic ", "auth scheme"),
            ("Bearer ", "auth scheme"),
            ("Digest ", "auth scheme"),
            ("Token ", "auth scheme"),
        ],
    ),
    (
        "cache-control",
        &[
            ("no-cache", "directive"),
            ("no-store", "directive"),
            ("max-age=", "directive"),
        ],
    ),
    ("x-request-type", &[("graphql", "request type")]),
];

/// What kind of static completion applies at the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompletionContext<'a> {
    /// The request line's method token.
    Method,
    /// A header name at the start of a header line.
    HeaderName,
    /// A value for the named header.
    HeaderValue(&'a str),
}

/// Names available for `{{...}}` completions.
///
/// Values are deliberately absent: callers supply environment *names* only,
/// and the scanner below reads just declarations. Nothing here can include a
/// secret in a completion label, detail or documentation string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletionVariables {
    file_variables: Vec<String>,
    request_names: Vec<String>,
    environment_variables: Vec<String>,
}

impl CompletionVariables {
    /// Collects file variables and `# @name`/`// @name` request names from
    /// `text`, together with caller-provided environment names.
    ///
    /// `environment_names` must already be filtered to the active environment
    /// and `$shared` (see `Settings::visible_variable_names`).
    #[must_use]
    pub fn new(text: &str, environment_names: &[String]) -> Self {
        let mut file_variables = Vec::new();
        let mut request_names = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(declaration) = trimmed.strip_prefix('@') {
                if let Some((name, _)) = declaration.split_once('=') {
                    let name = name.trim();
                    if is_identifier(name)
                        && !file_variables.iter().any(|existing| existing == name)
                    {
                        file_variables.push(name.to_owned());
                    }
                }
                continue;
            }
            if let Some(name) = request_name(trimmed) {
                if !request_names.iter().any(|existing| existing == name) {
                    request_names.push(name.to_owned());
                }
            }
        }
        Self {
            file_variables,
            request_names,
            environment_variables: environment_names.to_vec(),
        }
    }
}

pub(crate) fn is_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub(crate) fn request_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('#').or_else(|| line.strip_prefix("//"))?;
    let rest = rest.trim_start().strip_prefix('@')?.trim_start();
    let rest = rest.strip_prefix("name")?.trim_start();
    let name = rest.split_whitespace().next()?;
    if is_identifier(name) {
        Some(name)
    } else {
        None
    }
}

pub(crate) fn is_header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn starts_with_ignore_case(candidate: &str, prefix: &str) -> bool {
    candidate.len() >= prefix.len()
        && candidate.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn request_line_started(previous_lines: &[&str]) -> bool {
    previous_lines
        .iter()
        .rev()
        .take_while(|line| !line.trim_start().starts_with("###"))
        .any(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
}

fn classify<'a>(prefix: &'a str, previous_lines: &[&str]) -> CompletionContext<'a> {
    let trimmed = prefix.trim_start();
    if let Some(colon) = trimmed.find(':') {
        let name = trimmed[..colon].trim_end();
        if is_header_name(name) {
            return CompletionContext::HeaderValue(name);
        }
    }
    let head = trimmed.trim_end();
    if !head.is_empty()
        && METHODS
            .iter()
            .any(|method| starts_with_ignore_case(method, head))
    {
        return CompletionContext::Method;
    }
    if request_line_started(previous_lines) {
        CompletionContext::HeaderName
    } else {
        CompletionContext::Method
    }
}

fn replacement_start(prefix: &str, context: CompletionContext<'_>) -> usize {
    match context {
        CompletionContext::Method | CompletionContext::HeaderName => {
            prefix.rfind([' ', '\t']).map_or(0, |index| index + 1)
        }
        CompletionContext::HeaderValue(_) => {
            let Some(colon) = prefix.find(':') else {
                return prefix.len();
            };
            let after = &prefix[colon + 1..];
            colon + 1 + (after.len() - after.trim_start().len())
        }
    }
}

fn item(
    label: &str,
    detail: &str,
    kind: CompletionItemKind,
    range: tower_lsp_server::ls_types::Range,
) -> CompletionItem {
    CompletionItem {
        label: label.to_owned(),
        kind: Some(kind),
        detail: Some(detail.to_owned()),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
            range,
            label.to_owned(),
        ))),
        ..CompletionItem::default()
    }
}

fn values_for(header: &str) -> &'static [(&'static str, &'static str)] {
    VALUES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(header))
        .map_or(&[], |(_, values)| values)
}

fn variable_item(
    label: &str,
    insert_text: &str,
    category: &str,
    description: &str,
    kind: CompletionItemKind,
    range: Range,
) -> CompletionItem {
    CompletionItem {
        label: label.to_owned(),
        kind: Some(kind),
        detail: Some(category.to_owned()),
        documentation: Some(Documentation::String(description.to_owned())),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
            range,
            insert_text.to_owned(),
        ))),
        ..CompletionItem::default()
    }
}

/// Byte offset just after the last unclosed `{{` on the current line.
fn interpolation_start(prefix: &str) -> Option<usize> {
    let open = prefix.rfind("{{")?;
    if prefix[open + 2..].contains("}}") {
        None
    } else {
        Some(open + 2)
    }
}

fn request_paths(name: &str) -> Vec<String> {
    vec![
        format!("{name}.response.status"),
        format!("{name}.response.body"),
        format!("{name}.response.body.$.token"),
        format!("{name}.response.headers.content-type"),
        format!("{name}.request.headers.X-Request-Id"),
    ]
}

fn variable_items(
    expression: &str,
    variables: &CompletionVariables,
    closer: &str,
    range: Range,
) -> Vec<CompletionItem> {
    let mut items = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |label: String, category: &str, description: &str| {
        if !seen.insert(label.clone()) {
            return;
        }
        let insert_text = format!("{label}{closer}");
        items.push(variable_item(
            &label,
            &insert_text,
            category,
            description,
            CompletionItemKind::VARIABLE,
            range,
        ));
    };

    if expression.starts_with('$') {
        for (name, description) in SYSTEM_VARIABLES {
            if name.starts_with(expression) {
                push((*name).to_owned(), "System variable", description);
            }
        }
        return items;
    }

    if let Some((owner, _)) = expression.split_once('.') {
        if variables.request_names.iter().any(|name| name == owner) {
            for path in request_paths(owner) {
                if path.starts_with(expression) {
                    push(path, "Request variable", "read from a named response");
                }
            }
        }
        return items;
    }

    for name in &variables.file_variables {
        if name.starts_with(expression) {
            push(name.clone(), "File variable", "declared as @name = value");
        }
    }
    for name in &variables.environment_variables {
        if name.starts_with(expression) {
            push(
                name.clone(),
                "Environment variable",
                "active environment or $shared",
            );
        }
    }
    for name in &variables.request_names {
        if name.starts_with(expression) {
            for path in request_paths(name) {
                push(path, "Request variable", "read from a named response");
            }
        }
    }
    if expression.is_empty() {
        for (name, description) in SYSTEM_VARIABLES {
            push((*name).to_owned(), "System variable", description);
        }
    }
    items
}

/// Builds completion items for the cursor position.
///
/// The replacement range and all ranges in the result are converted through
/// the document's [`restclient_syntax::LineIndex`], so `character` values count
/// UTF-16 code units even after multibyte text.
#[must_use]
pub fn static_completions(
    snapshot: &DocumentSnapshot,
    position: Position,
    variables: &CompletionVariables,
) -> CompletionResponse {
    let text = snapshot.text();
    let index = snapshot.line_index();
    let cursor = index.position_to_byte(text, from_lsp_position(position));
    let line = index
        .line_byte_range(text, position.line)
        .unwrap_or_else(|| Span::new(cursor, cursor));
    let line_start = line.start;
    let prefix = text.get(line_start..cursor).unwrap_or("");

    if let Some(body_start) = interpolation_start(prefix) {
        let body = prefix.get(body_start..).unwrap_or("");
        let token_start = body_start + (body.len() - body.trim_start().len());
        let expression = prefix.get(token_start..).unwrap_or("");
        let suffix = text.get(cursor..line.end).unwrap_or("");
        let closer = if suffix.starts_with("}}") { "" } else { "}}" };
        let range = snapshot.byte_range(Span::new(line_start + token_start, cursor));
        return CompletionResponse::Array(variable_items(expression, variables, closer, range));
    }

    let mut previous_lines = Vec::new();
    for line in 0..position.line {
        if let Some(prior) = index
            .line_byte_range(text, line)
            .and_then(|span| text.get(span.start..span.end))
        {
            previous_lines.push(prior.trim_end_matches(['\r', '\n']));
        }
    }
    let context = classify(prefix, &previous_lines);
    let token_start = replacement_start(prefix, context);
    let token = prefix.get(token_start..).unwrap_or("");
    let range = snapshot.byte_range(Span::new(line_start + token_start, cursor));

    match context {
        CompletionContext::Method => CompletionResponse::Array(
            METHODS
                .iter()
                .filter(|method| starts_with_ignore_case(method, token))
                .map(|method| item(method, "HTTP method", CompletionItemKind::METHOD, range))
                .collect(),
        ),
        CompletionContext::HeaderName => CompletionResponse::Array(
            HEADERS
                .iter()
                .filter(|(name, _)| starts_with_ignore_case(name, token))
                .map(|(name, detail)| item(name, detail, CompletionItemKind::FIELD, range))
                .collect(),
        ),
        CompletionContext::HeaderValue(header) => CompletionResponse::Array(
            values_for(header)
                .iter()
                .filter(|(value, _)| starts_with_ignore_case(value, token))
                .map(|(value, detail)| item(value, detail, CompletionItemKind::VALUE, range))
                .collect(),
        ),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use tower_lsp_server::ls_types::{
        CompletionResponse, DidOpenTextDocumentParams, Position, TextDocumentItem, Uri,
    };

    use super::{classify, static_completions, CompletionContext, CompletionVariables};
    use crate::{DocumentSnapshot, DocumentStore};

    fn snapshot(text: &str) -> DocumentSnapshot {
        let uri = Uri::from_str("file:///completion.http").expect("valid uri");
        let store = DocumentStore::new();
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri,
                language_id: "http".into(),
                version: 1,
                text: text.into(),
            },
        });
        store
            .snapshot(&Uri::from_str("file:///completion.http").expect("valid uri"))
            .expect("open document")
    }

    fn no_variables() -> super::CompletionVariables {
        super::CompletionVariables::default()
    }

    fn labels(response: CompletionResponse) -> Vec<String> {
        match response {
            CompletionResponse::Array(items) => {
                items.into_iter().map(|entry| entry.label).collect()
            }
            CompletionResponse::List(list) => {
                list.items.into_iter().map(|entry| entry.label).collect()
            }
        }
    }

    #[test]
    fn classifies_methods_headers_and_values() {
        assert_eq!(classify("", &[]), CompletionContext::Method);
        assert_eq!(classify("PO", &[]), CompletionContext::Method);
        assert_eq!(
            classify("", &["GET https://example.test HTTP/1.1"]),
            CompletionContext::HeaderName
        );
        assert_eq!(
            classify("GET https://example.test", &[]),
            CompletionContext::Method
        );
        assert_eq!(
            classify("Content-Type: application/", &[]),
            CompletionContext::HeaderValue("Content-Type")
        );
    }

    #[test]
    fn request_line_colon_is_not_a_header_value() {
        let context = classify("GET https://example.test", &[]);
        assert_eq!(context, CompletionContext::Method);
        assert_eq!(
            labels(static_completions(
                &snapshot("GET https://example.test"),
                Position::new(0, 3),
                &no_variables()
            )),
            vec!["GET"]
        );
    }

    #[test]
    fn method_and_header_completions_filter_the_token() {
        let document = snapshot("GET /one HTTP/1.1\nAuth");
        let methods = labels(static_completions(
            &document,
            Position::new(0, 0),
            &no_variables(),
        ));
        assert!(methods.iter().any(|label| label == "POST"));
        let headers = labels(static_completions(
            &document,
            Position::new(1, 4),
            &no_variables(),
        ));
        assert_eq!(headers, vec!["Authorization"]);
    }

    #[test]
    fn value_completion_uses_the_exact_header() {
        let document = snapshot("POST /one HTTP/1.1\nAccept: application/j");
        let values = labels(static_completions(
            &document,
            Position::new(1, 21),
            &no_variables(),
        ));
        assert_eq!(values, vec!["application/json"]);
        let unknown = labels(static_completions(
            &snapshot("POST /one HTTP/1.1\nX-Unknown: ap"),
            Position::new(1, 11),
            &no_variables(),
        ));
        assert_eq!(unknown, Vec::<String>::new());
    }

    #[test]
    fn replacement_ranges_count_utf16_units() {
        let document = snapshot("GET /😀 HTTP/1.1\nAccept: ap");
        let response = static_completions(&document, Position::new(1, 13), &no_variables());
        let CompletionResponse::Array(items) = response else {
            panic!("array response");
        };
        let Some(tower_lsp_server::ls_types::CompletionTextEdit::Edit(edit)) = &items[0].text_edit
        else {
            panic!("text edit");
        };
        assert_eq!(edit.range.start, Position::new(1, 8));
        assert_eq!(edit.range.end, Position::new(1, 10));
    }

    fn variables(text: &str, environment: &[&str]) -> CompletionVariables {
        let names = environment
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        CompletionVariables::new(text, &names)
    }

    fn insert_texts(response: CompletionResponse) -> Vec<String> {
        match response {
            CompletionResponse::Array(items) => items
                .into_iter()
                .map(|item| match item.text_edit {
                    Some(tower_lsp_server::ls_types::CompletionTextEdit::Edit(edit)) => {
                        edit.new_text
                    }
                    _ => panic!("expected a text edit"),
                })
                .collect(),
            CompletionResponse::List(_) => panic!("expected an array response"),
        }
    }

    #[test]
    fn collects_file_variables_and_request_names() {
        let source = "@host = https://example.test\n# @name login\nGET {{host}}/login\n\n###\n// @name logout\nPOST /logout";
        let found = variables(source, &["token"]);
        assert_eq!(found.file_variables, vec!["host"]);
        assert_eq!(found.request_names, vec!["login", "logout"]);
        assert_eq!(found.environment_variables, vec!["token"]);
    }

    #[test]
    fn interpolation_offers_all_variable_groups() {
        let source = "@host = https://example.test\n# @name login\nGET {{host}}/\nHost: {{";
        let document = snapshot(source);
        let found = variables(source, &["token"]);
        let response = static_completions(&document, Position::new(3, 8), &found);
        let labels = labels(response);
        assert!(labels.contains(&"host".to_owned()));
        assert!(labels.contains(&"token".to_owned()));
        assert!(labels.contains(&"login.response.body.$.token".to_owned()));
        assert!(labels.contains(&"$guid".to_owned()));
    }

    #[test]
    fn system_variables_filter_by_prefix() {
        let source = "GET / HTTP/1.1\nAuthorization: Bearer {{$tim";
        let document = snapshot(source);
        let found = variables(source, &[]);
        let response = static_completions(&document, Position::new(1, 28), &found);
        assert_eq!(labels(response.clone()), vec!["$timestamp"]);
        assert_eq!(insert_texts(response), vec!["$timestamp}}"]);
    }

    #[test]
    fn request_paths_filter_by_owner_and_expression() {
        let source = "# @name login\nGET /login\nX-Token: {{login.response.b";
        let document = snapshot(source);
        let found = variables(source, &[]);
        let response = static_completions(&document, Position::new(2, 27), &found);
        assert_eq!(
            labels(response),
            vec!["login.response.body", "login.response.body.$.token"]
        );
    }

    #[test]
    fn existing_closing_braces_are_not_inserted_twice() {
        let source = "@host = https://example.test\nGET / HTTP/1.1\nHost: {{}}";
        let document = snapshot(source);
        let found = variables(source, &[]);
        let response = static_completions(&document, Position::new(2, 8), &found);
        assert_eq!(insert_texts(response)[0], "host");
    }

    #[test]
    fn unknown_request_path_offers_nothing() {
        let source = "# @name login\nGET /login\nX-Token: {{missing.body";
        let document = snapshot(source);
        let found = variables(source, &[]);
        let response = static_completions(&document, Position::new(2, 25), &found);
        assert_eq!(labels(response), Vec::<String>::new());
    }
}
