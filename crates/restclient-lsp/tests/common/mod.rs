#![allow(
    dead_code,
    unreachable_pub,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used
)]

//! Minimal LSP JSON-RPC framing for in-process transcript tests.
//!
//! tower-lsp-server keeps its `LanguageServerCodec` private, so these helpers
//! frame `Content-Length` messages over a tokio duplex stream by hand.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use restclient_http::{
    PreparedRequest, RawResponse, SendError, SendOptions, SharedTransport, Transport,
};
use restclient_lsp::{Backend, ExecutionService, ResponsePresenter, SettingsStore};
use serde_json::{json, Value};
use tokio::{
    io::{split, AsyncReadExt, AsyncWriteExt, DuplexStream},
    task::JoinHandle,
    time::timeout,
};
use tokio_util::sync::CancellationToken;
use tower_lsp_server::{LspService, Server};

/// Drives one real LSP server over an in-memory stdio-like transport.
pub struct Transcript {
    client_read: tokio::io::ReadHalf<DuplexStream>,
    client_write: tokio::io::WriteHalf<DuplexStream>,
    task: JoinHandle<()>,
    settings: SettingsStore,
    execution: ExecutionService,
}

impl Transcript {
    /// Starts a server with the production `Backend`.
    #[must_use]
    pub fn start() -> Self {
        Self::start_inner(None, None)
    }

    /// Starts a server with an injected transport; no network is used.
    #[must_use]
    pub fn start_with_transport(transport: SharedTransport) -> Self {
        Self::start_inner(Some(transport), None)
    }

    /// Starts a server with injected transport and presentation strategies.
    #[must_use]
    pub fn start_with_services(
        transport: SharedTransport,
        presenter: Arc<dyn ResponsePresenter>,
    ) -> Self {
        Self::start_inner(Some(transport), Some(presenter))
    }

    fn start_inner(
        transport: Option<SharedTransport>,
        presenter: Option<Arc<dyn ResponsePresenter>>,
    ) -> Self {
        let (client_io, server_io) = tokio::io::duplex(64 * 1024);
        let (server_read, server_write) = split(server_io);
        let (client_read, client_write) = split(client_io);
        let (settings_tx, settings_rx) = std::sync::mpsc::sync_channel(1);
        let (execution_tx, execution_rx) = std::sync::mpsc::sync_channel(1);
        let (service, socket) = LspService::new(move |client| {
            let backend = match (transport, presenter) {
                (Some(transport), Some(presenter)) => {
                    Backend::with_services(client, transport, Some(presenter))
                }
                (Some(transport), None) => Backend::with_transport(client, transport),
                (None, _) => Backend::new(client),
            };
            settings_tx
                .send(backend.settings().clone())
                .expect("publish settings store");
            execution_tx
                .send(backend.execution().clone())
                .expect("publish execution service");
            backend
        });
        let settings = settings_rx.recv().expect("receive settings store");
        let execution = execution_rx.recv().expect("receive execution service");
        let server = Server::new(server_read, server_write, socket);
        let task = tokio::spawn(async move { server.serve(service).await });
        Self {
            client_read,
            client_write,
            task,
            settings,
            execution,
        }
    }

    /// Returns the server's live settings store for assertions.
    #[must_use]
    pub const fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    /// Returns the server's live execution service for assertions.
    #[must_use]
    pub const fn execution(&self) -> &ExecutionService {
        &self.execution
    }

    /// Performs the initialize/initialized handshake and returns its response.
    pub async fn handshake(&mut self) -> Value {
        self.handshake_with_capabilities(json!({})).await
    }

    /// Handshake with explicit client capabilities and a workspace root.
    pub async fn handshake_with_capabilities(&mut self, capabilities: Value) -> Value {
        self.request(
            1,
            "initialize",
            json!({
                "processId": null,
                "rootUri": "file:///workspace",
                "capabilities": capabilities,
                "trace": "off"
            }),
        )
        .await;
        let response = self.recv().await;
        self.notify("initialized", json!({})).await;
        response
    }

    /// Reads framed messages until the matching response arrives, ignoring
    /// interleaved notifications and answering server-to-client requests.
    pub async fn recv_response(&mut self, expected_id: u64) -> Value {
        self.recv_response_with_events(expected_id).await.0
    }

    /// Like [`Self::recv_response`], but also returns every read message.
    pub async fn recv_response_with_events(&mut self, expected_id: u64) -> (Value, Vec<Value>) {
        let events = self
            .recv_until(|message| {
                message["method"].is_null() && message["id"].as_u64() == Some(expected_id)
            })
            .await;
        let response = events.last().expect("matching response").clone();
        (response, events)
    }

    /// Reads framed messages until `done` matches, answering progress and
    /// document requests so the server can continue. Returns all messages.
    pub async fn recv_until<F>(&mut self, mut done: F) -> Vec<Value>
    where
        F: FnMut(&Value) -> bool,
    {
        let mut events = Vec::new();
        loop {
            let message = self.recv().await;
            match message["method"].as_str() {
                Some("window/workDoneProgress/create") => {
                    self.respond(message["id"].clone(), Value::Null).await;
                }
                Some("window/showDocument") => {
                    self.respond(message["id"].clone(), json!({"success": true}))
                        .await;
                }
                _ => {}
            }
            let matched = done(&message);
            events.push(message);
            if matched {
                return events;
            }
        }
    }

    /// Sends a successful response to a server-to-client request.
    pub async fn respond(&mut self, id: Value, result: Value) {
        self.send(json!({"jsonrpc": "2.0", "id": id, "result": result}))
            .await;
    }

    /// Sends a JSON-RPC notification.
    pub async fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}))
            .await;
    }

    /// Sends a JSON-RPC request with the given id.
    pub async fn request(&mut self, id: u64, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
    }

    /// Sends an intentionally malformed JSON-RPC body for tolerance tests.
    pub async fn send_raw_body(&mut self, body: &str) {
        let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        self.client_write
            .write_all(frame.as_bytes())
            .await
            .expect("write malformed LSP frame");
        self.client_write.flush().await.expect("flush LSP frame");
    }

    /// Sends a raw JSON-RPC message.
    pub async fn send(&mut self, message: Value) {
        let body = serde_json::to_string(&message).expect("test message is serializable");
        let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        self.client_write
            .write_all(frame.as_bytes())
            .await
            .expect("write framed LSP message");
        self.client_write.flush().await.expect("flush LSP message");
    }

    /// Reads one framed JSON-RPC message from the server.
    pub async fn recv(&mut self) -> Value {
        let mut headers = Vec::new();
        loop {
            let mut byte = [0_u8; 1];
            timeout(
                Duration::from_secs(5),
                self.client_read.read_exact(&mut byte),
            )
            .await
            .expect("server sends a framed message")
            .expect("read LSP header byte");
            headers.push(byte[0]);
            if headers.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let headers = String::from_utf8(headers).expect("LSP headers are ASCII");
        let length = headers
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .expect("Content-Length header")
            .trim()
            .parse::<usize>()
            .expect("numeric Content-Length");
        let mut body = vec![0_u8; length];
        self.client_read
            .read_exact(&mut body)
            .await
            .expect("read LSP body");
        serde_json::from_slice(&body).expect("server body is JSON")
    }

    /// Closes the client side and waits for the server task to exit.
    pub async fn finish(self) {
        drop(self.client_read);
        drop(self.client_write);
        timeout(Duration::from_secs(5), self.task)
            .await
            .expect("server exits after EOF")
            .expect("server task does not panic");
    }
}

/// A transport that waits indefinitely until its cancellation token fires.
pub struct SlowTransport;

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
