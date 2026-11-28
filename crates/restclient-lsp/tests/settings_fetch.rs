#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Configuration is fetched off the message loop and never blocks requests.

mod common;

use restclient_lsp::SettingsStore;
use serde_json::{json, Value};

use common::Transcript;

async fn wait_for_timeout(store: &SettingsStore, expected: u64) -> restclient_lsp::Settings {
    for _ in 0..100 {
        let settings = store.settings().await;
        if settings.timeout_ms == expected {
            return settings;
        }
        tokio::task::yield_now().await;
    }
    panic!("settings did not refresh to {expected} ms");
}

#[tokio::test]
async fn configuration_fetch_does_not_block_the_message_loop() {
    let mut transcript = Transcript::start();
    let initialized = transcript
        .handshake_with_capabilities(json!({"workspace": {"configuration": true}}))
        .await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "restclient-lsp"
    );

    let request = transcript.recv().await;
    assert_eq!(request["method"], "workspace/configuration");
    assert_eq!(request["params"]["items"][0]["section"], "restclient");
    let configuration_id = request["id"].clone();

    // The client deliberately delays its configuration answer. A normal LSP
    // request must still be served while that fetch is outstanding.
    transcript
        .request(
            2,
            "textDocument/documentSymbol",
            json!({
                "textDocument": {"uri": "file:///tmp/not-open.http"}
            }),
        )
        .await;
    let response = transcript.recv().await;
    assert_eq!(response["id"], 2);
    assert_eq!(response["result"], Value::Null);

    transcript
        .respond(configuration_id, json!([{"timeoutMs": 4321}]))
        .await;

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn clients_without_configuration_support_are_never_queried() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;

    // Without a pending configuration request, the next message produced by
    // the server must be the answer to this request.
    transcript.request(2, "shutdown", Value::Null).await;
    let response = transcript.recv().await;
    assert_eq!(response["id"], 2);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn did_change_configuration_refreshes_off_the_message_loop() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "timeoutMs": 4321,
                        "environments": {"dev": {"host": "http://dev.test"}},
                        "activeEnvironment": "dev"
                    }
                }
            }),
        )
        .await;

    // The refresh is spawned, so a normal request must be answered before the
    // new settings are necessarily published.
    transcript.request(2, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 2);

    let settings = wait_for_timeout(transcript.settings(), 4321).await;
    assert_eq!(
        settings.environment_set().lookup("host"),
        Some("http://dev.test")
    );
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}

#[tokio::test]
async fn unknown_did_change_configuration_refetches_from_the_client() {
    let mut transcript = Transcript::start();
    transcript
        .handshake_with_capabilities(json!({"workspace": {"configuration": true}}))
        .await;

    // Initialization and the notification each spawn a capability-gated
    // fetch; both must be answered before the settings store can settle.
    let first = transcript.recv().await;
    assert_eq!(first["method"], "workspace/configuration");
    assert_eq!(first["params"]["items"][0]["section"], "restclient");

    transcript
        .notify("workspace/didChangeConfiguration", json!({"settings": {}}))
        .await;
    let second = transcript.recv().await;
    assert_eq!(second["method"], "workspace/configuration");
    assert_eq!(second["params"]["items"][0]["section"], "restclient");

    for id in [first["id"].clone(), second["id"].clone()] {
        transcript.respond(id, json!([{"timeoutMs": 9876}])).await;
    }

    let settings = wait_for_timeout(transcript.settings(), 9876).await;
    assert_eq!(settings.timeout_ms, 9876);
    transcript.request(2, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 2);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
