#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Golden code-action transcript for M8-T5.
//!
//! The fixture has a secret-looking file variable, secret environment values
//! and an emoji before the extracted selection. The transcript proves that
//! request actions mirror the code-lens argument contract, environment actions
//! carry names only, and extraction uses UTF-16 ranges without resolving any
//! setting value.

mod common;

use common::Transcript;
use restclient_lsp::{CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND, SWITCH_ENVIRONMENT};
use serde_json::{json, Value};

const DOCUMENT_URI: &str = "file:///tmp/code-actions-golden.http";
const CURL_DOCUMENT_URI: &str = "file:///tmp/curl-import-golden.http";
const SOURCE: &str = concat!(
    "@token = top-secret\n",
    "### login\n",
    "GET /{{token}} HTTP/1.1\n",
    "X-Value: 😀 alpha\n",
);
const CURL_SOURCE: &str = concat!(
    "# 😀\n",
    "curl -X POST \\\n",
    "  -H 'X-Value: yes' \\\n",
    "  -d 'name=value' \\\n",
    "  https://example.test/send\n",
);
const SECRETS: [&str; 4] = ["top-secret", "env-secret", "prod-secret", "shared-secret"];

fn position(line: u32, character: u32) -> Value {
    json!({"line": line, "character": character})
}

fn assert_no_secrets(value: &Value) {
    let serialized = value.to_string();
    for secret in SECRETS {
        assert!(!serialized.contains(secret), "secret reached a code action");
    }
}

async fn configure_environments(transcript: &mut Transcript) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "environments": {
                            "dev": {"token": "env-secret"},
                            "prod": {"token": "prod-secret"},
                            "$shared": {"region": "shared-secret"}
                        },
                        "activeEnvironment": "dev"
                    }
                }
            }),
        )
        .await;
    for _ in 0..200 {
        if transcript.settings().environment_names().await == ["dev", "prod"] {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("environment names did not refresh");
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
    let published = transcript
        .recv_until(|message| message["method"] == "textDocument/publishDiagnostics")
        .await;
    assert_eq!(
        published.last().expect("diagnostic")["params"]["diagnostics"],
        json!([])
    );
}

async fn request_actions(transcript: &mut Transcript, id: u64, start: Value, end: Value) -> Value {
    transcript
        .request(
            id,
            "textDocument/codeAction",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "range": {"start": start, "end": end},
                "context": {"diagnostics": []}
            }),
        )
        .await;
    transcript.recv_response(id).await
}

fn assert_request_and_environment_actions(response: &Value) {
    let actions = response["result"].as_array().expect("action array");
    assert_eq!(actions.len(), 6);
    let expected = [
        (
            "Send Request",
            SEND,
            json!({"uri": DOCUMENT_URI, "requestIndex": 0}),
        ),
        (
            "Copy as cURL",
            COPY_AS_CURL,
            json!({"uri": DOCUMENT_URI, "line": 3}),
        ),
        ("Cancel", CANCEL, json!({"id": format!("{DOCUMENT_URI}#0")})),
        (
            "Open Last Response",
            OPEN_LAST_RESPONSE,
            json!({"uri": DOCUMENT_URI, "requestIndex": 0}),
        ),
        (
            "Switch environment → dev",
            SWITCH_ENVIRONMENT,
            json!({"name": "dev"}),
        ),
        (
            "Switch environment → prod",
            SWITCH_ENVIRONMENT,
            json!({"name": "prod"}),
        ),
    ];
    for (index, (title, command, arguments)) in expected.iter().enumerate() {
        assert_eq!(actions[index]["title"], json!(title));
        assert_eq!(actions[index]["command"], json!(command));
        assert_eq!(actions[index]["arguments"][0], *arguments);
    }
    assert_no_secrets(&response["result"]);
}

fn assert_extraction_action(response: &Value) {
    let actions = response["result"].as_array().expect("action array");
    assert_eq!(actions.len(), 3);
    assert_eq!(actions[0]["title"], json!("Switch environment → dev"));
    assert_eq!(actions[1]["title"], json!("Switch environment → prod"));

    let action = &actions[2];
    assert_eq!(action["title"], json!("Extract to file variable"));
    assert_eq!(action["kind"], json!("refactor.extract"));
    let edits = action["edit"]["changes"][DOCUMENT_URI]
        .as_array()
        .expect("workspace edits");
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0]["newText"], json!("@extracted = alpha\n"));
    assert_eq!(edits[0]["range"]["start"], position(0, 0));
    assert_eq!(edits[1]["newText"], json!("{{extracted}}"));
    assert_eq!(edits[1]["range"]["start"], position(3, 12));
    assert_eq!(edits[1]["range"]["end"], position(3, 17));
    assert_no_secrets(&response["result"]);
}

#[tokio::test]
async fn code_actions_are_value_free_and_utf16_correct() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    let capabilities = &initialized["result"]["capabilities"];
    assert_eq!(
        capabilities["codeActionProvider"],
        json!({"codeActionKinds": ["", "refactor.extract"], "resolveProvider": false})
    );

    configure_environments(&mut transcript).await;
    open_document(&mut transcript).await;

    let request_response =
        request_actions(&mut transcript, 2, position(2, 5), position(2, 5)).await;
    assert_eq!(request_response["id"], 2);
    assert_request_and_environment_actions(&request_response);

    let extraction_response =
        request_actions(&mut transcript, 3, position(3, 12), position(3, 17)).await;
    assert_eq!(extraction_response["id"], 3);
    assert_extraction_action(&extraction_response);

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn curl_import_is_utf16_correct_and_value_free() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    assert_eq!(
        initialized["result"]["capabilities"]["codeActionProvider"],
        json!({"codeActionKinds": ["", "refactor.extract"], "resolveProvider": false})
    );
    configure_environments(&mut transcript).await;

    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": CURL_DOCUMENT_URI,
                    "languageId": "http",
                    "version": 1,
                    "text": CURL_SOURCE
                }
            }),
        )
        .await;
    transcript
        .recv_until(|message| message["method"] == "textDocument/publishDiagnostics")
        .await;

    transcript
        .request(
            5,
            "textDocument/codeAction",
            json!({
                "textDocument": {"uri": CURL_DOCUMENT_URI},
                "range": {"start": position(1, 0), "end": position(4, 27)},
                "context": {"diagnostics": []}
            }),
        )
        .await;
    let response = transcript.recv_response(5).await;
    let actions = response["result"].as_array().expect("action array");
    let action = actions
        .iter()
        .find(|action| action["title"] == json!("Convert cURL to request"))
        .expect("curl import action");
    assert_eq!(action["kind"], Value::Null);

    let edits = action["edit"]["changes"][CURL_DOCUMENT_URI]
        .as_array()
        .expect("workspace edits");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["range"]["start"], position(1, 0));
    assert_eq!(edits[0]["range"]["end"], position(4, 27));
    assert_eq!(
        edits[0]["newText"],
        json!("POST https://example.test/send\nX-Value: yes\nContent-Type: application/x-www-form-urlencoded\n\nname=value\n")
    );
    assert_no_secrets(&response["result"]);

    transcript.request(6, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 6);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
