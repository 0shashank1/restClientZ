//! LSP backend implementing the M5 protocol surface.
//!
//! stdout is reserved for the LSP message stream. All diagnostics use
//! `tracing`, which is configured to write to stderr in [`crate::init_logging`].

use std::sync::Arc;

use tower_lsp_server::{
    jsonrpc::Result,
    ls_types::{
        DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
        DocumentSymbolParams, DocumentSymbolResponse, FoldingRange, FoldingRangeParams,
        InitializeParams, InitializeResult, ServerInfo,
    },
    Client, LanguageServer,
};

use crate::{
    base_capabilities, document_symbols, fetch_settings, folding_ranges, supports_configuration,
    workspace_root, Diagnostics, DocumentStore, SettingsStore,
};

/// The language server backend.
#[derive(Debug)]
pub struct Backend {
    documents: Arc<DocumentStore>,
    diagnostics: Diagnostics,
    client: Client,
    settings: SettingsStore,
}

impl Backend {
    /// Creates a backend bound to the given protocol client.
    #[must_use]
    pub fn new(client: Client) -> Self {
        let documents = Arc::new(DocumentStore::new());
        let diagnostics = Diagnostics::spawn(client.clone(), Arc::clone(&documents));
        Self {
            documents,
            diagnostics,
            client,
            settings: SettingsStore::new(),
        }
    }

    /// Returns the shared document store used by diagnostics and features.
    #[must_use]
    pub fn documents(&self) -> &Arc<DocumentStore> {
        &self.documents
    }

    /// Returns the shared settings store used by execution features.
    #[must_use]
    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }
}

#[allow(clippy::unused_async_trait_impl)] // LanguageServer requires async methods even when trivial
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        tracing::info!("initializing restclient-lsp");
        self.settings
            .set_workspace_root(workspace_root(&params))
            .await;
        if supports_configuration(&params) {
            let client = self.client.clone();
            let settings = self.settings.clone();
            tokio::spawn(async move {
                match fetch_settings(&client).await {
                    Ok(loaded) => settings.replace(loaded).await,
                    Err(error) => tracing::warn!(
                        "could not load restclient settings; using defaults: {error}"
                    ),
                }
            });
        }
        Ok(InitializeResult {
            capabilities: base_capabilities(),
            server_info: Some(ServerInfo {
                name: "restclient-lsp".to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            offset_encoding: None,
        })
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let version = params.text_document.version;
        self.documents.open(&params);
        self.diagnostics.changed(uri, version);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let version = params.text_document.version;
        let _ = self.documents.change(&params);
        self.diagnostics.changed(uri, version);
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let _ = self.documents.close(&params);
        self.diagnostics.closed(uri);
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        let Some(snapshot) = self.documents.snapshot(&params.text_document.uri) else {
            return Ok(None);
        };
        Ok(Some(DocumentSymbolResponse::Nested(document_symbols(
            &snapshot,
        ))))
    }

    async fn folding_range(&self, params: FoldingRangeParams) -> Result<Option<Vec<FoldingRange>>> {
        let Some(snapshot) = self.documents.snapshot(&params.text_document.uri) else {
            return Ok(None);
        };
        Ok(Some(folding_ranges(&snapshot)))
    }

    async fn shutdown(&self) -> Result<()> {
        tracing::info!("shutting down restclient-lsp");
        Ok(())
    }
}
