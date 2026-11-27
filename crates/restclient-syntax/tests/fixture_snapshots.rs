//! Snapshot coverage for M2-T8a: the full `ParseResult` (AST plus syntax
//! diagnostics) for clean and intentionally invalid fixture documents.

use insta::assert_debug_snapshot;
use restclient_syntax::parse_document_with_diagnostics;

#[test]
fn queries_fixture_snapshot() {
    let source = include_str!("../../../tests/fixtures/http/queries.http");
    assert_debug_snapshot!("queries_http", parse_document_with_diagnostics(source));
}

#[test]
fn variables_fixture_snapshot() {
    let source = include_str!("../../../tests/fixtures/http/variables.http");
    assert_debug_snapshot!("variables_http", parse_document_with_diagnostics(source));
}

#[test]
fn diagnostics_fixture_snapshot() {
    let source = include_str!("../../../tests/fixtures/http/diagnostics.http");
    assert_debug_snapshot!("diagnostics_http", parse_document_with_diagnostics(source));
}
