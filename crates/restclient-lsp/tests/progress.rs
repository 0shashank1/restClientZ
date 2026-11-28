#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Work-done progress and final message transcripts with scripted transports.

mod common;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use restclient_http::{MockTransport, RawResponse};
use restclient_lsp::{
    request_id, ExecutionRecord, PresentError, Presentation, ResponsePresenter, Settings, CANCEL,
    SEND,
};
use serde_json::{json, Value};

use common::{SlowTransport, Transcript};

const DOCUMENT_URI: &str = "file:///tmp/progress.http";
const RESPONSE_PATH: &str = "/tmp/restclient-progress.httpresp";
const SOURCE: &str = "@token = top-secret\n### login\n# @name login\nPOST https://example.test/login HTTP/1.1\nAuthorization: Bearer {{token}}\n";

#[derive(Debug, Default)]
struct RecordingPresenter {
    labels: Arc<Mutex<Vec<String>>>,
}

impl RecordingPresenter {
    fn labels(&self) -> Vec<String> {
        self.labels.lock().expect("lock labels").clone()
    }
}

impl ResponsePresenter for RecordingPresenter {
    fn write_response(
        &self,
        _root: &Path,
        _settings: &Settings,
        _record: &ExecutionRecord,
        label: &str,
    ) -> Result<PathBuf, PresentError> {
        self.labels
            .lock()
            .expect("lock labels")
            .push(label.to_owned());
        Ok(PathBuf::from(RESPONSE_PATH))
    }
}

fn response() -> RawResponse {
    RawResponse::new(200, "OK", "HTTP/1.1", "hello").with_header("Set-Cookie", "token=top-secret")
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

fn progress_events(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|event| event["method"] == "$/progress")
        .collect()
}

#[tokio::test]
async fn send_reports_progress_and_a_redacted_final_message() {
    let transport = MockTransport::new();
    transport.push_response(response());
    let presenter = Arc::new(RecordingPresenter::default());
    let mut transcript = Transcript::start_with_services(
        Arc::new(transport),
        Arc::clone(&presenter) as Arc<dyn ResponsePresenter>,
    );
    transcript
        .handshake_with_capabilities(json!({"window": {"workDoneProgress": true}}))
        .await;
    open_document(&mut transcript).await;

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
    let (answer, events) = transcript.recv_response_with_events(2).await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));

    let mut all_events = events;
    if !all_events
        .iter()
        .any(|event| event["method"] == "window/showMessage")
    {
        all_events.extend(
            transcript
                .recv_until(|event| event["method"] == "window/showMessage")
                .await,
        );
    }
    let create = all_events
        .iter()
        .find(|event| event["method"] == "window/workDoneProgress/create")
        .expect("progress create request");
    assert_eq!(create["params"]["token"], id);
    let wire = all_events.iter().map(Value::to_string).collect::<String>();
    assert!(!wire.contains("top-secret"));

    let progress = progress_events(&all_events);
    assert_eq!(progress.len(), 3);
    assert_eq!(progress[0]["params"]["value"]["kind"], "begin");
    assert_eq!(
        progress[0]["params"]["value"]["title"],
        "Sending REST request"
    );
    assert_eq!(progress[0]["params"]["value"]["cancellable"], true);
    assert_eq!(progress[0]["params"]["value"]["percentage"], 0);
    assert_eq!(progress[1]["params"]["value"]["kind"], "report");
    assert_eq!(
        progress[1]["params"]["value"]["message"],
        "response received"
    );
    assert_eq!(progress[1]["params"]["value"]["percentage"], 50);
    assert_eq!(progress[2]["params"]["value"]["kind"], "end");
    assert_eq!(progress[2]["params"]["value"]["message"], "done");
    for event in &progress {
        assert_eq!(event["params"]["token"], id);
    }

    let show_document = all_events
        .iter()
        .find(|event| event["method"] == "window/showDocument")
        .expect("response document reveal");
    assert_eq!(show_document["params"]["external"], false);
    assert_eq!(show_document["params"]["takeFocus"], true);

    let summary = all_events
        .iter()
        .find(|event| event["method"] == "window/showMessage")
        .expect("final summary message");
    assert_eq!(summary["params"]["type"], 3);
    let message = summary["params"]["message"].as_str().expect("message text");
    assert!(message.contains("status 200"));
    assert!(message.contains("5B"));
    assert!(message.contains("ms"));
    assert!(message.contains(RESPONSE_PATH));
    assert!(!message.contains("top-secret"));

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(3).await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn cancel_ends_progress_and_keeps_the_loop_responsive() {
    let mut transcript = Transcript::start_with_transport(Arc::new(SlowTransport));
    transcript
        .handshake_with_capabilities(json!({"window": {"workDoneProgress": true}}))
        .await;
    open_document(&mut transcript).await;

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
    let (answer, mut events) = transcript.recv_response_with_events(2).await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(answer["result"]["queued"], 1);
    // The spawned send waits for the client to answer progress/create.
    if !events
        .iter()
        .any(|event| event["method"] == "window/workDoneProgress/create")
    {
        events.extend(
            transcript
                .recv_until(|event| event["method"] == "window/workDoneProgress/create")
                .await,
        );
    }
    wait_for(|| transcript.execution().is_running(&id)).await;

    // A different request must still be answered while the send is in flight.
    transcript
        .request(
            3,
            "textDocument/documentSymbol",
            json!({"textDocument": {"uri": DOCUMENT_URI}}),
        )
        .await;
    let (symbols, symbol_events) = transcript.recv_response_with_events(3).await;
    events.extend(symbol_events);
    assert_eq!(symbols["id"], 3);
    assert!(symbols["result"].is_array());
    assert!(transcript.execution().is_running(&id));

    transcript
        .request(
            4,
            "workspace/executeCommand",
            json!({"command": CANCEL, "arguments": [{"id": id}]}),
        )
        .await;
    let (answer, cancel_events) = transcript.recv_response_with_events(4).await;
    assert_eq!(answer["result"], json!({"id": id, "cancelled": true}));
    events.extend(cancel_events);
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
    wait_for(|| !transcript.execution().is_running(&id)).await;

    let create = events
        .iter()
        .find(|event| event["method"] == "window/workDoneProgress/create")
        .expect("progress create request");
    assert_eq!(create["params"]["token"], id);
    let progress = progress_events(&events);
    assert_eq!(progress.len(), 2);
    assert_eq!(progress[0]["params"]["value"]["kind"], "begin");
    assert_eq!(progress[1]["params"]["value"]["kind"], "end");
    assert_eq!(progress[1]["params"]["value"]["message"], "cancelled");
    assert_eq!(progress[1]["params"]["token"], id);
    let summary = events
        .iter()
        .find(|event| event["method"] == "window/showMessage")
        .expect("cancellation summary");
    assert_eq!(summary["params"]["type"], 3);
    assert_eq!(summary["params"]["message"], "request cancelled");
    let wire = events.iter().map(Value::to_string).collect::<String>();
    assert!(!wire.contains("top-secret"));

    transcript.request(5, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(5).await["id"], 5);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn message_presentation_writes_but_does_not_reveal_a_document() {
    let transport = MockTransport::new();
    transport.push_response(response());
    let presenter = Arc::new(RecordingPresenter::default());
    let mut transcript = Transcript::start_with_services(
        Arc::new(transport),
        Arc::clone(&presenter) as Arc<dyn ResponsePresenter>,
    );
    transcript.handshake().await;
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({"settings": {"restclient": {"presentation": "message"}}}),
        )
        .await;
    open_document(&mut transcript).await;
    let mut is_message = false;
    for _ in 0..200 {
        if transcript.settings().settings().await.presentation == Presentation::Message {
            is_message = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(is_message, "presentation setting did not refresh");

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
    let (answer, mut events) = transcript.recv_response_with_events(2).await;
    assert_eq!(answer["result"]["queued"], 1);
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

    wait_for(|| !presenter.labels().is_empty()).await;
    assert_eq!(presenter.labels(), ["login"]);
    assert!(!events
        .iter()
        .any(|event| event["method"] == "window/showDocument"));
    assert!(!events
        .iter()
        .any(|event| event["method"] == "window/workDoneProgress/create"));
    let summary = events
        .iter()
        .find(|event| event["method"] == "window/showMessage")
        .expect("final summary message");
    let message = summary["params"]["message"].as_str().expect("message text");
    assert!(message.contains("status 200"));
    assert!(message.contains(RESPONSE_PATH));
    assert!(!message.contains("top-secret"));

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(3).await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
