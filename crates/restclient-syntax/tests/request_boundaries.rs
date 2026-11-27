//! Regression test for M1-T7b: the tree-sitter runnable query and the Rust
//! parser must start requests at the same `###` separators in the fixture
//! corpus. Tree-sitter rows are committed in `parser-boundaries.txt` so the
//! test does not require a tree-sitter CLI or a grammar checkout at runtime.

use restclient_syntax::{parse_document_with_diagnostics, split_blocks, LineIndex};

const BOUNDARIES: &str = include_str!("../../../tests/fixtures/http/parser-boundaries.txt");

fn expected_rows(fixture: &str) -> Vec<u32> {
    let mut found = false;
    let mut rows = Vec::new();
    for line in BOUNDARIES.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if parts.next() == Some(fixture) {
            found = true;
            rows.extend(parts.map(|value| value.parse::<u32>().unwrap_or(u32::MAX)));
        }
    }
    assert!(found, "no tree-sitter boundary row for {fixture}");
    rows
}

#[test]
fn rust_block_boundaries_match_tree_sitter_runnables() {
    let cases = [
        (
            "queries.http",
            include_str!("../../../tests/fixtures/http/queries.http"),
        ),
        (
            "variables.http",
            include_str!("../../../tests/fixtures/http/variables.http"),
        ),
    ];

    for (fixture, source) in cases {
        let expected = expected_rows(fixture);
        let index = LineIndex::new(source);

        let block_rows: Vec<u32> = split_blocks(source)
            .iter()
            .map(|block| index.byte_to_position(source, block.span.start).line)
            .collect();
        assert_eq!(block_rows, expected, "block boundaries in {fixture}");

        let result = parse_document_with_diagnostics(source);
        assert!(
            result.diagnostics.is_empty(),
            "unexpected diagnostics in {fixture}: {:?}",
            result.diagnostics
        );
        let request_rows: Vec<u32> = result
            .document
            .requests()
            .map(|request| index.byte_to_position(source, request.span.start).line)
            .collect();
        assert_eq!(request_rows, expected, "request boundaries in {fixture}");
    }
}
