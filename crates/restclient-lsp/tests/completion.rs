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

async fn configure_environments(transcript: &mut Transcript) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "environments": {
                            "$shared": {"token": "shared-secret-value"},
                            "dev": {
                                "host": "http://dev.test",
                                "apiKey": "dev-secret-value"
                            }
                        },
                        "activeEnvironment": "dev"
                    }
                }
            }),
        )
        .await;
    for _ in 0..200 {
        let names = transcript
            .settings()
            .settings()
            .await
            .visible_variable_names();
        if names.iter().any(|name| name == "apiKey") {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("settings did not refresh");
}

#[tokio::test]
async fn interpolation_completion_never_leaks_environment_values() {
    const SOURCE: &str = "@base = https://example.test\n\
# @name login\n\
POST {{base}}/login HTTP/1.1\n\
Accept: application/json\n\
\n\
{\"ok\": true}\n\
###\n\
GET /next HTTP/1.1\n\
Authorization: Bearer {{}}";

    let mut transcript = Transcript::start();
    transcript.handshake().await;
    configure_environments(&mut transcript).await;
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
            "textDocument/completion",
            json!({
                "textDocument": {"uri": DOCUMENT_URI},
                "position": {"line": 8, "character": 24}
            }),
        )
        .await;
    let response = transcript.recv_response(2).await;
    let items = response["result"].as_array().expect("completion array");
    let labels = items
        .iter()
        .map(|item| item["label"].as_str().unwrap_or_default())
        .collect::<Vec<_>>();
    for expected in [
        "base",
        "apiKey",
        "token",
        "login.response.body.$.token",
        "$guid",
    ] {
        assert!(labels.contains(&expected), "missing completion: {expected}");
    }
    let api_key = items
        .iter()
        .find(|item| item["label"] == "apiKey")
        .expect("apiKey completion");
    assert_eq!(api_key["detail"], "Environment variable");
    assert_eq!(api_key["textEdit"]["newText"], "apiKey");
    let serialized = response.to_string();
    assert!(!serialized.contains("dev-secret-value"));
    assert!(!serialized.contains("shared-secret-value"));

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
