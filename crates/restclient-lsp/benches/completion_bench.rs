//! Completion latency benchmark for M8-T2 (5k-line document, p95 budget 20 ms).
//!
//! Fixed fixtures must fail loudly if they ever become invalid, so benchmark
//! setup uses `expect` here; neither the library nor the server does.
#![allow(clippy::expect_used)]

use std::{hint::black_box, str::FromStr, time::Instant};

use criterion::{criterion_group, criterion_main, Criterion};
use restclient_lsp::{static_completions, CompletionVariables, DocumentStore};
use tower_lsp_server::ls_types::{DidOpenTextDocumentParams, Position, TextDocumentItem, Uri};

const URI: &str = "file:///tmp/completion-bench.http";

const BLOCK: &str = "@host{index} = https://example.test/{index}\n\
###\n\
# @name login{index}\n\
GET {{host{index}}}/api HTTP/1.1\n\
Accept: application/json\n\
\n\
{\"id\": 1}\n";

struct Fixture {
    store: DocumentStore,
    uri: Uri,
    position: Position,
    variables: CompletionVariables,
}

fn fixture() -> Fixture {
    let mut source = String::with_capacity(5_500 * 32);
    for index in 0..715 {
        source.push_str(&BLOCK.replace("{index}", &index.to_string()));
    }
    source.push_str("Authorization: Bearer {{ho");
    let line = u32::try_from(source.lines().count() - 1).unwrap_or(0);
    let character = u32::try_from(source.lines().last().unwrap_or("").len()).unwrap_or(0);
    let store = DocumentStore::new();
    let uri = Uri::from_str(URI).expect("valid uri");
    store.open(&DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "http".into(),
            version: 1,
            text: source.clone(),
        },
    });
    Fixture {
        store,
        uri,
        position: Position::new(line, character),
        variables: CompletionVariables::new(&source, &["token".to_owned()]),
    }
}

fn completion_5k(c: &mut Criterion) {
    let fixture = fixture();
    let snapshot = fixture.store.snapshot(&fixture.uri).expect("open document");

    c.bench_function("completion_5k_lines", |b| {
        b.iter(|| {
            static_completions(
                black_box(&snapshot),
                black_box(fixture.position),
                black_box(&fixture.variables),
            )
        });
    });

    c.bench_function("completion_5k_lines_p95", |b| {
        b.iter_custom(|iterations| {
            let count = usize::try_from(iterations).unwrap_or(0);
            let mut samples = Vec::with_capacity(count);
            for _ in 0..count {
                let start = Instant::now();
                let response = static_completions(
                    black_box(&snapshot),
                    black_box(fixture.position),
                    black_box(&fixture.variables),
                );
                samples.push(start.elapsed());
                black_box(response);
            }
            samples.sort();
            let index = samples.len() * 95 / 100;
            let p95 = samples.get(index).copied().unwrap_or_default();
            println!("completion 5k-line p95: {p95:?}");
            samples.into_iter().sum()
        });
    });
}

criterion_group!(benches, completion_5k);
criterion_main!(benches);
