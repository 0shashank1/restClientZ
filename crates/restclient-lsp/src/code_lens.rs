//! Code lenses for request execution commands.
//!
//! Each request gets four lenses anchored on its request line. Ranges come
//! from the document snapshot's [`LineIndex`], so emoji and CRLF use the LSP's
//! UTF-16 code-unit coordinates.

use restclient_syntax::{parse_document, Span};
use serde_json::{json, Value};
use tower_lsp_server::ls_types::{CodeLens, Command, Range};

use crate::{
    commands::{request_id, CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND},
    DocumentSnapshot,
};

/// Builds four lenses per request in source order.
#[must_use]
pub fn request_code_lenses(snapshot: &DocumentSnapshot, uri: &str) -> Vec<CodeLens> {
    parse_document(snapshot.text())
        .requests()
        .enumerate()
        .flat_map(|(index, request)| {
            let range = snapshot.byte_range(Span::new(
                request.method.span.start.min(request.target.span.start),
                request.method.span.end.max(request.target.span.end),
            ));
            let line = snapshot.byte_to_position(request.method.span.start).line + 1;
            let id = request_id(uri, index);
            vec![
                lens(
                    &range,
                    "Send Request",
                    SEND,
                    json!({"uri": uri, "requestIndex": index}),
                ),
                lens(
                    &range,
                    "Copy as cURL",
                    COPY_AS_CURL,
                    json!({"uri": uri, "line": line}),
                ),
                lens(&range, "Cancel", CANCEL, json!({"id": id})),
                lens(
                    &range,
                    "Open Last Response",
                    OPEN_LAST_RESPONSE,
                    json!({"uri": uri, "requestIndex": index}),
                ),
            ]
        })
        .collect()
}

fn lens(range: &Range, title: &str, command: &str, arguments: Value) -> CodeLens {
    CodeLens {
        range: *range,
        command: Some(Command::new(
            title.to_owned(),
            command.to_owned(),
            Some(vec![arguments]),
        )),
        data: None,
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use tower_lsp_server::ls_types::{DidOpenTextDocumentParams, Position, TextDocumentItem, Uri};

    use super::request_code_lenses;
    use crate::{commands, DocumentSnapshot, DocumentStore};

    const URI: &str = "file:///tmp/lenses.http";

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let document_uri = Uri::from_str(URI).expect("valid file URI");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&document_uri).expect("open document")
    }

    #[test]
    fn each_request_gets_four_commands_in_order() {
        let text = "### one\nGET /one HTTP/1.1\n\n### two\nPOST /two HTTP/1.1\n";
        let lenses = request_code_lenses(&snapshot(text), URI);

        assert_eq!(lenses.len(), 8);
        let commands = lenses
            .iter()
            .map(|lens| lens.command.as_ref().expect("command").command.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            commands,
            [
                commands::SEND,
                commands::COPY_AS_CURL,
                commands::CANCEL,
                commands::OPEN_LAST_RESPONSE,
                commands::SEND,
                commands::COPY_AS_CURL,
                commands::CANCEL,
                commands::OPEN_LAST_RESPONSE,
            ]
        );
        assert_eq!(lenses[0].range.start, Position::new(1, 0));
        assert_eq!(lenses[4].range.start, Position::new(4, 0));
    }

    #[test]
    fn arguments_are_typed_and_copy_curl_uses_one_based_lines() {
        let text = "### one\nGET /one😀 HTTP/1.1\n";
        let lenses = request_code_lenses(&snapshot(text), URI);
        let send = lenses[0].command.as_ref().expect("send command");
        assert_eq!(
            send.arguments,
            Some(vec![serde_json::json!({"uri": URI, "requestIndex": 0})])
        );
        let copy = lenses[1].command.as_ref().expect("copy command");
        assert_eq!(
            copy.arguments,
            Some(vec![serde_json::json!({"uri": URI, "line": 2})])
        );
        let cancel = lenses[2].command.as_ref().expect("cancel command");
        assert_eq!(
            cancel.arguments,
            Some(vec![
                serde_json::json!({"id": commands::request_id(URI, 0)})
            ])
        );
    }

    #[test]
    fn emoji_ranges_are_utf16_and_no_values_leak_into_titles() {
        let text = "@token = top-secret\n### one\nGET /{{token}}😀 HTTP/1.1\n";
        let lenses = request_code_lenses(&snapshot(text), URI);
        assert_eq!(lenses.len(), 4);
        // GET(0..3), space(3), /(4), {{token}}(5..14), emoji(14..16), HTTP...
        assert_eq!(lenses[0].range.start, Position::new(2, 0));
        assert_eq!(lenses[0].range.end, Position::new(2, 16));
        for lens in lenses {
            let command = lens.command.as_ref().expect("command");
            assert!(!command.title.contains("top-secret"));
            assert!(!format!("{command:?}").contains("top-secret"));
        }
    }

    #[test]
    fn empty_document_has_no_lenses() {
        assert_eq!(request_code_lenses(&snapshot(""), URI), Vec::new());
    }
}
