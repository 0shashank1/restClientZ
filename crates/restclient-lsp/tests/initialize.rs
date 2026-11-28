#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Transcript smoke test for the M5 server skeleton.

mod common;

use restclient_lsp::M6_COMMANDS;
use serde_json::{json, Value};

use common::Transcript;

#[tokio::test]
async fn initialize_and_shutdown_over_stdio() {
    let mut transcript = Transcript::start();
    transcript
        .request(
            1,
            "initialize",
            json!({"processId": null, "rootUri": null, "capabilities": {}, "trace": "off"}),
        )
        .await;

    let response = transcript.recv().await;
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 1);
    assert_eq!(response["result"]["serverInfo"]["name"], "restclient-lsp");
    let capabilities = &response["result"]["capabilities"];
    assert_eq!(capabilities["textDocumentSync"]["change"], 2);
    assert_eq!(capabilities["documentSymbolProvider"], true);
    assert_eq!(capabilities["foldingRangeProvider"], true);
    assert_eq!(capabilities["codeLensProvider"]["resolveProvider"], false);
    assert_eq!(
        capabilities["codeActionProvider"],
        json!({"codeActionKinds": ["", "refactor.extract"], "resolveProvider": false})
    );
    assert_eq!(
        capabilities["executeCommandProvider"]["commands"],
        json!(M6_COMMANDS)
    );

    transcript.notify("initialized", json!({})).await;
    transcript.request(2, "shutdown", Value::Null).await;
    let response = transcript.recv().await;
    assert_eq!(response["id"], 2);
    assert!(response["result"].is_null());

    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
