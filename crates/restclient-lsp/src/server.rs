//! LSP backend implementing the M5 protocol surface.
//!
//! stdout is reserved for the LSP message stream. All diagnostics use
//! `tracing`, which is configured to write to stderr in [`crate::init_logging`].

use std::sync::Arc;

use restclient_http::{RequestPreparer, ReqwestTransport, SharedTransport};
use restclient_syntax::parse_document;
use tower_lsp_server::{
    jsonrpc::Result,
    ls_types::{
        CodeLens, CodeLensParams, DidChangeConfigurationParams, DidChangeTextDocumentParams,
        DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentSymbolParams,
        DocumentSymbolResponse, FoldingRange, FoldingRangeParams, InitializeParams,
        InitializeResult, ServerInfo,
    },
    Client, LanguageServer,
};

use crate::{
    base_capabilities, document_symbols, folding_ranges, has_settings, request_code_lenses,
    resolver_for, settings_from_value, spawn_refresh, supports_configuration, workspace_root,
    Diagnostics, DocumentSnapshot, DocumentStore, ExecutionService, SettingsStore,
    DEFAULT_MAX_RECORDS,
};

/// The language server backend.
#[derive(Debug)]
pub struct Backend {
    documents: Arc<DocumentStore>,
    diagnostics: Diagnostics,
    client: Client,
    settings: SettingsStore,
    execution: ExecutionService,
}

impl Backend {
    /// Creates a backend bound to the given protocol client with the native transport.
    #[must_use]
    pub fn new(client: Client) -> Self {
        Self::with_transport(client, Arc::new(ReqwestTransport::new()))
    }

    /// Creates a backend with an injected transport for transcript tests.
    #[must_use]
    pub fn with_transport(client: Client, transport: SharedTransport) -> Self {
        let documents = Arc::new(DocumentStore::new());
        let diagnostics = Diagnostics::spawn(client.clone(), Arc::clone(&documents));
        Self {
            documents,
            diagnostics,
            client,
            settings: SettingsStore::new(),
            execution: ExecutionService::new(transport, DEFAULT_MAX_RECORDS),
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

    /// Returns the execution service used by command handlers.
    #[must_use]
    pub fn execution(&self) -> &ExecutionService {
        &self.execution
    }

    /// Builds a preparer for one document snapshot with current settings.
    #[must_use]
    pub async fn preparer_for(&self, snapshot: &DocumentSnapshot) -> RequestPreparer {
        let settings = self.settings.settings().await;
        let root = self.settings.workspace_root().await;
        let document = parse_document(snapshot.text());
        let resolver = resolver_for(&document, &settings, root.as_deref());
        RequestPreparer::new(root.unwrap_or_default(), resolver)
            .with_options(settings.send_options())
    }
}

#[allow(clippy::unused_async_trait_impl)] // LanguageServer requires async methods even when trivial
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        tracing::info!("initializing restclient-lsp");
        self.settings
            .set_workspace_root(workspace_root(&params))
            .await;
        let supports_configuration = supports_configuration(&params);
        self.settings
            .set_configuration_supported(supports_configuration)
            .await;
        if supports_configuration {
            spawn_refresh(self.client.clone(), self.settings.clone());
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

    async fn did_change_configuration(&self, params: DidChangeConfigurationParams) {
        if has_settings(&params.settings) {
            match settings_from_value(&params.settings) {
                Ok(settings) => {
                    let store = self.settings.clone();
                    tokio::spawn(async move { store.replace(settings).await });
                }
                Err(error) => tracing::warn!("ignoring invalid restclient settings: {error}"),
            }
        } else if self.settings.supports_configuration().await {
            spawn_refresh(self.client.clone(), self.settings.clone());
        }
    }

    async fn code_lens(&self, params: CodeLensParams) -> Result<Option<Vec<CodeLens>>> {
        let Some(snapshot) = self.documents.snapshot(&params.text_document.uri) else {
            return Ok(None);
        };
        let uri = params.text_document.uri.to_string();
        Ok(Some(request_code_lenses(&snapshot, &uri)))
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
