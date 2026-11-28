//! Integration tests for the real reqwest transport against a local HTTP server.

use std::{io::Write, path::PathBuf, sync::Arc, time::Duration};

use flate2::{write::GzEncoder, Compression};
use restclient_core::{EnvironmentSet, Resolver};
use restclient_http::{
    CookieJar, PreparedRequest, ProxyConfig, RawResponse, RequestPreparer, SendErrorKind,
    SendOptions, Transport,
};
use restclient_syntax::parse_document;
use tokio_util::sync::CancellationToken;
use wiremock::{
    matchers::{body_string, header, header_regex, method, path},
    Mock, MockServer, ResponseTemplate,
};

fn request(server: &MockServer, method: &str, route: &str) -> PreparedRequest {
    PreparedRequest::new(method, format!("{}{}", server.uri(), route))
}

async fn send(
    transport: &restclient_http::ReqwestTransport,
    request: &PreparedRequest,
    options: &SendOptions,
) -> Result<RawResponse, restclient_http::SendError> {
    transport
        .send(request, options, CancellationToken::new())
        .await
}

#[tokio::test]
#[allow(clippy::expect_used)] // test fixtures must succeed or fail loudly
async fn captures_status_headers_and_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/status"))
        .respond_with(
            ResponseTemplate::new(201)
                .insert_header("x-test", "yes")
                .set_body_string("hello world"),
        )
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let response = send(
        &transport,
        &request(&server, "GET", "/status"),
        &SendOptions::default(),
    )
    .await
    .expect("response");
    assert_eq!(response.status, 201);
    assert_eq!(response.status_text, "Created");
    assert!(response.version.starts_with("HTTP/"));
    assert_eq!(response.header("x-test"), Some("yes"));
    assert_eq!(response.body_text(), "hello world");
    assert_eq!(response.body_len(), 11);
    assert!(response.is_success());
    assert!(!response.truncated);
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn graphql_request_is_sent_as_json() {
    let server = MockServer::start().await;
    let body = r#"{"query":"query { me { id } }","variables":{"id":1}}"#;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .and(header("content-type", "application/json"))
        .and(body_string(body))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;

    let source = format!(
        "POST {}/graphql\nX-Request-Type: GraphQL\n\n{}",
        server.uri(),
        body
    );
    let document = parse_document(&source);
    let preparer = RequestPreparer::new(
        PathBuf::from("/workspace"),
        Resolver::from_document(&document, EnvironmentSet::new()),
    );
    let ready = preparer
        .prepare(document.requests().next().expect("request"))
        .expect("prepare GraphQL");
    assert_eq!(ready.request.body_text(), body);
    let transport = restclient_http::ReqwestTransport::new();
    let response = send(&transport, &ready.request, &ready.options)
        .await
        .expect("response");
    assert_eq!(response.body_text(), "ok");
    server.verify().await;
}

#[tokio::test]
#[allow(clippy::expect_used, clippy::panic)]
async fn digest_challenge_is_retried_without_leaking_password() {
    let server = MockServer::start().await;
    let challenge =
        "Digest realm=\"testrealm@host\", nonce=\"abc123\", qop=\"auth\", algorithm=MD5";
    Mock::given(method("GET"))
        .and(path("/digest"))
        .respond_with(
            ResponseTemplate::new(401)
                .insert_header("WWW-Authenticate", challenge)
                .set_body_string("unauthorized"),
        )
        .with_priority(2)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/digest"))
        .and(header_regex(
            "authorization",
            r#"^Digest .*username=\"Mufasa\".*response=\"[0-9a-f]{32}\".*"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string("authorized"))
        .with_priority(1)
        .expect(1)
        .mount(&server)
        .await;

    let source = format!(
        "GET {}/digest\nAuthorization: Digest Mufasa:Circle Of Life\n",
        server.uri()
    );
    let document = parse_document(&source);
    let preparer = RequestPreparer::new(
        PathBuf::from("/workspace"),
        Resolver::from_document(&document, EnvironmentSet::new()),
    );
    let ready = preparer
        .prepare(document.requests().next().expect("request"))
        .expect("prepare digest");
    assert_eq!(ready.request.header("authorization"), None);
    assert!(!format!("{:?}", ready.request).contains("Circle Of Life"));

    let transport = restclient_http::ReqwestTransport::new();
    let response = send(&transport, &ready.request, &ready.options)
        .await
        .expect("response");
    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "authorized");

    let received = server.received_requests().await.expect("received requests");
    assert_eq!(received.len(), 2);
    let serialized = format!("{received:?}");
    assert!(!serialized.contains("Circle Of Life"));
    server.verify().await;
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn sends_request_headers_and_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/echo"))
        .and(header("x-client", "rest-client"))
        .and(wiremock::matchers::body_string("payload"))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let request = request(&server, "POST", "/echo")
        .with_header("X-Client", "rest-client")
        .with_body(b"payload".to_vec());
    let response = send(&transport, &request, &SendOptions::default())
        .await
        .expect("response");
    assert_eq!(response.body_text(), "ok");
    server.verify().await;
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn decompresses_gzip_bodies() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(b"compressed payload")
        .expect("compress body");
    let compressed = encoder.finish().expect("finish compression");

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gzip"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-encoding", "gzip")
                .set_body_bytes(compressed),
        )
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let response = send(
        &transport,
        &request(&server, "GET", "/gzip"),
        &SendOptions::default(),
    )
    .await
    .expect("response");
    assert_eq!(response.body_text(), "compressed payload");
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn follows_redirects_and_records_final_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/start"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/finish"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/finish"))
        .respond_with(ResponseTemplate::new(200).set_body_string("arrived"))
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let response = send(
        &transport,
        &request(&server, "GET", "/start"),
        &SendOptions::default(),
    )
    .await
    .expect("response");
    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "arrived");
    assert!(response.url.ends_with("/finish"));
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn no_redirect_policy_returns_the_redirect() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/redirect"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/elsewhere"))
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let options = SendOptions::default().with_follow_redirects(false);
    let response = send(&transport, &request(&server, "GET", "/redirect"), &options)
        .await
        .expect("response");
    assert_eq!(response.status, 302);
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn total_timeout_is_typed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/slow"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(600))
                .set_body_string("late"),
        )
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let options = SendOptions::default().with_timeout(Duration::from_millis(100));
    let error = send(&transport, &request(&server, "GET", "/slow"), &options)
        .await
        .expect_err("timeout");
    assert_eq!(error.kind(), SendErrorKind::Timeout);
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn cancellation_stops_an_in_flight_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/delayed"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(600))
                .set_body_string("late"),
        )
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let token = CancellationToken::new();
    let cancel = token.clone();
    let target = request(&server, "GET", "/delayed");
    let handle = tokio::spawn(async move {
        transport
            .send(&target, &SendOptions::default(), cancel)
            .await
    });

    tokio::time::sleep(Duration::from_millis(50)).await;
    token.cancel();
    let result = handle.await.expect("send task");
    assert_eq!(
        result.expect_err("cancelled").kind(),
        SendErrorKind::Cancelled
    );
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn large_bodies_are_truncated() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/large"))
        .respond_with(ResponseTemplate::new(200).set_body_string("x".repeat(1_000)))
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let options = SendOptions::default().with_max_body_bytes(10);
    let response = send(&transport, &request(&server, "GET", "/large"), &options)
        .await
        .expect("response");
    assert!(response.truncated);
    assert_eq!(response.body_len(), 10);
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn cookies_are_stored_and_replayed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/set"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("set-cookie", "session=abc; Path=/")
                .set_body_string("set"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/get"))
        .and(header("cookie", "session=abc"))
        .respond_with(ResponseTemplate::new(200).set_body_string("read"))
        .expect(1)
        .mount(&server)
        .await;

    let jar = Arc::new(std::sync::Mutex::new(CookieJar::new()));
    let transport = restclient_http::ReqwestTransport::with_cookie_jar(Arc::clone(&jar));
    send(
        &transport,
        &request(&server, "GET", "/set"),
        &SendOptions::default(),
    )
    .await
    .expect("set-cookie response");
    assert_eq!(jar.lock().expect("jar").len(), 1);

    let response = send(
        &transport,
        &request(&server, "GET", "/get"),
        &SendOptions::default(),
    )
    .await
    .expect("cookie echoed response");
    assert_eq!(response.body_text(), "read");
    server.verify().await;
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn invalid_urls_and_methods_are_typed() {
    let transport = restclient_http::ReqwestTransport::new();
    let error = send(
        &transport,
        &PreparedRequest::new("GET", "ftp://example.com/file"),
        &SendOptions::default(),
    )
    .await
    .expect_err("invalid scheme");
    assert_eq!(error.kind(), SendErrorKind::InvalidUrl);

    let server = MockServer::start().await;
    let error = send(
        &transport,
        &request(&server, "BAD METHOD", "/"),
        &SendOptions::default(),
    )
    .await
    .expect_err("invalid method");
    assert_eq!(error.kind(), SendErrorKind::InvalidHeader);
}

#[tokio::test]
#[allow(clippy::expect_used)]
async fn excluded_hosts_bypass_an_unreachable_proxy() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/direct"))
        .respond_with(ResponseTemplate::new(200).set_body_string("direct"))
        .mount(&server)
        .await;

    let transport = restclient_http::ReqwestTransport::new();
    let options = SendOptions::default().with_proxy(Some(ProxyConfig::All {
        url: "http://127.0.0.1:1".to_owned(),
        exclude_hosts: vec!["127.0.0.1".to_owned()],
    }));
    let response = send(&transport, &request(&server, "GET", "/direct"), &options)
        .await
        .expect("direct response");
    assert_eq!(response.body_text(), "direct");
}
