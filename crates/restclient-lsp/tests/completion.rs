#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Golden completion transcript for M8-T1: methods, header names and values.

mod common;

use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/completion.http";

#[tokio::test]
async fn completion_advertises_triggers_and_returns_static_items() {
    let mut transcript = Transcript::start();
    let initialize = transcript.handshake().await;
    assert_eq!(
        initialize["result"]["capabilities"]["completionProvider"]["triggerCharacters"],
        json!(["{", "$", ".", " ", ":"])
    );

    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DOCUMENT_URI,
                    "languageId": "http",
                    "version": 1,
                    "text": "### demo\nGET https://example.test HTTP/1.1\nAccept: application/j\n"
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
            "textDocument/completion",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "position": {"line": 1, "character": 0}
            }),
        )
        .await;
    let response = transcript.recv_response(2).await;
    let methods = response["result"].as_array().expect("method array");
    assert_eq!(methods[0]["label"], "GET");
    assert_eq!(methods[0]["kind"], 2);
    assert_eq!(methods[0]["detail"], "HTTP method");
    assert_eq!(
        methods[0]["textEdit"]["range"],
        json!({
            "start": {"line": 1, "character": 0},
            "end": {"line": 1, "character": 0}
        })
    );
    assert!(methods.iter().any(|item| item["label"] == "POST"));
    assert!(!methods.iter().any(|item| item["label"] == "Accept"));

    transcript
        .request(
            3,
            "textDocument/completion",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "position": {"line": 2, "character": 0}
            }),
        )
        .await;
    let response = transcript.recv_response(3).await;
    let headers = response["result"].as_array().expect("header array");
    assert_eq!(headers[0]["label"], "Accept");
    assert_eq!(headers[0]["kind"], 5);
    assert_eq!(
        headers[0]["textEdit"]["range"]["start"],
        json!({"line": 2, "character": 0})
    );
    assert!(headers.iter().any(|item| item["label"] == "Authorization"));

    transcript
        .request(
            4,
            "textDocument/completion",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "position": {"line": 2, "character": 21}
            }),
        )
        .await;
    let response = transcript.recv_response(4).await;
    let values = response["result"].as_array().expect("value array");
    assert_eq!(values.len(), 1);
    assert_eq!(values[0]["label"], "application/json");
    assert_eq!(values[0]["kind"], 12);
    assert_eq!(values[0]["detail"], "MIME type");
    assert_eq!(
        values[0]["textEdit"]["range"],
        json!({
            "start": {"line": 2, "character": 8},
            "end": {"line": 2, "character": 21}
        })
    );

    transcript.request(5, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 5);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
