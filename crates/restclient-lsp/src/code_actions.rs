//! Code actions for request commands, environment switching, extraction and
//! cURL import (M8-T5, M9-T2).
//!
//! Request actions mirror the M6 code lenses exactly, so their arguments pass
//! the same [`crate::dispatch::parse_command`] validation. Environment actions
//! carry names only, and extraction edits contain only the user's selected
//! text plus a deterministic generated name — never resolved setting values.
//! cURL conversion edits replace the user's selected command with generated
//! `.http` text; the title is fixed and import errors are never surfaced as
//! diagnostics. Every range is converted through [`DocumentSnapshot::byte_range`],
//! so LSP UTF-16 units are used even when the source contains multibyte
//! characters.

use std::collections::{BTreeSet, HashMap};

use restclient_syntax::{curl_to_http, parse_document, Span};
use serde_json::{json, Value};
use tower_lsp_server::ls_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionResponse, Command, Range, TextEdit,
    Uri, WorkspaceEdit,
};

use crate::{
    commands::{request_id, CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND, SWITCH_ENVIRONMENT},
    position::lsp_range_to_byte_span,
    DocumentSnapshot,
};

/// Builds all code actions for `range` in `snapshot`.
///
/// Request actions come first in source order, then configured environments in
/// sorted name order, then a single extraction action when the selection is a
/// non-empty single-line text span, then cURL conversion when the selection is
/// a parseable `curl` command.
#[must_use]
pub fn code_actions_at(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    range: Range,
    environment_names: &[String],
) -> CodeActionResponse {
    let mut actions = request_actions(snapshot, uri, range);
    actions.extend(environment_actions(environment_names));
    if let Some(action) = extract_action(snapshot, uri, range) {
        actions.push(action);
    }
    if let Some(action) = curl_action(snapshot, uri, range) {
        actions.push(action);
    }
    actions
}

fn command(title: &str, command: &str, arguments: Value) -> CodeActionOrCommand {
    CodeActionOrCommand::Command(Command::new(
        title.to_owned(),
        command.to_owned(),
        Some(vec![arguments]),
    ))
}

fn request_actions(snapshot: &DocumentSnapshot, uri: &Uri, range: Range) -> CodeActionResponse {
    let selected = lsp_range_to_byte_span(snapshot.line_index(), snapshot.text(), range);
    let uri = uri.to_string();

    parse_document(snapshot.text())
        .requests()
        .enumerate()
        .flat_map(|(index, request)| {
            let start = request.method.span.start.min(request.target.span.start);
            let end = request.method.span.end.max(request.target.span.end);
            if end < selected.start || start > selected.end {
                return Vec::new();
            }
            let line = snapshot.byte_to_position(request.method.span.start).line + 1;
            let id = request_id(&uri, index);
            vec![
                command(
                    "Send Request",
                    SEND,
                    json!({"uri": uri, "requestIndex": index}),
                ),
                command(
                    "Copy as cURL",
                    COPY_AS_CURL,
                    json!({"uri": uri, "line": line}),
                ),
                command("Cancel", CANCEL, json!({"id": id})),
                command(
                    "Open Last Response",
                    OPEN_LAST_RESPONSE,
                    json!({"uri": uri, "requestIndex": index}),
                ),
            ]
        })
        .collect()
}

fn environment_actions(environment_names: &[String]) -> CodeActionResponse {
    environment_names
        .iter()
        .map(|name| {
            command(
                &format!("Switch environment → {name}"),
                SWITCH_ENVIRONMENT,
                json!({"name": name}),
            )
        })
        .collect()
}

fn extract_action(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    range: Range,
) -> Option<CodeActionOrCommand> {
    let selected = lsp_range_to_byte_span(snapshot.line_index(), snapshot.text(), range);
    if selected.start == selected.end {
        return None;
    }
    let raw = snapshot.text().get(selected.start..selected.end)?;
    if raw.contains('\n') || raw.contains('\r') {
        return None;
    }
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }

    let name = next_variable_name(snapshot.text());
    let insert = TextEdit::new(
        snapshot.byte_range(Span::new(0, 0)),
        format!("@{name} = {value}\n"),
    );
    let replace = TextEdit::new(snapshot.byte_range(selected), format!("{{{{{name}}}}}"));
    Some(CodeActionOrCommand::CodeAction(CodeAction {
        title: "Extract to file variable".to_owned(),
        kind: Some(CodeActionKind::REFACTOR_EXTRACT),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(uri.clone(), vec![insert, replace])])),
            ..WorkspaceEdit::default()
        }),
        ..CodeAction::default()
    }))
}

fn curl_action(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    range: Range,
) -> Option<CodeActionOrCommand> {
    let selected = lsp_range_to_byte_span(snapshot.line_index(), snapshot.text(), range);
    if selected.start == selected.end {
        return None;
    }
    let raw = snapshot.text().get(selected.start..selected.end)?;
    let command = raw.trim();
    if !starts_with_curl(command) {
        return None;
    }
    let imported = curl_to_http(command).ok()?;
    let replace = TextEdit::new(snapshot.byte_range(selected), imported);
    Some(CodeActionOrCommand::CodeAction(CodeAction {
        title: "Convert cURL to request".to_owned(),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(uri.clone(), vec![replace])])),
            ..WorkspaceEdit::default()
        }),
        ..CodeAction::default()
    }))
}

fn starts_with_curl(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("curl") else {
        return false;
    };
    rest.is_empty() || rest.starts_with(char::is_whitespace)
}

fn next_variable_name(text: &str) -> String {
    let mut taken = BTreeSet::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(declaration) = trimmed.strip_prefix('@') {
            if let Some((name, _)) = declaration.split_once('=') {
                taken.insert(name.trim().to_owned());
            }
        }
    }

    let mut candidate = "extracted".to_owned();
    let mut suffix = 2;
    while taken.contains(&candidate) {
        candidate = format!("extracted{suffix}");
        suffix += 1;
    }
    candidate
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use restclient_syntax::Span;
    use serde_json::{json, Value};
    use tower_lsp_server::ls_types::{
        CodeActionKind, CodeActionOrCommand, DidOpenTextDocumentParams, Position, Range,
        TextDocumentItem, Uri,
    };

    use super::code_actions_at;
    use crate::{
        commands::{request_id, CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND},
        dispatch::{parse_command, CommandRequest, Selector},
        DocumentSnapshot, DocumentStore,
    };

    const URI: &str = "file:///tmp/code-actions.http";

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let uri = Uri::from_str(URI).expect("valid uri");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&uri).expect("open document")
    }

    fn to_values(actions: &[CodeActionOrCommand]) -> Vec<Value> {
        actions
            .iter()
            .map(|action| serde_json::to_value(action).expect("serializable action"))
            .collect()
    }

    #[test]
    fn request_actions_mirror_code_lens_arguments() {
        let source = "@token = top-secret\n### login\nGET /{{token}} HTTP/1.1\n";
        let document = snapshot(source);
        let uri = Uri::from_str(URI).expect("valid uri");
        let start = source.find("GET").expect("request start");
        let range = document.byte_range(Span::new(start, source.len()));

        let actions = code_actions_at(&document, &uri, range, &[]);
        let values = to_values(&actions);
        assert_eq!(values.len(), 4);
        let expected = [
            ("Send Request", SEND, json!({"uri": URI, "requestIndex": 0})),
            ("Copy as cURL", COPY_AS_CURL, json!({"uri": URI, "line": 3})),
            ("Cancel", CANCEL, json!({"id": request_id(URI, 0)})),
            (
                "Open Last Response",
                OPEN_LAST_RESPONSE,
                json!({"uri": URI, "requestIndex": 0}),
            ),
        ];
        let parsed = [
            CommandRequest::Send {
                uri: URI.to_owned(),
                selector: Selector::Index(0),
            },
            CommandRequest::CopyAsCurl {
                uri: URI.to_owned(),
                selector: Selector::Line(3),
            },
            CommandRequest::Cancel {
                id: request_id(URI, 0),
            },
            CommandRequest::OpenLastResponse {
                uri: URI.to_owned(),
                index: 0,
            },
        ];
        for (index, (title, command, arguments)) in expected.iter().enumerate() {
            assert_eq!(values[index]["title"], json!(title));
            assert_eq!(values[index]["command"], json!(command));
            assert_eq!(values[index]["arguments"][0], *arguments);
            assert_eq!(
                parse_command(command, std::slice::from_ref(arguments)).expect("valid arguments"),
                parsed[index]
            );
        }
        assert!(!serde_json::to_string(&values)
            .expect("json")
            .contains("top-secret"));
    }

    #[test]
    fn environment_actions_carry_names_only() {
        let document = snapshot("");
        let uri = Uri::from_str(URI).expect("valid uri");
        let range = Range::new(Position::new(0, 0), Position::new(0, 0));
        let names = vec!["dev".to_owned(), "prod".to_owned()];

        let values = to_values(&code_actions_at(&document, &uri, range, &names));
        assert_eq!(values.len(), 2);
        assert_eq!(values[0]["title"], json!("Switch environment → dev"));
        assert_eq!(values[0]["command"], json!("restclient.switchEnvironment"));
        assert_eq!(values[0]["arguments"][0], json!({"name": "dev"}));
        assert_eq!(values[1]["arguments"][0], json!({"name": "prod"}));
    }

    #[test]
    fn extraction_uses_utf16_ranges_and_a_deterministic_name() {
        let source = "@host = https://example.test\nGET /😀 HTTP/1.1\nX-Value: 😀 alpha\n";
        let document = snapshot(source);
        let uri = Uri::from_str(URI).expect("valid uri");
        let start = source.find("alpha").expect("selection");
        let range = document.byte_range(Span::new(start, start + 5));

        let actions = code_actions_at(&document, &uri, range, &[]);
        assert_eq!(actions.len(), 1);
        let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
            panic!("expected a code action");
        };
        assert_eq!(action.title, "Extract to file variable");
        assert_eq!(action.kind, Some(CodeActionKind::REFACTOR_EXTRACT));
        let changes = action
            .edit
            .as_ref()
            .expect("edit")
            .changes
            .as_ref()
            .expect("changes");
        let edits = changes.get(&uri).expect("uri edits");
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].new_text, "@extracted = alpha\n");
        assert_eq!(edits[0].range.start, Position::new(0, 0));
        assert_eq!(edits[1].new_text, "{{extracted}}");
        assert_eq!(edits[1].range.start, Position::new(2, 12));
        assert_eq!(edits[1].range.end, Position::new(2, 17));
        assert!(!serde_json::to_string(&actions)
            .expect("json")
            .contains("example.test"));
    }

    #[test]
    fn extraction_skips_existing_names_and_invalid_selections() {
        let source = "@extracted = old\nX-Value: alpha\n";
        let document = snapshot(source);
        let uri = Uri::from_str(URI).expect("valid uri");
        let start = source.find("alpha").expect("selection");
        let range = document.byte_range(Span::new(start, start + 5));

        let actions = code_actions_at(&document, &uri, range, &[]);
        let action = actions
            .iter()
            .find_map(|action| match action {
                CodeActionOrCommand::CodeAction(action) => Some(action),
                CodeActionOrCommand::Command(_) => None,
            })
            .expect("code action");
        let changes = action
            .edit
            .as_ref()
            .expect("edit")
            .changes
            .as_ref()
            .expect("changes");
        let edits = changes.get(&uri).expect("uri edits");
        assert_eq!(edits[0].new_text, "@extracted2 = alpha\n");

        let invalid_document = snapshot("@extracted = old\n");
        let empty = Range::new(Position::new(0, 0), Position::new(0, 0));
        let multiline = Range::new(Position::new(0, 0), Position::new(1, 7));
        assert_eq!(
            code_actions_at(&invalid_document, &uri, empty, &[]),
            Vec::new()
        );
        assert_eq!(
            code_actions_at(&invalid_document, &uri, multiline, &[]),
            Vec::new()
        );
    }

    #[test]
    fn curl_import_uses_utf16_ranges_and_a_fixed_title() {
        let source = "# 😀\ncurl -X POST \\\n  -H 'X-Value: yes' \\\n  -d 'name=value' \\\n  https://example.test/send\n";
        let document = snapshot(source);
        let uri = Uri::from_str(URI).expect("valid uri");
        let start = source.find("curl").expect("selection");
        let end = source.len() - 1;
        let expected_range = document.byte_range(Span::new(start, end));
        let actions = code_actions_at(&document, &uri, expected_range, &[]);
        let CodeActionOrCommand::CodeAction(action) = actions
            .iter()
            .find(|action| matches!(action, CodeActionOrCommand::CodeAction(candidate) if candidate.title == "Convert cURL to request"))
            .expect("curl action")
        else {
            panic!("expected a code action");
        };
        assert_eq!(action.kind, None);
        assert!(!action.title.contains("yes"));

        let changes = action
            .edit
            .as_ref()
            .expect("edit")
            .changes
            .as_ref()
            .expect("changes");
        let edits = changes.get(&uri).expect("uri edits");
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].range, expected_range);
        assert_eq!(edits[0].range.start, Position::new(1, 0));
        assert_eq!(edits[0].range.end.line, 4);
        assert_eq!(
            edits[0].new_text,
            "POST https://example.test/send\nX-Value: yes\nContent-Type: application/x-www-form-urlencoded\n\nname=value\n"
        );
    }
}
