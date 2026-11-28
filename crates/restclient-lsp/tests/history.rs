#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Golden transcripts for bounded persistent history.
//!
//! The scripted transport returns a response whose header and body contain
//! secret-looking values, while the request URL carries a secret query value.
//! Default history must contain none of them. The explicit opt-in must store
//! the body and full target, and `clearHistory` must delete the file.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

use restclient_http::{MockTransport, RawResponse};
use restclient_lsp::{request_id, CLEAR_HISTORY, SEND};
use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/history-golden.http";
const SOURCE: &str = "### login\n# @name login\nGET https://example.test/login?token=query-secret HTTP/1.1\nAuthorization: Bearer header-secret\n";
const SECRETS: [&str; 3] = ["query-secret", "header-secret", "body-secret"];

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

fn response_dir() -> PathBuf {
    let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "restclient-history-golden-{unique}-{}",
        std::process::id()
    ))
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

async fn configure(transcript: &mut Transcript, directory: &Path, unredacted: bool) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "responseDir": directory.to_string_lossy(),
                        "maxResponses": 3,
                        "historyEnabled": true,
                        "allowUnredactedHistory": unredacted
                    }
                }
            }),
        )
        .await;
    let mut configured = false;
    for _ in 0..200 {
        let settings = transcript.settings().settings().await;
        if settings.response_dir == directory
            && settings.history_enabled
            && settings.allow_unredacted_history == unredacted
        {
            configured = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(configured, "history settings did not refresh");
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
    transcript
        .recv_until(|message| message["method"] == "textDocument/publishDiagnostics")
        .await;
}

async fn send(transcript: &mut Transcript) -> Value {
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
    assert_eq!(answer["result"]["queued"], 1);
    let serialized = events.iter().map(Value::to_string).collect::<String>();
    for secret in SECRETS {
        assert!(!serialized.contains(secret), "secret reached LSP events");
    }
    answer
}

fn history_path(directory: &Path) -> PathBuf {
    directory.join("history").join("history.jsonl")
}

fn assert_no_secrets(text: &str) {
    for secret in SECRETS {
        assert!(!text.contains(secret), "secret reached persistent history");
    }
}

#[tokio::test]
async fn default_history_is_redacted_and_clear_removes_it() {
    let directory = response_dir();
    let transport = MockTransport::new();
    let mut response = RawResponse::new(200, "OK", "HTTP/1.1", "body-secret");
    response = response.with_header("Set-Cookie", "session=header-secret");
    transport.push_response(response);
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    transcript.handshake().await;
    configure(&mut transcript, &directory, false).await;
    open_document(&mut transcript).await;
    send(&mut transcript).await;

    let path = history_path(&directory);
    wait_for(|| {
        fs::read_to_string(&path)
            .is_ok_and(|text| text.lines().count() == 1 && text.trim_end().ends_with('}'))
    })
    .await;
    let text = fs::read_to_string(&path).expect("read history file");
    assert_no_secrets(&text);
    assert!(text.contains("https://example.test"), "{text}");
    assert!(!text.contains("/login"));
    assert!(text.contains("\"status\":200"));
    assert!(!text.contains("unredactedBody"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path)
            .expect("history metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        let directory_mode = fs::metadata(path.parent().expect("history directory"))
            .expect("history directory metadata")
            .permissions()
            .mode();
        assert_eq!(directory_mode & 0o777, 0o700);
    }

    transcript
        .request(
            3,
            "workspace/executeCommand",
            json!({"command": CLEAR_HISTORY, "arguments": []}),
        )
        .await;
    let answer = transcript.recv_response(3).await;
    assert_eq!(answer["result"], json!({"cleared": true}));
    wait_for(|| !path.exists()).await;

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(4).await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
    let _ = fs::remove_dir_all(&directory);
}

#[tokio::test]
async fn explicit_opt_in_stores_bounded_unredacted_entries() {
    let directory = response_dir();
    let transport = MockTransport::new();
    for _ in 0..3 {
        let response = RawResponse::new(200, "OK", "HTTP/1.1", "body-secret");
        transport.push_response(response);
    }
    let mut transcript = Transcript::start_with_transport(Arc::new(transport));
    transcript.handshake().await;
    configure(&mut transcript, &directory, true).await;
    open_document(&mut transcript).await;

    for _ in 0..3 {
        send(&mut transcript).await;
        let id = request_id(DOCUMENT_URI, 0);
        wait_for(|| transcript.execution().record(&id).is_some()).await;
    }

    let path = history_path(&directory);
    wait_for(|| fs::read_to_string(&path).is_ok_and(|text| text.lines().count() == 3)).await;
    let text = fs::read_to_string(&path).expect("read history file");
    assert_eq!(text.lines().count(), 3);
    assert!(text.contains("body-secret"));
    assert!(text.contains("query-secret"));
    assert!(
        text.contains("header-secret") || text.contains("***"),
        "{text}"
    );

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(3).await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
    let _ = fs::remove_dir_all(&directory);
}
