//! LSP backend implementing the M5 protocol surface.
//!
//! stdout is reserved for the LSP message stream. All diagnostics use
//! `tracing`, which is configured to write to stderr in [`crate::init_logging`].

use tower_lsp_server::{
    jsonrpc::Result,
    ls_types::{InitializeParams, InitializeResult, ServerInfo},
    Client, LanguageServer,
};

use crate::base_capabilities;

/// The language server backend.
#[derive(Debug)]
pub struct Backend {
    #[allow(dead_code)] // client notifications are added by M5-T4
    client: Client,
}

impl Backend {
    /// Creates a backend bound to the given protocol client.
    #[must_use]
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

#[allow(clippy::unused_async_trait_impl)] // LanguageServer requires async methods even when trivial
impl LanguageServer for Backend {
    async fn initialize(&self, _params: InitializeParams) -> Result<InitializeResult> {
        tracing::info!("initializing restclient-lsp");
        Ok(InitializeResult {
            capabilities: base_capabilities(),
            server_info: Some(ServerInfo {
                name: "restclient-lsp".to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            offset_encoding: None,
        })
    }

    async fn shutdown(&self) -> Result<()> {
        tracing::info!("shutting down restclient-lsp");
        Ok(())
    }
}
