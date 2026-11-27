//! Snapshot tests for deterministic copy-as-cURL output.

use restclient_http::{to_curl, PreparedRequest};

#[test]
fn get_request_snapshot() {
    let request = PreparedRequest::new(
        "GET",
        "https://user:password@example.com/api?token=abc123&q=hello%20world",
    )
    .with_header("Authorization", "Bearer secret-token")
    .with_header("X-Trace", "trace-123");
    let command = to_curl(&request);
    assert!(!command.contains("password"));
    assert!(!command.contains("abc123"));
    assert!(!command.contains("secret-token"));
    insta::assert_snapshot!(command);
}

#[test]
fn json_post_request_snapshot() {
    let request = PreparedRequest::new("POST", "https://example.com/api")
        .with_header("Content-Type", "application/json")
        .with_header("Cookie", "session=secret-cookie")
        .with_body(br#"{"name":"widget","token":"secret-value"}"#.to_vec());
    let command = to_curl(&request);
    assert!(!command.contains("secret-value"));
    assert!(!command.contains("secret-cookie"));
    assert_eq!(command, to_curl(&request));
    insta::assert_snapshot!(command);
}

#[test]
fn form_and_binary_request_snapshots() {
    let form = PreparedRequest::new("POST", "https://example.com/form")
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body(b"name=hello%20world&token=secret-value".to_vec());
    let command = to_curl(&form);
    assert!(!command.contains("secret-value"));
    insta::assert_snapshot!(command);

    let binary = PreparedRequest::new("POST", "https://example.com/binary")
        .with_header("Content-Type", "application/octet-stream")
        .with_body([0x00, 0xff, b'A', b'\''].to_vec());
    let command = to_curl(&binary);
    assert!(command.contains("$'"));
    insta::assert_snapshot!(command);
}
