#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Snapshot and golden transcript coverage for LSP hover (M8-T3).
//!
//! The transcript executes a named request through a scripted transport so
//! response previews use real `ExecutionRecord`s without network I/O.

mod common;

use std::{path::PathBuf, sync::Arc};

use common::Transcript;
use restclient_http::{MockTransport, RawResponse};
use restclient_lsp::{request_id, ExecutionService, SettingsStore};
use serde_json::{json, Value};

const DOCUMENT_URI: &str = "file:///tmp/hover-golden.http";
const SECRET: &str = "hover-env-secret";
const BODY_SECRET: &str = "hover-body-secret";
const SOURCE: &str = concat!(
    "@host = https://example.test\n",
    "### login\n",
    "# @name login\n",
    "POST {{host}}/login HTTP/1.1\n",
    "Content-Type: application/json\n",
    "Authorization: Bearer {{token}}\n",
    "X-Trace: {{$guid}}\n",
    "\n",
    "{\"ok\": true}\n",
);

fn response_dir() -> PathBuf {
    std::env::temp_dir().join(format!("restclient-hover-{}", std::process::id()))
}

async fn configure(
    transcript: &mut Transcript,
    settings_store: &SettingsStore,
    directory: &PathBuf,
) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "environments": {
                            "dev": {"token": SECRET}
                        },
                        "activeEnvironment": "dev",
                        "responseDir": directory.to_string_lossy()
                    }
                }
            }),
        )
        .await;
    for _ in 0..200 {
        let current = settings_store.settings().await;
        if current.active_environment.as_deref() == Some("dev")
            && current.response_dir == *directory
        {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("settings did not refresh");
}

async fn wait_for_record(execution: &ExecutionService, id: &str) {
    for _ in 0..200 {
        if execution.record(id).is_some() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    panic!("execution record was not stored");
}

async fn request_hover(transcript: &mut Transcript, id: u64, line: u32, character: u32) -> Value {
    transcript
        .request(
            id,
            "textDocument/hover",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "position": {"line": line, "character": character}
            }),
        )
        .await;
    transcript.recv_response(id).await
}

#[tokio::test]
async fn hover_transport_never_emits_secret_values() {
    let transport = MockTransport::new();
    transport.push_response(
        RawResponse::new(
            200,
            "OK",
            "HTTP/1.1",
            format!(r#"{{"token":"{BODY_SECRET}","count":7}}"#),
        )
        .with_header("Set-Cookie", "token=hover-cookie-secret"),
    );
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    let initialized = transcript.handshake().await;
    assert_eq!(initialized["result"]["capabilities"]["hoverProvider"], true);

    let directory = response_dir();
    let settings_store = transcript.settings().clone();
    configure(&mut transcript, &settings_store, &directory).await;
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

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": "restclient.send",
                "arguments": [{"uri": DOCUMENT_URI, "requestIndex": 0}]
            }),
        )
        .await;
    let queued = transcript.recv_response(2).await;
    assert_eq!(queued["result"]["queued"], 1);
    let id = queued["result"]["id"]
        .as_str()
        .expect("request id")
        .to_owned();
    let events = transcript
        .recv_until(|message| message["method"] == "window/showMessage")
        .await;
    wait_for_record(transcript.execution(), &id).await;
    assert!(!events
        .iter()
        .map(Value::to_string)
        .collect::<String>()
        .contains(BODY_SECRET));
    assert!(!events
        .iter()
        .map(Value::to_string)
        .collect::<String>()
        .contains("hover-cookie-secret"));
    assert_eq!(id, request_id(DOCUMENT_URI, 0));

    let cases = [
        (3, 8, "https://example.test"),
        (4, 2, "request body media type"),
        (5, 27, "value: `***`"),
        (6, 13, "random GUID"),
        (2, 10, "status 200"),
    ];
    for (index, (line, character, expected)) in cases.into_iter().enumerate() {
        let response = request_hover(&mut transcript, 10 + index as u64, line, character).await;
        let text = response["result"]["contents"]["value"]
            .as_str()
            .unwrap_or_else(|| panic!("markdown hover in {response}"));
        assert!(text.contains(expected), "missing {expected:?} in {text:?}");
        let serialized = response.to_string();
        assert!(!serialized.contains(SECRET));
        assert!(!serialized.contains(BODY_SECRET));
        assert!(!serialized.contains("hover-cookie-secret"));
    }

    transcript.request(20, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 20);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;

    let _ = std::fs::remove_dir_all(&directory);
}
