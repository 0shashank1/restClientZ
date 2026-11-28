#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Configuration is fetched off the message loop and never blocks requests.

mod common;

use serde_json::{json, Value};

use common::Transcript;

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
