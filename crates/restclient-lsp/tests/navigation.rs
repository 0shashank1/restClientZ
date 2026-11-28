#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Golden definition/references/rename transcript for M8-T4.
//!
//! The fixture deliberately places an emoji before a reference so UTF-16
//! character offsets differ from byte offsets, and uses a secret-looking
//! variable value to prove navigation payloads carry names and ranges only.

mod common;

use common::Transcript;
use serde_json::{json, Value};

const DOCUMENT_URI: &str = "file:///tmp/navigation-golden.http";
const SOURCE: &str = concat!(
    "@host = https://example.test\n",
    "@token = \"😀 top-secret\"\n",
    "### login\n",
    "# @name login\n",
    "GET {{host}}/login HTTP/1.1\n",
    "X-Note: 😀 {{token}}\n",
    "X-Trace: {{login.response.status}}\n",
);

async fn request(transcript: &mut Transcript, id: u64, method: &str, params: Value) -> Value {
    transcript.request(id, method, params).await;
    transcript.recv_response(id).await
}

fn position(line: u32, character: u32) -> Value {
    json!({"line": line, "character": character})
}

fn text_document_position(line: u32, character: u32) -> Value {
    json!({
        "textDocument": {"uri": DOCUMENT_URI},
        "position": position(line, character)
    })
}

async fn open_document(transcript: &mut Transcript) {
    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DOCUMENT_URI,
                    "languageId": "http",
                    "version": 1,
                    "text": SOURCE
                }
            }),
        )
        .await;
    transcript
        .recv_until(|message| message["method"] == "textDocument/publishDiagnostics")
        .await;
}

async fn assert_definitions(transcript: &mut Transcript) -> Vec<Value> {
    let definition = request(
        transcript,
        2,
        "textDocument/definition",
        text_document_position(5, 15),
    )
    .await;
    assert_eq!(
        definition["result"],
        json!({
            "uri": DOCUMENT_URI,
            "range": {
                "start": position(1, 1),
                "end": position(1, 6)
            }
        })
    );

    let request_definition = request(
        transcript,
        3,
        "textDocument/definition",
        text_document_position(6, 14),
    )
    .await;
    assert_eq!(
        request_definition["result"]["range"],
        json!({"start": position(3, 8), "end": position(3, 13)})
    );
    vec![definition, request_definition]
}

async fn assert_references(transcript: &mut Transcript) -> Vec<Value> {
    let references = request(
        transcript,
        4,
        "textDocument/references",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "context": {"includeDeclaration": true}
        }),
    )
    .await;
    let locations = references["result"].as_array().expect("reference array");
    assert_eq!(locations.len(), 2);
    assert_eq!(locations[0]["range"]["start"], position(1, 1));
    assert_eq!(locations[1]["range"]["start"], position(5, 13));
    assert_eq!(locations[1]["range"]["end"], position(5, 18));

    let references_without = request(
        transcript,
        5,
        "textDocument/references",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "context": {"includeDeclaration": false}
        }),
    )
    .await;
    let locations = references_without["result"]
        .as_array()
        .expect("reference array");
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0]["range"]["start"], position(5, 13));

    let request_references = request(
        transcript,
        6,
        "textDocument/references",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(6, 14),
            "context": {"includeDeclaration": true}
        }),
    )
    .await;
    let locations = request_references["result"]
        .as_array()
        .expect("reference array");
    assert_eq!(locations.len(), 2);
    assert_eq!(locations[0]["range"]["start"], position(3, 8));
    assert_eq!(locations[1]["range"]["start"], position(6, 11));
    vec![references, references_without, request_references]
}

async fn assert_prepare_and_rename(transcript: &mut Transcript) -> Vec<Value> {
    let prepare_failure = request(
        transcript,
        7,
        "textDocument/prepareRename",
        text_document_position(4, 0),
    )
    .await;
    assert!(prepare_failure["result"].is_null());

    let prepared = request(
        transcript,
        8,
        "textDocument/prepareRename",
        text_document_position(5, 15),
    )
    .await;
    assert_eq!(
        prepared["result"],
        json!({
            "range": {"start": position(5, 13), "end": position(5, 18)},
            "placeholder": "token"
        })
    );

    let renamed = request(
        transcript,
        9,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "newName": "apiToken"
        }),
    )
    .await;
    let edits = renamed["result"]["changes"][DOCUMENT_URI]
        .as_array()
        .expect("workspace edits");
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0]["newText"], "apiToken");
    assert_eq!(edits[0]["range"]["start"], position(1, 1));
    assert_eq!(edits[1]["newText"], "apiToken");
    assert_eq!(edits[1]["range"]["start"], position(5, 13));

    let invalid = request(
        transcript,
        10,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "newName": "a b"
        }),
    )
    .await;
    assert_eq!(invalid["error"]["code"], -32602);
    assert_eq!(invalid["error"]["message"], "invalid rename name");
    vec![prepare_failure, prepared, renamed, invalid]
}

#[tokio::test]
async fn definition_references_and_rename_are_deterministic() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    let capabilities = &initialized["result"]["capabilities"];
    assert_eq!(capabilities["definitionProvider"], true);
    assert_eq!(capabilities["referencesProvider"], true);
    assert_eq!(capabilities["renameProvider"]["prepareProvider"], true);

    open_document(&mut transcript).await;
    let mut responses = assert_definitions(&mut transcript).await;
    responses.extend(assert_references(&mut transcript).await);
    responses.extend(assert_prepare_and_rename(&mut transcript).await);

    assert!(!responses
        .iter()
        .map(Value::to_string)
        .collect::<String>()
        .contains("top-secret"));

    transcript.request(11, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 11);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
