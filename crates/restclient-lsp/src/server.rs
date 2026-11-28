//! LSP backend implementing the M5 protocol surface.
//!
//! stdout is reserved for the LSP message stream. All diagnostics use
//! `tracing`, which is configured to write to stderr in [`crate::init_logging`].

use std::{str::FromStr, sync::Arc};

use restclient_http::{to_curl, RequestPreparer, ReqwestTransport, SharedTransport};
use restclient_syntax::{parse_document, RequestBlock};
use serde_json::{json, Value};
use tower_lsp_server::{
    jsonrpc::{Error, Result},
    ls_types::{
        CodeLens, CodeLensParams, DidChangeConfigurationParams, DidChangeTextDocumentParams,
        DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentSymbolParams,
        DocumentSymbolResponse, ExecuteCommandParams, FoldingRange, FoldingRangeParams,
        InitializeParams, InitializeResult, ServerInfo, Uri,
    },
    Client, LanguageServer,
};

use crate::{
    base_capabilities, commands::request_id, dispatch::select_request, document_symbols,
    folding_ranges, has_settings, parse_command, request_code_lenses, resolver_for,
    settings_from_value, spawn_refresh, supports_configuration, workspace_root, CommandRequest,
    Diagnostics, DocumentSnapshot, DocumentStore, ExecutionError, ExecutionService, SettingsStore,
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

    /// Spawns one send so the protocol loop never waits on network I/O.
    async fn spawn_send(&self, snapshot: &DocumentSnapshot, id: String, block: RequestBlock) {
        let preparer = self.preparer_for(snapshot).await;
        let service = self.execution.clone();
        tokio::spawn(async move {
            if let Err(error) = service.send(&id, &preparer, &block).await {
                tracing::warn!("request execution failed: {error}");
            }
        });
    }

    /// Returns the open snapshot for a command argument.
    fn open_snapshot(&self, uri: &str) -> Result<DocumentSnapshot> {
        let document_uri =
            Uri::from_str(uri).map_err(|_| Error::invalid_params("uri must be a valid URI"))?;
        self.documents
            .snapshot(&document_uri)
            .ok_or_else(|| Error::invalid_params("document is not open"))
    }
}

/// Maps a value-free execution failure to a fixed JSON-RPC error.
fn execution_error(error: &ExecutionError) -> Error {
    match error {
        ExecutionError::Prepare { .. } => Error::invalid_params("request could not be prepared"),
        ExecutionError::Send { .. } => Error::internal_error(),
        ExecutionError::AlreadyRunning { .. } => {
            Error::invalid_params("request is already running")
        }
        ExecutionError::NotRunning { .. } => Error::invalid_params("request is not running"),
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

    async fn execute_command(&self, params: ExecuteCommandParams) -> Result<Option<Value>> {
        let command = parse_command(&params.command, &params.arguments)?;
        match command {
            CommandRequest::Send { uri, selector } => {
                let snapshot = self.open_snapshot(&uri)?;
                let (index, block) = select_request(&snapshot, selector)?;
                let id = request_id(&uri, index);
                if self.execution.is_running(&id) {
                    return Err(Error::invalid_params("request is already running"));
                }
                self.spawn_send(&snapshot, id.clone(), block).await;
                Ok(Some(json!({"id": id, "queued": 1})))
            }
            CommandRequest::SendAll { uri } => {
                let snapshot = self.open_snapshot(&uri)?;
                let blocks = parse_document(snapshot.text())
                    .requests()
                    .cloned()
                    .collect::<Vec<_>>();
                let mut queued = 0;
                for (index, block) in blocks.into_iter().enumerate() {
                    let id = request_id(&uri, index);
                    if self.execution.is_running(&id) {
                        continue;
                    }
                    self.spawn_send(&snapshot, id, block).await;
                    queued += 1;
                }
                Ok(Some(json!({"queued": queued})))
            }
            CommandRequest::Cancel { id } => {
                self.execution
                    .cancel(&id)
                    .map_err(|error| execution_error(&error))?;
                Ok(Some(json!({"id": id, "cancelled": true})))
            }
            CommandRequest::CopyAsCurl { uri, selector } => {
                let snapshot = self.open_snapshot(&uri)?;
                let (_, block) = select_request(&snapshot, selector)?;
                let preparer = self.preparer_for(&snapshot).await;
                let prepared_curl = preparer
                    .prepare(&block)
                    .map_err(|_| Error::invalid_params("request could not be prepared"))?;
                Ok(Some(Value::String(to_curl(&prepared_curl.request))))
            }
            CommandRequest::OpenLastResponse { uri, index } => {
                let id = request_id(&uri, index);
                let record = self.execution.record(&id);
                Ok(Some(json!({
                    "id": id,
                    "found": record.is_some(),
                    "status": record.map(|record| record.response.status),
                })))
            }
        }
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
