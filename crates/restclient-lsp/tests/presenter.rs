#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Response presentation transcripts with scripted transport and presenter.

mod common;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use restclient_http::{MockTransport, RawResponse};
use restclient_lsp::{
    request_id, ExecutionRecord, PresentError, Presentation, ResponsePresenter, Settings,
    OPEN_LAST_RESPONSE, SEND,
};
use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/presenter.http";
const RESPONSE_URI: &str = "file:///tmp/restclient-presenter-transcript.httpresp";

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
        Ok(PathBuf::from(
            "/tmp/restclient-presenter-transcript.httpresp",
        ))
    }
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
async fn send_and_open_last_response_reveal_redacted_documents() {
    let transport = MockTransport::new();
    transport.push_response(
        RawResponse::new(200, "OK", "HTTP/1.1", "hello")
            .with_header("Set-Cookie", "token=top-secret"),
    );
    let presenter = Arc::new(RecordingPresenter::default());
    let mut transcript = Transcript::start_with_services(
        Arc::new(transport),
        Arc::clone(&presenter) as Arc<dyn ResponsePresenter>,
    );
    transcript.handshake().await;
    open_document(
        &mut transcript,
        "### login\n# @name login\nPOST https://example.test/login HTTP/1.1\n",
    )
    .await;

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
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));

    wait_for(|| !presenter.labels().is_empty()).await;
    assert_eq!(presenter.labels(), ["login"]);
    if !events
        .iter()
        .any(|event| event["method"] == "window/showDocument")
    {
        events.extend(
            transcript
                .recv_until(|event| event["method"] == "window/showDocument")
                .await,
        );
    }
    let request = events
        .iter()
        .find(|event| event["method"] == "window/showDocument")
        .expect("response document reveal");
    assert_eq!(request["params"]["uri"], RESPONSE_URI);
    assert_eq!(request["params"]["external"], false);
    assert_eq!(request["params"]["takeFocus"], true);
    assert!(!request.to_string().contains("top-secret"));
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
    assert!(events
        .iter()
        .any(|event| event["method"] == "window/showMessage"));

    let record = transcript
        .execution()
        .record(&id)
        .expect("cached response record");
    assert!(!format!("{record:?}").contains("top-secret"));

    // Reopening a cached response must not resend the request, only reveal it.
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
    // The command handler waits for showDocument before returning its answer.
    let (answer, events) = transcript.recv_response_with_events(3).await;
    assert!(events
        .iter()
        .any(|event| event["method"] == "window/showDocument"));
    wait_for(|| presenter.labels().len() == 2).await;
    assert_eq!(presenter.labels(), ["login", "login"]);
    assert_eq!(answer["id"], 3);
    assert_eq!(
        answer["result"],
        json!({"id": id, "found": true, "status": 200})
    );

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn message_presentation_writes_but_does_not_reveal_a_document() {
    let transport = MockTransport::new();
    transport.push_response(RawResponse::new(200, "OK", "HTTP/1.1", "hello"));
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
    transcript
        .request(
            2,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": "file:///tmp/not-open.http", "line": 1}]
            }),
        )
        .await;
    assert_eq!(transcript.recv_response(2).await["error"]["code"], -32602);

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
    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");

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
            3,
            "workspace/executeCommand",
            json!({
                "command": SEND,
                "arguments": [{"uri": DOCUMENT_URI, "line": 1}]
            }),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    let id = request_id(DOCUMENT_URI, 0);
    assert_eq!(answer["result"], json!({"id": id, "queued": 1}));
    wait_for(|| transcript.execution().record(&id).is_some()).await;
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(presenter.labels(), ["L1"]);

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
