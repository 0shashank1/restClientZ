#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Malformed input handling: JSON parse errors and unknown methods.

mod common;

use serde_json::{json, Value};

use common::Transcript;

#[tokio::test]
async fn malformed_json_gets_parse_error_and_ends_cleanly() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "restclient-lsp"
    );

    transcript
        .send_raw_body(r#"{"jsonrpc":"2.0","method":"#)
        .await;
    let error = transcript.recv().await;
    assert_eq!(error["error"]["code"], -32700);
    assert_eq!(error["message"], Value::Null);
    assert_eq!(error["id"], Value::Null);

    // tower-lsp-server 0.23.0 stops its read loop after a decode error; what
    // matters here is that the failure is a clean JSON-RPC error, not a panic
    // or garbage bytes on the protocol stream (D-056).
    transcript.finish().await;
}

#[tokio::test]
async fn unknown_method_does_not_stop_the_server() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;

    transcript
        .request(2, "textDocument/unknownMethod", json!({}))
        .await;
    let error = transcript.recv().await;
    assert_eq!(error["id"], 2);
    assert_eq!(error["error"]["code"], -32601);

    transcript
        .request(
            3,
            "textDocument/documentSymbol",
            json!({"textDocument": {"uri": "file:///tmp/not-open.http"}}),
        )
        .await;
    let response = transcript.recv().await;
    assert_eq!(response["id"], 3);
    assert_eq!(response["result"], Value::Null);

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
