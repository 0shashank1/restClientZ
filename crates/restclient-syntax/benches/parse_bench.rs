//! Parser throughput benchmarks for M2-T9. Two documents are generated from
//! the same seven-line request block so the 1k and 10k budgets in `prompt.md`
//! can be compared directly.

use criterion::{criterion_group, criterion_main, Criterion};
use restclient_syntax::parse_document_with_diagnostics;
use std::hint::black_box;

const BLOCK: &str = "### bench\nGET http://localhost:8080/api/{{id}}?q=1&x=2 HTTP/1.1\nAccept: application/json\nContent-Type: application/json\n\n{\"id\": {{id}}, \"name\": \"value\"}\n";

fn document_with_at_least_lines(lines: usize) -> String {
    let lines_per_block = BLOCK.lines().count();
    let blocks = lines.div_ceil(lines_per_block);
    let mut source = String::with_capacity(blocks * BLOCK.len());
    for _ in 0..blocks {
        source.push_str(BLOCK);
    }
    source
}

fn parse_1k(c: &mut Criterion) {
    let source = document_with_at_least_lines(1_000);
    c.bench_function("parse_document_1k_lines", |b| {
        b.iter(|| parse_document_with_diagnostics(black_box(&source)));
    });
}

fn parse_10k(c: &mut Criterion) {
    let source = document_with_at_least_lines(10_000);
    c.bench_function("parse_document_10k_lines", |b| {
        b.iter(|| parse_document_with_diagnostics(black_box(&source)));
    });
}

criterion_group!(benches, parse_1k, parse_10k);
criterion_main!(benches);
