#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! One combined M8 golden corpus over the real in-process LSP server.
//!
//! The sequence is completion → hover → definition/references/rename →
//! codeActions → executeCommand. The fixture and settings contain secrets so
//! every response can be checked for value leakage at once.

mod common;

use common::Transcript;
use restclient_lsp::{CLEAR_COOKIES, CLEAR_HISTORY, M8_COMMANDS, SWITCH_ENVIRONMENT};
use serde_json::{json, Value};

const DOCUMENT_URI: &str = "file:///tmp/m8-corpus.http";
const SECRETS: [&str; 3] = ["top-secret-file", "dev-secret", "prod-secret"];
const SOURCE: &str = concat!(
    "@host = https://example.test\n",
    "@token = \"😀 top-secret-file\"\n",
    "### login\n",
    "# @name login\n",
    "GET {{host}}/{{token}} HTTP/1.1\n",
    "Accept: application/json\n",
    "X-Note: 😀 {{token}}\n",
);

fn position(line: u32, character: u32) -> Value {
    json!({"line": line, "character": character})
}

fn text_document_position(line: u32, character: u32) -> Value {
    json!({
        "textDocument": {"uri": DOCUMENT_URI},
        "position": position(line, character)
    })
}

async fn request(transcript: &mut Transcript, id: u64, method: &str, params: Value) -> Value {
    transcript.request(id, method, params).await;
    transcript.recv_response(id).await
}

fn assert_no_secrets(responses: &[Value]) {
    let serialized = responses.iter().map(Value::to_string).collect::<String>();
    for secret in SECRETS {
        assert!(!serialized.contains(secret), "secret leaked into M8 corpus");
    }
}

async fn configure_environments(transcript: &mut Transcript) {
    transcript
        .notify(
            "workspace/didChangeConfiguration",
            json!({
                "settings": {
                    "restclient": {
                        "environments": {
                            "dev": {"token": "dev-secret", "apiKey": "dev-only"},
                            "prod": {"token": "prod-secret"}
                        },
                        "activeEnvironment": "dev"
                    }
                }
            }),
        )
        .await;
    for _ in 0..200 {
        if transcript
            .settings()
            .settings()
            .await
            .visible_variable_names()
            .iter()
            .any(|name| name == "apiKey")
        {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("settings did not refresh");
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
    let published = transcript
        .recv_until(|message| message["method"] == "textDocument/publishDiagnostics")
        .await;
    assert_eq!(
        published.last().expect("diagnostic")["params"]["diagnostics"],
        json!([])
    );
}

async fn assert_completion_and_hover(transcript: &mut Transcript) -> Vec<Value> {
    let completion = request(
        transcript,
        2,
        "textDocument/completion",
        text_document_position(4, 15),
    )
    .await;
    let items = completion["result"].as_array().expect("completion array");
    assert!(items.iter().any(|item| item["label"] == "token"));
    assert!(items.iter().any(|item| item["label"] == "host"));

    let hover = request(
        transcript,
        3,
        "textDocument/hover",
        text_document_position(4, 15),
    )
    .await;
    let text = hover["result"]["contents"]["value"]
        .as_str()
        .expect("markdown hover");
    assert!(text.contains("`***`"), "hover did not mask the token");
    vec![completion, hover]
}

async fn assert_navigation(transcript: &mut Transcript) -> Vec<Value> {
    let definition = request(
        transcript,
        4,
        "textDocument/definition",
        text_document_position(6, 15),
    )
    .await;
    assert_eq!(
        definition["result"],
        json!({
            "uri": DOCUMENT_URI,
            "range": {"start": position(1, 1), "end": position(1, 6)}
        })
    );

    let references = request(
        transcript,
        5,
        "textDocument/references",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "context": {"includeDeclaration": true}
        }),
    )
    .await;
    let locations = references["result"].as_array().expect("reference array");
    assert_eq!(locations.len(), 3);
    assert_eq!(locations[2]["range"]["start"], position(6, 13));

    let prepared = request(
        transcript,
        6,
        "textDocument/prepareRename",
        text_document_position(6, 15),
    )
    .await;
    assert_eq!(
        prepared["result"],
        json!({
            "range": {"start": position(6, 13), "end": position(6, 18)},
            "placeholder": "token"
        })
    );

    let renamed = request(
        transcript,
        7,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "position": position(1, 3),
            "newName": "apiToken"
        }),
    )
    .await;
    let edits = renamed["result"]["changes"][DOCUMENT_URI]
        .as_array()
        .expect("workspace edits");
    assert_eq!(edits.len(), 3);
    assert!(edits.iter().all(|edit| edit["newText"] == "apiToken"));
    vec![definition, references, prepared, renamed]
}

async fn assert_code_actions(transcript: &mut Transcript) -> Vec<Value> {
    let actions = request(
        transcript,
        8,
        "textDocument/codeAction",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "range": {"start": position(4, 5), "end": position(4, 5)},
            "context": {"diagnostics": []}
        }),
    )
    .await;
    let values = actions["result"].as_array().expect("action array");
    let titles = values
        .iter()
        .map(|action| action["title"].as_str().unwrap_or(""))
        .collect::<Vec<_>>();
    assert!(titles.contains(&"Send Request"));
    assert!(titles.contains(&"Copy as cURL"));
    assert!(titles.contains(&"Cancel"));
    assert!(titles.contains(&"Open Last Response"));
    assert!(titles.contains(&"Switch environment → dev"));
    assert!(titles.contains(&"Switch environment → prod"));

    let extraction = request(
        transcript,
        9,
        "textDocument/codeAction",
        json!({
            "textDocument": {"uri": DOCUMENT_URI},
            "range": {"start": position(6, 13), "end": position(6, 18)},
            "context": {"diagnostics": []}
        }),
    )
    .await;
    let values = extraction["result"].as_array().expect("action array");
    let edit = values
        .iter()
        .find(|action| action["title"] == "Extract to file variable")
        .expect("extract action");
    assert_eq!(edit["kind"], "refactor.extract");
    assert_eq!(
        edit["edit"]["changes"][DOCUMENT_URI][0]["newText"],
        "@extracted = token\n"
    );
    vec![actions, extraction]
}

async fn assert_execute_commands(transcript: &mut Transcript) -> Vec<Value> {
    let switched = request(
        transcript,
        10,
        "workspace/executeCommand",
        json!({"command": SWITCH_ENVIRONMENT, "arguments": [{"name": "prod"}]}),
    )
    .await;
    assert_eq!(switched["result"], json!({"switched": true}));
    assert_eq!(
        transcript
            .settings()
            .settings()
            .await
            .active_environment
            .as_deref(),
        Some("prod")
    );

    let mut responses = vec![switched];
    for (index, command) in [CLEAR_COOKIES, CLEAR_HISTORY].into_iter().enumerate() {
        responses.push(
            request(
                transcript,
                11 + index as u64,
                "workspace/executeCommand",
                json!({"command": command, "arguments": []}),
            )
            .await,
        );
    }
    assert!(responses[1..]
        .iter()
        .all(|response| response["result"] == json!({"cleared": true})));
    responses
}

#[tokio::test]
async fn m8_editor_features_share_one_value_free_transcript() {
    let mut transcript = Transcript::start();
    let initialized = transcript.handshake().await;
    let capabilities = &initialized["result"]["capabilities"];
    assert_eq!(
        capabilities["completionProvider"]["triggerCharacters"],
        json!(["{", "$", ".", " ", ":"])
    );
    assert_eq!(capabilities["hoverProvider"], true);
    assert_eq!(capabilities["definitionProvider"], true);
    assert_eq!(capabilities["referencesProvider"], true);
    assert_eq!(capabilities["renameProvider"]["prepareProvider"], true);
    assert!(capabilities["codeActionProvider"].is_object());
    assert_eq!(
        capabilities["executeCommandProvider"]["commands"],
        json!(M8_COMMANDS)
    );

    configure_environments(&mut transcript).await;
    open_document(&mut transcript).await;
    let mut responses = assert_completion_and_hover(&mut transcript).await;
    responses.extend(assert_navigation(&mut transcript).await);
    responses.extend(assert_code_actions(&mut transcript).await);
    responses.extend(assert_execute_commands(&mut transcript).await);
    assert_no_secrets(&responses);

    transcript.request(20, "shutdown", Value::Null).await;
    assert_eq!(transcript.recv_response(20).await["id"], 20);
    transcript.notify("exit", json!({})).await;
    transcript.finish().await;
}
