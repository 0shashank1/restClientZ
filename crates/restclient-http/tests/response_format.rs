//! Snapshot tests for safe response presentation.
#![allow(clippy::expect_used)] // fixed test fixtures must fail loudly

use std::time::Duration;

use restclient_http::{
    format_httpresp, format_response, format_response_with_name, RawResponse, ResponseFormat,
    Timing,
};

fn json_response() -> RawResponse {
    let mut timing = Timing::default();
    timing.total = Duration::from_millis(123);
    RawResponse::new(
        200,
        "OK",
        "HTTP/1.1",
        br#"{"name":"widget","qty":2}"#.to_vec(),
    )
    .with_url("https://example.com/api")
    .with_header("Content-Type", "application/json; charset=utf-8")
    .with_header("Authorization", "Bearer super-secret")
    .with_header("Set-Cookie", "session=super-secret")
    .with_header("X-Trace", "trace-123")
    .with_timing(timing)
}

#[test]
fn pretty_json_response_snapshot() {
    let bytes = format_response_with_name(&json_response(), ResponseFormat::Pretty, Some("login"));
    let text = String::from_utf8(bytes).expect("pretty output is UTF-8");
    assert!(!text.contains("super-secret"));
    insta::assert_snapshot!(text);
}

#[test]
fn raw_body_snapshot() {
    let bytes = format_response(&json_response(), ResponseFormat::Raw);
    insta::assert_snapshot!(String::from_utf8(bytes).expect("raw output is UTF-8"));
}

#[test]
fn structured_json_snapshot() {
    let bytes = format_response(&json_response(), ResponseFormat::Json);
    let text = String::from_utf8(bytes).expect("JSON output is UTF-8");
    assert!(!text.contains("super-secret"));
    insta::assert_snapshot!(text);
}

#[test]
fn httpresp_binary_snapshot() {
    let response = RawResponse::new(
        200,
        "OK",
        "HTTP/1.1",
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13].to_vec(),
    )
    .with_header("Content-Type", "image/png")
    .with_header("Cookie", "session=super-secret")
    .with_truncated(true);
    let text = format_httpresp(&response, Some("avatar"));
    assert!(!text.contains("super-secret"));
    insta::assert_snapshot!(text);
}

#[test]
fn truncated_raw_body_has_notice() {
    let response =
        RawResponse::new(200, "OK", "HTTP/1.1", b"partial".to_vec()).with_truncated(true);
    let text = String::from_utf8(format_response(&response, ResponseFormat::Raw))
        .expect("raw output is UTF-8");
    assert_eq!(text, "partial\n[body truncated]\n");
}
