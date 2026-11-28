#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Code lens transcript: four UTF-16-anchored lenses per request.

mod common;

use restclient_lsp::{CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND};
use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/code-lens.http";

#[tokio::test]
async fn code_lens_lists_four_commands_per_request() {
    let mut transcript = Transcript::start();
    transcript.handshake().await;
    transcript
        .notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DOCUMENT_URI,
                    "languageId": "http",
                    "version": 1,
                    "text": "### one\nGET /one😀 HTTP/1.1\n\n### login\n# @name login\nPOST /login HTTP/1.1\n"
                }
            }),
        )
        .await;
    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["diagnostics"], json!([]));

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
    assert_eq!(lenses.len(), 8);

    assert_eq!(
        lenses[0]["range"],
        json!({
            "start": {"line": 1, "character": 0},
            "end": {"line": 1, "character": 10}
        })
    );
    assert_eq!(lenses[0]["command"]["title"], "Send Request");
    assert_eq!(lenses[0]["command"]["command"], SEND);
    assert_eq!(lenses[0]["command"]["arguments"][0]["uri"], DOCUMENT_URI);
    assert_eq!(lenses[0]["command"]["arguments"][0]["requestIndex"], 0);

    assert_eq!(lenses[1]["command"]["command"], COPY_AS_CURL);
    assert_eq!(lenses[1]["command"]["arguments"][0]["line"], 2);
    assert_eq!(lenses[2]["command"]["command"], CANCEL);
    assert_eq!(
        lenses[2]["command"]["arguments"][0]["id"],
        format!("{DOCUMENT_URI}#0")
    );
    assert_eq!(lenses[3]["command"]["command"], OPEN_LAST_RESPONSE);

    assert_eq!(lenses[4]["range"]["start"]["line"], 5);
    assert_eq!(lenses[4]["command"]["arguments"][0]["requestIndex"], 1);

    transcript.request(3, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 3);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
