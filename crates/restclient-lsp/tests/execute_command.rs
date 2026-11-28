#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! `workspace/executeCommand` transcripts with scripted transports; no network.

mod common;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use restclient_http::{
    MockTransport, PreparedRequest, RawResponse, SendError, SendOptions, Transport,
};
use restclient_lsp::{request_id, CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND, SEND_ALL};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/execute-command.http";

fn response(status: u16) -> RawResponse {
    RawResponse::new(status, "OK", "HTTP/1.1", "hello")
}

async fn open_document(transcript: &mut Transcript, text: &str) {
    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DOCUMENT_URI,
                    "languageId": "http",
                    "version": 1,
                    "text": text
                }
            }),
        )
        .await;
    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["diagnostics"], json!([]));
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

#[tokio::test]
async fn send_by_index_records_and_open_last_response_reports_summary() {
    let transport = MockTransport::new();
    transport.push_response(response(201));
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    transcript.handshake().await;
    let text = "@host = https://example.test\n@token = top-secret\n\n### login\n# @name login\nPOST {{host}}/login HTTP/1.1\nAuthorization: Bearer {{token}}\n";
    open_document(&mut transcript, text).await;

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": DOCUMENT_URI, "requestIndex": 0}]
            }),
        )
        .await;
    let answer = transcript.recv_response(2).await;
    assert_eq!(answer["id"], 2);
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));

    wait_for(|| transcript.execution().record(&id).is_some()).await;
    let record = transcript
        .execution()
        .record(&id)
        .expect("record after send");
    assert_eq!(record.response.status, 201);
    assert_eq!(record.request.url, "https://example.test/login");
    assert!(!format!("{record:?}").contains("top-secret"));

    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({
                "command": OPEN_LAST_RESPONSE,
                "arguments": [{"uri": DOCUMENT_URI, "requestIndex": 0}]
            }),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    assert_eq!(answer["id"], 3);
    assert_eq!(
        answer["result"],
        json!({"id": id, "found": true, "status": 201})
    );

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn send_by_line_and_send_all_queue_the_expected_requests() {
    let transport = MockTransport::new();
    transport.push_response(response(200));
    transport.push_response(response(200));
    transport.push_response(response(200));
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    transcript.handshake().await;
    open_document(
        &mut transcript,
        "### one\nGET https://one.test HTTP/1.1\n\n### two\nGET https://two.test HTTP/1.1\n",
    )
    .await;

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": DOCUMENT_URI, "line": 5}]
            }),
        )
        .await;
    let answer = transcript.recv_response(2).await;
    assert_eq!(
        answer["result"],
        json!({"id": request_id(DOCUMENT_URI, 1), "queued": 1})
    );
    wait_for(|| transcript.execution().records().len() == 1).await;

    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({"command": SEND_ALL, "arguments": [{"uri": DOCUMENT_URI}]}),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    assert_eq!(answer["result"], json!({"queued": 2}));
    wait_for(|| transcript.execution().records().len() == 3).await;
    assert_eq!(
        transcript
            .execution()
            .records()
            .iter()
            .map(|record| record.id.as_str())
            .collect::<Vec<_>>(),
        [
            request_id(DOCUMENT_URI, 1),
            request_id(DOCUMENT_URI, 0),
            request_id(DOCUMENT_URI, 1),
        ]
    );

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn copy_as_curl_returns_a_redacted_command() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;
    open_document(
        &mut transcript,
        "@host = https://example.test\n@token = top-secret\n\n### login\n# @name login\nPOST {{host}}/login HTTP/1.1\nAuthorization: Bearer {{token}}\n",
    )
    .await;

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": COPY_AS_CURL,
                "arguments": [{"uri": DOCUMENT_URI, "line": 6}]
            }),
        )
        .await;
    let answer = transcript.recv_response(2).await;
    let curl = answer["result"].as_str().expect("cURL string result");
    assert!(curl.starts_with("curl -X POST 'https://example.test/login'"));
    assert!(curl.contains("-H 'Authorization: ***'"));
    assert!(!curl.contains("top-secret"));

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(3).await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn invalid_arguments_unknown_commands_and_cancel_errors_are_value_free() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;
    open_document(&mut transcript, "GET https://example.test HTTP/1.1\n").await;

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": DOCUMENT_URI, "line": 1, "requestIndex": 0}]
            }),
        )
        .await;
    let answer = transcript.recv_response(2).await;
    assert_eq!(answer["error"]["code"], -32602);

    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({"command": "restclient.switchEnvironment", "arguments": [{}]}),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    assert_eq!(answer["error"]["code"], -32601);
    assert!(!answer["error"]["message"]
        .as_str()
        .expect("error message")
        .contains("switchEnvironment"));

    transcript
        .request(
            4,
            "workspace/executeCommand",
            json!({"command": CANCEL, "arguments": [{"id": "missing-id"}]}),
        )
        .await;
    let answer = transcript.recv_response(4).await;
    assert_eq!(answer["error"]["code"], -32602);
    assert!(!answer.to_string().contains("missing-id"));

    // An unknown command must not tear down the message loop.
    transcript.request(5, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(5).await["id"], 5);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[derive(Debug)]
struct SlowTransport;

#[async_trait]
impl Transport for SlowTransport {
    async fn send(
        &self,
        _request: &PreparedRequest,
        _options: &SendOptions,
        cancel: CancellationToken,
    ) -> Result<RawResponse, SendError> {
        loop {
            tokio::select! {
                () = cancel.cancelled() => return Err(SendError::Cancelled),
                () = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        }
    }
}

#[tokio::test]
async fn cancel_dispatches_to_the_execution_service() {
    let mut transcript = Transcript::start_with_transport(Arc::new(SlowTransport));
    transcript.handshake().await;
    open_document(&mut transcript, "GET https://example.test HTTP/1.1\n").await;

    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": DOCUMENT_URI, "line": 1}]
            }),
        )
        .await;
    let answer = transcript.recv_response(2).await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));
    wait_for(|| transcript.execution().is_running(&id)).await;

    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({"command": CANCEL, "arguments": [{"id": id}]}),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    assert_eq!(answer["result"], json!({"id": id, "cancelled": true}));
    wait_for(|| !transcript.execution().is_running(&id)).await;

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
