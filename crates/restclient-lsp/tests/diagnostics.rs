#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Transcript test for debounced diagnostic publishing and clearing.

mod common;

use serde_json::json;

use common::Transcript;

#[tokio::test]
async fn diagnostics_are_published_then_cleared_on_close() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "restclient-lsp"
    );

    let document_uri = "file:///tmp/transcript.http";
    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": document_uri,
                    "languageId": "http",
                    "version": 1,
                    "text": "GET {{missing}} HTTP/1.1\n"
                }
            }),
        )
        .await;

    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["uri"], document_uri);
    assert_eq!(published["params"]["version"], 1);
    let diagnostics = published["params"]["diagnostics"]
        .as_array()
        .expect("diagnostics array");
    assert!(diagnostics
        .iter()
        .any(|item| item["code"] == "unresolved-variable"));

    transcript
        .notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": document_uri}}),
        )
        .await;
    let cleared = transcript.recv().await;
    assert_eq!(cleared["method"], "textDocument/publishDiagnostics");
    assert_eq!(cleared["params"]["uri"], document_uri);
    assert_eq!(cleared["params"]["diagnostics"], json!([]));

    transcript
        .request(2, "shutdown", serde_json::Value::Null)
        .await;
    assert_eq!(transcript.recv().await["id"], 2);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
