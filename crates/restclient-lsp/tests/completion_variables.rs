#![allow(clippy::expect_used, clippy::panic)]

//! Snapshot and latency coverage for interpolation completions (M8-T2).

use std::{str::FromStr, time::Instant};

use restclient_lsp::{static_completions, CompletionVariables, DocumentStore};
use tower_lsp_server::ls_types::{
    CompletionResponse, CompletionTextEdit, DidOpenTextDocumentParams, Documentation, Position,
    TextDocumentItem, Uri,
};

const URI: &str = "file:///tmp/variables.http";

fn document(text: &str) -> DocumentStore {
    let store = DocumentStore::new();
    let uri = Uri::from_str(URI).expect("valid uri");
    store.open(&DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri,
            language_id: "http".into(),
            version: 1,
            text: text.into(),
        },
    });
    store
}

fn describe(response: CompletionResponse) -> String {
    match response {
        CompletionResponse::Array(items) => items
            .into_iter()
            .map(|item| {
                let insert = match item.text_edit {
                    Some(CompletionTextEdit::Edit(edit)) => edit.new_text,
                    _ => "none".to_owned(),
                };
                let documentation = match item.documentation {
                    Some(Documentation::String(text)) => text,
                    _ => String::new(),
                };
                format!(
                    "{} | {} | {} | {}",
                    item.label,
                    item.detail.unwrap_or_default(),
                    documentation,
                    insert
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        CompletionResponse::List(_) => "unexpected completion list".to_owned(),
    }
}

#[test]
fn interpolation_completion_lists_are_stable() {
    let source = "@host = https://example.test\n# @name login\nGET {{host}}/login\nHost: {{";
    let store = document(source);
    let uri = Uri::from_str(URI).expect("valid uri");
    let snapshot = store.snapshot(&uri).expect("open document");
    let variables = CompletionVariables::new(source, &["token".to_owned()]);

    insta::assert_snapshot!(
        "interpolation_all_variable_groups",
        describe(static_completions(
            &snapshot,
            Position::new(3, 8),
            &variables
        ))
    );

    let system_source = "GET / HTTP/1.1\nAuthorization: Bearer {{$tim";
    let store = document(system_source);
    let snapshot = store.snapshot(&uri).expect("open document");
    let variables = CompletionVariables::new(system_source, &[]);
    insta::assert_snapshot!(
        "interpolation_system_prefix",
        describe(static_completions(
            &snapshot,
            Position::new(1, 28),
            &variables
        ))
    );

    let path_source = "# @name login\nGET /login\nX-Token: {{login.response.b";
    let store = document(path_source);
    let snapshot = store.snapshot(&uri).expect("open document");
    let variables = CompletionVariables::new(path_source, &[]);
    insta::assert_snapshot!(
        "interpolation_request_path",
        describe(static_completions(
            &snapshot,
            Position::new(2, 27),
            &variables
        ))
    );
}

fn five_thousand_line_fixture() -> (DocumentStore, Position, CompletionVariables, Uri) {
    const BLOCK: &str = "@host{index} = https://example.test/{index}\n\
###\n\
# @name login{index}\n\
GET {{host{index}}}/api HTTP/1.1\n\
Accept: application/json\n\
\n\
{\"id\": 1}\n";

    let mut source = String::with_capacity(5_500 * 32);
    for index in 0..715 {
        source.push_str(&BLOCK.replace("{index}", &index.to_string()));
    }
    source.push_str("Authorization: Bearer {{ho");
    let last_line = source.lines().last().expect("target line");
    let character = u32::try_from(last_line.len()).unwrap_or(0);
    let line = u32::try_from(source.lines().count() - 1).unwrap_or(0);
    let variables = CompletionVariables::new(&source, &["token".to_owned()]);
    (
        document(&source),
        Position::new(line, character),
        variables,
        Uri::from_str(URI).expect("valid uri"),
    )
}

#[test]
fn completion_p95_on_five_thousand_lines_is_under_budget() {
    let (store, position, variables, uri) = five_thousand_line_fixture();
    let snapshot = store.snapshot(&uri).expect("open document");
    let mut samples = Vec::with_capacity(100);
    for _ in 0..samples.capacity() {
        let start = Instant::now();
        let response = static_completions(&snapshot, position, &variables);
        samples.push(start.elapsed());
        assert!(!matches!(response, CompletionResponse::List(_)));
    }
    samples.sort();
    let p95 = samples[samples.len() * 95 / 100];
    eprintln!("completion 5k-line p95: {p95:?}");
    assert!(
        p95.as_millis() < 20,
        "completion p95 {p95:?} exceeded the 20 ms budget"
    );
}
