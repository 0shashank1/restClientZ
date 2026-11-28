#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Execution service tests with scripted transports; no network access.

use std::{path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use restclient_core::{EnvironmentSet, Resolver};
use restclient_http::{
    MockTransport, PreparedRequest, RawResponse, SendError, SendErrorKind, SendOptions, Transport,
};
use restclient_lsp::{ExecutionError, ExecutionService};
use restclient_syntax::{parse_document, Item, RequestBlock};
use tokio_util::sync::CancellationToken;

fn request_block(source: &str) -> RequestBlock {
    let document = parse_document(source);
    document
        .items
        .into_iter()
        .find_map(|item| match item {
            Item::Request(block) => Some(*block),
            _ => None,
        })
        .expect("fixture contains a request")
}

fn service(
    transport: Arc<dyn Transport>,
    max_records: usize,
    source: &str,
) -> (ExecutionService, Arc<restclient_http::RequestPreparer>) {
    let document = parse_document(source);
    let preparer = restclient_http::RequestPreparer::new(
        PathBuf::from("/workspace"),
        Resolver::from_document(&document, EnvironmentSet::new()),
    );
    (
        ExecutionService::new(transport, max_records),
        Arc::new(preparer),
    )
}

fn response(status: u16) -> RawResponse {
    RawResponse::new(status, "OK", "HTTP/1.1", "hello")
}

#[tokio::test]
async fn success_interpolates_and_records_without_leaking_values() {
    let transport = MockTransport::new();
    transport.push_response(response(200).with_header("Set-Cookie", "token=top-secret"));
    let (service, preparer) = service(
        Arc::new(transport),
        5,
        "@host = https://example.test\n@token = top-secret\n\nGET {{host}}/health HTTP/1.1\nAuthorization: Bearer {{token}}\n",
    );
    let block = request_block(
        "@host = https://example.test\n@token = top-secret\n\nGET {{host}}/health HTTP/1.1\nAuthorization: Bearer {{token}}\n",
    );

    let record = service
        .send("req-1", preparer.as_ref(), &block)
        .await
        .expect("send succeeds");
    assert_eq!(record.id, "req-1");
    assert_eq!(record.response.status, 200);
    assert_eq!(record.request.url, "https://example.test/health");
    let authorization = record
        .request
        .headers
        .iter()
        .find(|header| header.is("authorization"))
        .expect("authorization header");
    assert_eq!(authorization.value, "Bearer top-secret");

    assert_eq!(
        service.last_record().map(|record| record.id),
        Some("req-1".to_owned())
    );
    assert_eq!(service.record("req-1"), Some(record.clone()));
    assert!(!service.is_running("req-1"));

    let debug = format!("{record:?}");
    assert!(!debug.contains("top-secret"));
    assert!(!debug.contains("https://example.test/health"));
}

#[tokio::test]
async fn prepare_failure_is_typed_and_value_free() {
    let (service, preparer) = service(
        Arc::new(MockTransport::new()),
        5,
        "GET {{missing}} HTTP/1.1\n",
    );
    let block = request_block("GET {{missing}} HTTP/1.1\n");

    let error = service
        .send("req-2", preparer.as_ref(), &block)
        .await
        .expect_err("missing variable blocks preparation");
    assert_eq!(error, ExecutionError::Prepare { code: "resolve" });
    assert_eq!(error.to_string(), "request could not be prepared: resolve");
    assert!(service.last_record().is_none());
    assert!(!service.is_running("req-2"));
}

#[tokio::test]
async fn transport_failure_keeps_only_the_stable_kind() {
    let transport = MockTransport::new();
    transport.push_error(SendError::Io {
        message: "secret-host.example/token".to_owned(),
    });
    let (service, preparer) = service(
        Arc::new(transport),
        5,
        "GET https://example.test HTTP/1.1\n",
    );
    let block = request_block("GET https://example.test HTTP/1.1\n");

    let error = service
        .send("req-3", preparer.as_ref(), &block)
        .await
        .expect_err("scripted transport error");
    assert_eq!(
        error,
        ExecutionError::Send {
            kind: SendErrorKind::Io
        }
    );
    assert!(!error.to_string().contains("secret-host.example"));
}

#[derive(Debug)]
struct SlowTransport;

#[async_trait]
impl Transport for SlowTransport {
    async fn send(
        &self,
        _request: &PreparedRequest,
        _options: &SendOptions,
        cancel: CancellationToken,
    ) -> Result<RawResponse, SendError> {
        loop {
            tokio::select! {
                () = cancel.cancelled() => return Err(SendError::Cancelled),
                () = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        }
    }
}

async fn wait_until_running(service: &ExecutionService, id: &str) {
    for _ in 0..100 {
        if service.is_running(id) {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("send did not register as running");
}

#[tokio::test]
async fn cancel_ends_an_in_flight_send() {
    let (service, preparer) = service(
        Arc::new(SlowTransport),
        5,
        "GET https://example.test HTTP/1.1\n",
    );
    let block = request_block("GET https://example.test HTTP/1.1\n");
    let spawned = {
        let service = service.clone();
        let preparer = Arc::clone(&preparer);
        tokio::spawn(async move { service.send("slow", preparer.as_ref(), &block).await })
    };
    wait_until_running(&service, "slow").await;

    assert_eq!(service.cancel("slow"), Ok(()));
    let error = spawned
        .await
        .expect("task joins")
        .expect_err("cancelled send");
    assert_eq!(
        error,
        ExecutionError::Send {
            kind: SendErrorKind::Cancelled
        }
    );
    assert!(!service.is_running("slow"));
    assert_eq!(
        service.cancel("slow"),
        Err(ExecutionError::NotRunning {
            id: "slow".to_owned()
        })
    );
}

#[tokio::test]
async fn duplicate_ids_are_rejected_while_a_send_is_running() {
    let (service, preparer) = service(
        Arc::new(SlowTransport),
        5,
        "GET https://example.test HTTP/1.1\n",
    );
    let block = request_block("GET https://example.test HTTP/1.1\n");
    let spawned = {
        let service = service.clone();
        let preparer = Arc::clone(&preparer);
        let block = block.clone();
        tokio::spawn(async move { service.send("slow", preparer.as_ref(), &block).await })
    };
    wait_until_running(&service, "slow").await;

    let error = service
        .send("slow", preparer.as_ref(), &block)
        .await
        .expect_err("duplicate id is rejected");
    assert_eq!(
        error,
        ExecutionError::AlreadyRunning {
            id: "slow".to_owned()
        }
    );

    assert_eq!(service.cancel("slow"), Ok(()));
    let _ = spawned.await;
}

#[tokio::test]
async fn cached_records_are_bounded() {
    let transport = MockTransport::new();
    for status in [200, 201, 202] {
        transport.push_response(response(status));
    }
    let (service, preparer) = service(
        Arc::new(transport),
        2,
        "GET https://example.test HTTP/1.1\n",
    );
    let block = request_block("GET https://example.test HTTP/1.1\n");

    for id in ["a", "b", "c"] {
        service
            .send(id, preparer.as_ref(), &block)
            .await
            .expect("send succeeds");
    }

    let ids = service
        .records()
        .into_iter()
        .map(|record| record.id)
        .collect::<Vec<_>>();
    assert_eq!(ids, ["b", "c"]);
    assert_eq!(service.record("a"), None);
    service.clear_records();
    assert_eq!(service.records(), Vec::new());
}
