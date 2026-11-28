#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Golden `workspace/executeCommand` transcript for the M8 deferred commands.
//!
//! All traffic is in-process and the transport is scripted. Secret environment
//! values are configured to prove that successful results and fixed errors
//! carry no values from settings.

mod common;

use std::sync::Arc;

use restclient_http::{MockTransport, RawResponse};
use restclient_lsp::{
    request_id, CANCEL, CLEAR_COOKIES, CLEAR_HISTORY, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND,
    SEND_ALL, SWITCH_ENVIRONMENT,
};
use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/deferred-commands.http";
const SECRETS: [&str; 2] = ["dev-secret", "prod-secret"];

fn assert_no_secrets(value: &Value) {
    let serialized = value.to_string();
    for secret in SECRETS {
        assert!(
            !serialized.contains(secret),
            "secret reached a command result"
        );
    }
}

async fn execute(transcript: &mut Transcript, id: u64, command: &str, arguments: Value) -> Value {
    transcript
        .request(
            id,
            "workspace/executeCommand",
            json!({"command": command, "arguments": arguments}),
        )
        .await;
    let response = transcript.recv_response(id).await;
    assert_eq!(response["id"], id);
    assert_no_secrets(&response);
    response
}

async fn configure_environments(transcript: &mut Transcript) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "environments": {
                            "$shared": {"region": "shared-secret"},
                            "dev": {"token": "dev-secret"},
                            "prod": {"token": "prod-secret"}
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
                    "text": "GET https://example.test HTTP/1.1\n"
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

async fn wait_for<F>(mut predicate: F)
where
    F: FnMut() -> bool,
{
    for _ in 0..200 {
        if predicate() {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("condition was not reached");
}

async fn assert_switch_environment(transcript: &mut Transcript) {
    let response = execute(transcript, 2, SWITCH_ENVIRONMENT, json!([{"name": "prod"}])).await;
    assert_eq!(response["result"], json!({"switched": true}));
    assert_eq!(
        transcript
            .settings()
            .settings()
            .await
            .active_environment
            .as_deref(),
        Some("prod")
    );
    assert_eq!(
        transcript
            .settings()
            .environment_set()
            .await
            .lookup("token"),
        Some("prod-secret")
    );

    let unknown = execute(
        transcript,
        3,
        SWITCH_ENVIRONMENT,
        json!([{"name": "missing-secret"}]),
    )
    .await;
    assert_eq!(unknown["error"]["code"], -32602);
    assert_eq!(unknown["error"]["message"], json!("unknown environment"));
    assert!(!unknown.to_string().contains("missing-secret"));

    let stale = execute(
        transcript,
        4,
        SWITCH_ENVIRONMENT,
        json!([{"name": "dev", "uri": DOCUMENT_URI}]),
    )
    .await;
    assert_eq!(stale["error"]["code"], -32602);
    assert_eq!(stale["error"]["message"], json!("expected only a name"));
    assert_eq!(
        transcript
            .settings()
            .settings()
            .await
            .active_environment
            .as_deref(),
        Some("prod")
    );
}

async fn assert_clear_commands(transcript: &mut Transcript) {
    let sent = execute(
        transcript,
        5,
        SEND,
        json!([{"uri": DOCUMENT_URI, "requestIndex": 0}]),
    )
    .await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(sent["result"], json!({"id": id, "queued": 1}));
    wait_for(|| transcript.execution().record(&id).is_some()).await;

    let cleared_history = execute(transcript, 6, CLEAR_HISTORY, json!([])).await;
    assert_eq!(cleared_history["result"], json!({"cleared": true}));
    assert_eq!(transcript.execution().records(), Vec::new());

    let no_record = execute(
        transcript,
        7,
        OPEN_LAST_RESPONSE,
        json!([{"uri": DOCUMENT_URI, "requestIndex": 0}]),
    )
    .await;
    assert_eq!(no_record["result"]["found"], false);

    let cleared_cookies = execute(transcript, 8, CLEAR_COOKIES, json!([])).await;
    assert_eq!(cleared_cookies["result"], json!({"cleared": true}));

    let stale = execute(transcript, 9, CLEAR_HISTORY, json!([{"uri": DOCUMENT_URI}])).await;
    assert_eq!(stale["error"]["code"], -32602);
    assert_eq!(stale["error"]["message"], json!("expected no arguments"));
}

#[tokio::test]
async fn deferred_commands_switch_environment_and_clear_stores() {
    let transport = MockTransport::new();
    transport.push_response(RawResponse::new(200, "OK", "HTTP/1.1", "hello"));
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    let initialized = transcript.handshake().await;
    assert_eq!(
        initialized["result"]["capabilities"]["executeCommandProvider"]["commands"],
        json!([
            SEND,
            SEND_ALL,
            CANCEL,
            COPY_AS_CURL,
            OPEN_LAST_RESPONSE,
            SWITCH_ENVIRONMENT,
            CLEAR_COOKIES,
            CLEAR_HISTORY
        ])
    );

    configure_environments(&mut transcript).await;
    assert_switch_environment(&mut transcript).await;
    open_document(&mut transcript).await;
    assert_clear_commands(&mut transcript).await;

    transcript.request(10, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(10).await["id"], 10);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
