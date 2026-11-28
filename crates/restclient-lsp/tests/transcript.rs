#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Full M5 transcript: sync, diagnostics, symbols, folding and shutdown.

mod common;

use serde_json::{json, Value};

use common::Transcript;

const DOCUMENT_URI: &str = "file:///tmp/transcript-full.http";

fn open_params(text: &str) -> Value {
    json!({
        "textDocument": {
            "uri": DOCUMENT_URI,
            "languageId": "http",
            "version": 1,
            "text": text
        }
    })
}

fn change_params(version: i32, text: &str, range: &Value) -> Value {
    json!({
        "textDocument": {"uri": DOCUMENT_URI, "version": version},
        "contentChanges": [{"range": range, "text": text}]
    })
}

fn document_params() -> Value {
    json!({"textDocument": {"uri": DOCUMENT_URI}})
}

fn expected_diagnostics() -> Value {
    json!([{
        "range": {
            "start": {"line": 11, "character": 5},
            "end": {"line": 11, "character": 16}
        },
        "severity": 2,
        "code": "unresolved-variable",
        "source": "restclient",
        "message": "unresolved variable"
    }])
}

fn expected_symbols() -> Value {
    json!([
        {
            "name": "login",
            "detail": "POST",
            "kind": 6,
            "range": {
                "start": {"line": 3, "character": 0},
                "end": {"line": 10, "character": 0}
            },
            "selectionRange": {
                "start": {"line": 4, "character": 8},
                "end": {"line": 4, "character": 13}
            }
        },
        {
            "name": "GET /{{missing}}",
            "detail": "GET",
            "kind": 6,
            "range": {
                "start": {"line": 10, "character": 0},
                "end": {"line": 12, "character": 0}
            },
            "selectionRange": {
                "start": {"line": 11, "character": 0},
                "end": {"line": 11, "character": 16}
            }
        }
    ])
}

fn expected_folding() -> Value {
    json!([
        {"startLine": 3, "endLine": 8},
        {"startLine": 10, "endLine": 11}
    ])
}

fn initial_text() -> &'static str {
    concat!(
        "@host = https://example.test\n",
        "@user = alice\n",
        "\n",
        "### login\n",
        "# @name login\n",
        "POST {{host}}/login HTTP/1.1\n",
        "Content-Type: application/json\n",
        "\n",
        "{\"user\":\"{{user}}\"}\n",
        "\n",
        "### health\n",
        "GET /health HTTP/1.1\n"
    )
}

#[tokio::test]
async fn full_m5_feature_transcript() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "restclient-lsp"
    );
    assert!(
        initialized["result"]["capabilities"]["documentSymbolProvider"]
            .as_bool()
            .unwrap_or(false)
    );
    assert!(
        initialized["result"]["capabilities"]["foldingRangeProvider"]
            .as_bool()
            .unwrap_or(false)
    );

    transcript
        .notify("textDocument/didOpen", open_params(initial_text()))
        .await;
    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["uri"], DOCUMENT_URI);
    assert_eq!(published["params"]["version"], 1);
    assert_eq!(published["params"]["diagnostics"], json!([]));

    // Replace `/health` on line 11 with an unresolved variable; the edit goes
    // through the incremental UTF-16 range path of the document store.
    let edit = json!({
        "start": {"line": 11, "character": 4},
        "end": {"line": 11, "character": 11}
    });
    transcript
        .notify(
            "textDocument/didChange",
            change_params(2, "/{{missing}}", &edit),
        )
        .await;
    let published = transcript.recv().await;
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    assert_eq!(published["params"]["version"], 2);
    assert_eq!(published["params"]["diagnostics"], expected_diagnostics());

    transcript
        .request(2, "textDocument/documentSymbol", document_params())
        .await;
    let symbols = transcript.recv().await;
    assert_eq!(symbols["id"], 2);
    assert_eq!(symbols["result"], expected_symbols());

    transcript
        .request(3, "textDocument/foldingRange", document_params())
        .await;
    let folding = transcript.recv().await;
    assert_eq!(folding["id"], 3);
    assert_eq!(folding["result"], expected_folding());

    transcript.request(4, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv().await["id"], 4);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
