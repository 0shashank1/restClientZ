#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! One golden transcript from initialize through send, presentation and cancel.
//! No network or Zed process is involved; all messages are framed in-process.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;
use restclient_http::{PreparedRequest, RawResponse, SendError, SendOptions, Transport};
use restclient_lsp::{
    request_id, DocumentPresenter, CANCEL, CLEAR_COOKIES, CLEAR_HISTORY, COPY_AS_CURL,
    OPEN_LAST_RESPONSE, SEND, SEND_ALL, SWITCH_ENVIRONMENT,
};
use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/golden.http";
const SOURCE: &str = "@token = top-secret\n### login\n# @name login\nPOST https://example.test/login HTTP/1.1\nAuthorization: Bearer {{token}}\n";

/// Answers the first send, then waits for cancellation on the second.
struct FirstThenSlow {
    calls: AtomicUsize,
}

#[async_trait]
impl Transport for FirstThenSlow {
    async fn send(
        &self,
        _request: &PreparedRequest,
        _options: &SendOptions,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<RawResponse, SendError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            return Ok(RawResponse::new(200, "OK", "HTTP/1.1", "hello")
                .with_header("Set-Cookie", "token=top-secret"));
        }
        loop {
            tokio::select! {
                () = cancel.cancelled() => return Err(SendError::Cancelled),
                () = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        }
    }
}

fn response_dir() -> PathBuf {
    std::env::temp_dir().join(format!("restclient-golden-{}", std::process::id()))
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

fn progress_events(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|event| event["method"] == "$/progress")
        .collect()
}

async fn configure_response_dir(transcript: &mut Transcript, directory: &Path) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({"settings": {"restclient": {"responseDir": directory.to_string_lossy()}}}),
        )
        .await;
    let mut configured = false;
    for _ in 0..200 {
        if transcript.settings().settings().await.response_dir == directory {
            configured = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(configured, "response directory did not refresh");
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
    let published = transcript.recv().await;
    assert_eq!(published["jsonrpc"], "2.0");
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["uri"], DOCUMENT_URI);
    assert_eq!(published["params"]["diagnostics"], json!([]));
}

async fn assert_code_lenses(transcript: &mut Transcript, id: &str) {
    transcript
        .request(
            2,
            "textDocument/codeLens",
            json!({"textDocument": {"uri": DOCUMENT_URI}}),
        )
        .await;
    let response = transcript.recv().await;
    assert_eq!(response["id"], 2);
    let lenses = response["result"].as_array().expect("code lens array");
    assert_eq!(lenses.len(), 4);
    let expected = [
        json!(SEND),
        json!(COPY_AS_CURL),
        json!(CANCEL),
        json!(OPEN_LAST_RESPONSE),
    ];
    for (index, command) in expected.iter().enumerate() {
        assert!(lenses[index]["command"]["title"].is_string());
        assert_eq!(lenses[index]["command"]["command"], *command);
    }
    assert_eq!(lenses[0]["command"]["arguments"][0]["requestIndex"], 0);
    assert_eq!(lenses[1]["command"]["arguments"][0]["line"], 4);
    assert_eq!(lenses[2]["command"]["arguments"][0]["id"], id);
    assert_eq!(lenses[3]["command"]["arguments"][0]["requestIndex"], 0);
    assert!(!response["result"].to_string().contains("top-secret"));
}

fn assert_first_send(events: &[Value], id: &str, directory: &Path) -> usize {
    let create = events
        .iter()
        .find(|event| event["method"] == "window/workDoneProgress/create")
        .expect("progress create");
    assert_eq!(create["jsonrpc"], "2.0");
    assert_eq!(create["params"], json!({"token": id}));
    let progress = progress_events(events);
    assert_eq!(progress.len(), 3);
    for event in &progress {
        assert_eq!(event["params"]["token"], id);
    }
    assert_eq!(
        progress[0]["params"]["value"],
        json!({
            "kind": "begin",
            "title": "Sending REST request",
            "cancellable": true,
            "message": "sending",
            "percentage": 0
        })
    );
    assert_eq!(
        progress[1]["params"]["value"],
        json!({"kind": "report", "message": "response received", "percentage": 50})
    );
    assert_eq!(
        progress[2]["params"]["value"],
        json!({"kind": "end", "message": "done"})
    );

    let reveal = events
        .iter()
        .find(|event| event["method"] == "window/showDocument")
        .expect("response reveal");
    assert_eq!(reveal["params"]["external"], false);
    assert_eq!(reveal["params"]["takeFocus"], true);
    let response_uri = reveal["params"]["uri"].as_str().expect("response uri");
    assert!(response_uri.starts_with("file://"));
    assert!(response_uri.ends_with(".httpresp"));

    let summary = events
        .iter()
        .find(|event| event["method"] == "window/showMessage")
        .expect("final summary");
    assert_eq!(summary["params"]["type"], 3);
    let message = summary["params"]["message"].as_str().expect("summary text");
    assert!(message.starts_with("request completed: status 200, "));
    assert!(message.contains("5B"));
    assert!(message.contains("ms"));
    assert!(message.contains(directory.to_string_lossy().as_ref()));

    let written = fs::read_dir(directory)
        .expect("response directory exists")
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_string_lossy().ends_with(".httpresp"))
        .expect("written response file");
    let file_text = fs::read_to_string(written.path()).expect("response file is text");
    assert!(file_text.contains("200 OK"));
    assert!(file_text.contains("hello"));
    assert!(!file_text.contains("top-secret"));
    assert!(!events
        .iter()
        .map(Value::to_string)
        .collect::<String>()
        .contains("top-secret"));
    events
        .iter()
        .filter(|event| event["method"] == "window/workDoneProgress/create")
        .count()
}

async fn assert_cancel_flow(transcript: &mut Transcript, events: &mut Vec<Value>, id: &str) {
    transcript
        .request(
            4,
            "workspace/executeCommand",
            json!({"command": SEND, "arguments": [{"uri": DOCUMENT_URI, "line": 4}]}),
        )
        .await;
    let (answer, second_events) = transcript.recv_response_with_events(4).await;
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));
    events.extend(second_events);
    if events
        .iter()
        .filter(|event| event["method"] == "window/workDoneProgress/create")
        .count()
        < 2
    {
        events.extend(
            transcript
                .recv_until(|event| event["method"] == "window/workDoneProgress/create")
                .await,
        );
    }
    wait_for(|| transcript.execution().is_running(id)).await;

    transcript
        .request(
            5,
            "workspace/executeCommand",
            json!({"command": CANCEL, "arguments": [{"id": id}]}),
        )
        .await;
    let (answer, cancel_events) = transcript.recv_response_with_events(5).await;
    assert_eq!(answer["result"], json!({"id": id, "cancelled": true}));
    events.extend(cancel_events);
    if !events.iter().any(|event| {
        event["method"] == "window/showMessage" && event["params"]["message"] == "request cancelled"
    }) {
        events.extend(
            transcript
                .recv_until(|event| {
                    event["method"] == "window/showMessage"
                        && event["params"]["message"] == "request cancelled"
                })
                .await,
        );
    }
    wait_for(|| !transcript.execution().is_running(id)).await;

    let cancelled_progress = progress_events(events);
    assert!(cancelled_progress
        .iter()
        .any(|event| event["params"]["value"]["kind"] == "begin"));
    assert!(cancelled_progress
        .iter()
        .any(|event| event["params"]["value"] == json!({"kind": "end", "message": "cancelled"})));
    let summary = events
        .iter()
        .find(|event| {
            event["method"] == "window/showMessage"
                && event["params"]["message"] == "request cancelled"
        })
        .expect("cancellation summary");
    assert_eq!(summary["params"]["type"], 3);
    assert!(!events
        .iter()
        .map(Value::to_string)
        .collect::<String>()
        .contains("top-secret"));
}

async fn finish(mut transcript: Transcript) {
    transcript.request(6, "shutdown", Value::Null).await;
    let response = transcript.recv().await;
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 6);
    assert_eq!(response["result"], Value::Null);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn full_send_present_and_cancel_flow_is_redacted() {
    let directory = response_dir();
    let _ = fs::remove_dir_all(&directory);
    let mut transcript = Transcript::start_with_services(
        Arc::new(FirstThenSlow {
            calls: AtomicUsize::new(0),
        }),
        Arc::new(DocumentPresenter),
    );

    // initialize → advertised execution capabilities.
    let initialized = transcript
        .handshake_with_capabilities(json!({"window": {"workDoneProgress": true}}))
        .await;
    assert_eq!(initialized["jsonrpc"], "2.0");
    assert_eq!(initialized["id"], 1);
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "restclient-lsp"
    );
    let capabilities = &initialized["result"]["capabilities"];
    assert_eq!(capabilities["textDocumentSync"]["change"], 2);
    assert_eq!(capabilities["documentSymbolProvider"], true);
    assert_eq!(capabilities["foldingRangeProvider"], true);
    assert_eq!(
        capabilities["codeLensProvider"],
        json!({"resolveProvider": false})
    );
    assert_eq!(
        capabilities["codeActionProvider"],
        json!({"codeActionKinds": ["", "refactor.extract"], "resolveProvider": false})
    );
    assert_eq!(
        capabilities["executeCommandProvider"]["commands"],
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
    assert_eq!(
        capabilities["completionProvider"]["triggerCharacters"],
        json!(["{", "$", ".", " ", ":"])
    );
    assert_eq!(capabilities["hoverProvider"], true);

    configure_response_dir(&mut transcript, &directory).await;
    open_document(&mut transcript).await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_code_lenses(&mut transcript, &id).await;

    // Send → progress → redacted document reveal → final summary.
    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({"command": SEND, "arguments": [{"uri": DOCUMENT_URI, "requestIndex": 0}]}),
        )
        .await;
    let (answer, mut events) = transcript.recv_response_with_events(3).await;
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));
    if !events
        .iter()
        .any(|event| event["method"] == "window/showMessage")
    {
        events.extend(
            transcript
                .recv_until(|event| event["method"] == "window/showMessage")
                .await,
        );
    }
    assert_eq!(assert_first_send(&events, &id, &directory), 1);

    // A second send is cancelled by id after its progress has started.
    assert_cancel_flow(&mut transcript, &mut events, &id).await;
    finish(transcript).await;
    let _ = fs::remove_dir_all(&directory);
}
