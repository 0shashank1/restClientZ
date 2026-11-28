//! LSP backend implementing the M5 protocol surface.
//!
//! stdout is reserved for the LSP message stream. All diagnostics use
//! `tracing`, which is configured to write to stderr in [`crate::init_logging`].

use std::{
    path::{Path, PathBuf},
    str::FromStr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

use restclient_http::{
    to_curl, CookieJar, RequestPreparer, ReqwestTransport, SendErrorKind, SharedTransport,
};
use restclient_syntax::{parse_document, RequestBlock};
use serde_json::{json, Value};
use tower_lsp_server::{
    jsonrpc::{Error, Result},
    ls_types::{
        CodeActionParams, CodeActionResponse, CodeLens, CodeLensParams, CompletionParams,
        CompletionResponse, DidChangeConfigurationParams, DidChangeTextDocumentParams,
        DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentSymbolParams,
        DocumentSymbolResponse, ExecuteCommandParams, FoldingRange, FoldingRangeParams,
        GotoDefinitionParams, GotoDefinitionResponse, Hover, HoverParams, InitializeParams,
        InitializeResult, Location, MessageType, PrepareRenameResponse, ProgressToken,
        ReferenceParams, RenameParams, ServerInfo, ShowDocumentParams, TextDocumentPositionParams,
        Uri, WorkspaceEdit,
    },
    Bounded, Cancellable, Client, LanguageServer, OngoingProgress,
};

use crate::{
    base_capabilities, code_actions_at,
    commands::request_id,
    definition_at,
    dispatch::{select_request, Selector},
    document_symbols, folding_ranges, has_settings, hover_at, is_valid_rename, parse_command,
    prepare_rename_at, references_at, rename_at, request_code_lenses, request_label, resolver_for,
    settings_from_value, spawn_refresh, static_completions, supports_configuration,
    supports_work_done_progress, workspace_root, CommandRequest, CompletionVariables, Diagnostics,
    DocumentPresenter, DocumentSnapshot, DocumentStore, ExecutionError, ExecutionRecord,
    ExecutionService, HistoryEntry, HistoryStore, Presentation, ResponsePresenter, SettingsStore,
    DEFAULT_MAX_RECORDS,
};

type ProgressHandle = OngoingProgress<Bounded, Cancellable>;

/// The language server backend.
#[derive(Debug)]
pub struct Backend {
    documents: Arc<DocumentStore>,
    diagnostics: Diagnostics,
    client: Client,
    settings: SettingsStore,
    execution: ExecutionService,
    presenter: Option<Arc<dyn ResponsePresenter>>,
    cookie_jar: Option<Arc<Mutex<CookieJar>>>,
    progress_supported: Arc<AtomicBool>,
}

impl Backend {
    /// Creates a backend bound to the given protocol client with the native transport.
    #[must_use]
    pub fn new(client: Client) -> Self {
        let cookie_jar = Arc::new(Mutex::new(CookieJar::new()));
        let transport = Arc::new(ReqwestTransport::with_cookie_jar(Arc::clone(&cookie_jar)));
        let mut backend = Self::with_services(client, transport, Some(Arc::new(DocumentPresenter)));
        backend.cookie_jar = Some(cookie_jar);
        backend
    }

    /// Creates a backend with an injected transport for transcript tests.
    #[must_use]
    pub fn with_transport(client: Client, transport: SharedTransport) -> Self {
        Self::with_services(client, transport, None)
    }

    /// Creates a backend with injected transport and presentation strategies.
    #[must_use]
    pub fn with_services(
        client: Client,
        transport: SharedTransport,
        presenter: Option<Arc<dyn ResponsePresenter>>,
    ) -> Self {
        let documents = Arc::new(DocumentStore::new());
        let diagnostics = Diagnostics::spawn(client.clone(), Arc::clone(&documents));
        Self {
            documents,
            diagnostics,
            client,
            settings: SettingsStore::new(),
            execution: ExecutionService::new(transport, DEFAULT_MAX_RECORDS),
            presenter,
            cookie_jar: None,
            progress_supported: Arc::new(AtomicBool::new(false)),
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

    /// Builds a history store from current settings, when recording is allowed.
    async fn history_store(&self, require_enabled: bool) -> Option<HistoryStore> {
        let settings = self.settings.settings().await;
        if require_enabled && !settings.history_enabled {
            return None;
        }
        let directory = if settings.response_dir.is_absolute() {
            settings.response_dir.clone()
        } else {
            self.settings
                .workspace_root()
                .await?
                .join(&settings.response_dir)
        };
        Some(HistoryStore::new(
            &directory,
            settings.max_responses,
            settings.allow_unredacted_history,
        ))
    }

    /// Spawns one send so the protocol loop never waits on network I/O.
    async fn spawn_send(&self, snapshot: &DocumentSnapshot, id: String, block: RequestBlock) {
        let label = request_label(snapshot, &block);
        let preparer = self.preparer_for(snapshot).await;
        let history = self.history_store(true).await;
        let service = self.execution.clone();
        let presenter = self.presenter.clone();
        let settings = self.settings.clone();
        let client = self.client.clone();
        let progress = self.progress_supported.load(Ordering::Relaxed);
        tokio::spawn(async move {
            let progress = begin_progress(&client, &id, progress).await;
            match service.send(&id, &preparer, &block).await {
                Ok(record) => {
                    if let Some(history) = history {
                        let snapshot = record.clone();
                        let recorded = tokio::task::spawn_blocking(move || {
                            record_history(&history, &snapshot)
                        })
                        .await;
                        if !matches!(recorded, Ok(true)) {
                            tracing::warn!("history recording failed");
                        }
                    }
                    if let Some(progress) = &progress {
                        progress
                            .report_with_message("response received", 50, None)
                            .await;
                    }
                    let path = present_record(presenter, settings, &client, &record, &label).await;
                    if let Some(progress) = progress {
                        progress.finish_with_message("done").await;
                    }
                    client
                        .show_message(
                            summary_type(&record),
                            summary_message(&record, path.as_deref()),
                        )
                        .await;
                }
                Err(ExecutionError::Send {
                    kind: SendErrorKind::Cancelled,
                }) => {
                    if let Some(progress) = progress {
                        progress.finish_with_message("cancelled").await;
                    }
                    client
                        .show_message(MessageType::INFO, "request cancelled")
                        .await;
                }
                Err(error) => {
                    if let Some(progress) = progress {
                        progress.finish_with_message("failed").await;
                    }
                    client
                        .show_message(MessageType::ERROR, "request failed")
                        .await;
                    tracing::warn!("request execution failed: {error}");
                }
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

/// Clears the native transport's shared cookie jar, if this backend owns one.
///
/// Injected transports have no native jar, so clearing is a fixed no-op for
/// them. A poisoned lock is ignored rather than surfaced as a value-bearing
/// error.
fn clear_cookie_jar(jar: Option<&Arc<Mutex<CookieJar>>>) -> bool {
    let Some(jar) = jar else {
        return true;
    };
    if let Ok(mut jar) = jar.lock() {
        jar.clear();
        true
    } else {
        false
    }
}

/// Starts client-side progress when the client advertised work-done support.
async fn begin_progress(client: &Client, id: &str, enabled: bool) -> Option<ProgressHandle> {
    if !enabled {
        return None;
    }
    let token = ProgressToken::String(id.to_owned());
    if client
        .create_work_done_progress(token.clone())
        .await
        .is_err()
    {
        tracing::warn!("client rejected window/workDoneProgress/create");
        return None;
    }
    Some(
        client
            .progress(token, "Sending REST request")
            .with_percentage(0)
            .with_cancel_button()
            .with_message("sending")
            .begin()
            .await,
    )
}

/// Selects the notice level from the numeric status only; no server text is echoed.
fn summary_type(record: &ExecutionRecord) -> MessageType {
    if record.response.status < 400 {
        MessageType::INFO
    } else {
        MessageType::WARNING
    }
}

/// Builds a value-free final summary; the response path is user-facing, not a secret.
fn summary_message(record: &ExecutionRecord, path: Option<&Path>) -> String {
    let summary = format!(
        "request completed: status {}, {}ms, {}B",
        record.response.status,
        record.response.timing.total.as_millis(),
        record.response.body.len()
    );
    match path {
        Some(path) => format!("{summary}; response: {}", path.display()),
        None => summary,
    }
}

/// Records one redacted history entry from a completed send.
fn record_history(store: &HistoryStore, record: &ExecutionRecord) -> bool {
    let request_headers = record
        .request
        .headers
        .iter()
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect::<Vec<_>>();
    let headers = record
        .response
        .headers
        .iter()
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect::<Vec<_>>();
    store
        .record(HistoryEntry {
            name: record.name.as_deref(),
            method: &record.request.method,
            url: &record.request.url,
            status: record.response.status,
            duration_ms: u64::try_from(
                record
                    .response
                    .timing
                    .total
                    .as_millis()
                    .min(u128::from(u64::MAX)),
            )
            .unwrap_or(u64::MAX),
            body_size: record.response.body.len(),
            content_type: record.response.content_type(),
            request_headers: &request_headers,
            headers: &headers,
            body: Some(&record.response.body),
        })
        .is_ok()
}

/// Writes a response document and reveals it only for the `document` strategy.
///
/// `message` still writes the file so the user can open it manually, while
/// `terminal` deliberately leaves output to the M1 tasks.json runnable.
async fn present_record(
    presenter: Option<Arc<dyn ResponsePresenter>>,
    settings_store: SettingsStore,
    client: &Client,
    record: &ExecutionRecord,
    label: &str,
) -> Option<PathBuf> {
    let presenter = presenter?;
    let settings = settings_store.settings().await;
    let presentation = settings.presentation.resolve();
    if !matches!(presentation, Presentation::Document | Presentation::Message) {
        return None;
    }
    let root = settings_store.workspace_root().await.unwrap_or_default();
    let path = match presenter.write_response(&root, &settings, record, label) {
        Ok(path) => path,
        Err(error) => {
            tracing::warn!("response presentation failed: {error}");
            return None;
        }
    };
    if presentation != Presentation::Document {
        return Some(path);
    }
    let Some(uri) = Uri::from_file_path(&path) else {
        return Some(path);
    };
    if client
        .show_document(ShowDocumentParams {
            uri,
            external: Some(false),
            take_focus: Some(true),
            selection: None,
        })
        .await
        .is_err()
    {
        tracing::warn!("client did not accept window/showDocument");
    }
    Some(path)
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
        self.progress_supported
            .store(supports_work_done_progress(&params), Ordering::Relaxed);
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

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let Some(snapshot) = self
            .documents
            .snapshot(&params.text_document_position_params.text_document.uri)
        else {
            return Ok(None);
        };
        let settings = self.settings.settings().await;
        let records = self.execution.records();
        Ok(hover_at(
            &snapshot,
            params.text_document_position_params.position,
            &settings,
            &records,
        ))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let Some(snapshot) = self.documents.snapshot(uri) else {
            return Ok(None);
        };
        Ok(definition_at(
            &snapshot,
            uri,
            params.text_document_position_params.position,
        ))
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let uri = &params.text_document_position.text_document.uri;
        let Some(snapshot) = self.documents.snapshot(uri) else {
            return Ok(None);
        };
        Ok(references_at(
            &snapshot,
            uri,
            params.text_document_position.position,
            params.context.include_declaration,
        ))
    }

    async fn prepare_rename(
        &self,
        params: TextDocumentPositionParams,
    ) -> Result<Option<PrepareRenameResponse>> {
        let Some(snapshot) = self.documents.snapshot(&params.text_document.uri) else {
            return Ok(None);
        };
        Ok(prepare_rename_at(&snapshot, params.position))
    }

    async fn rename(&self, params: RenameParams) -> Result<Option<WorkspaceEdit>> {
        let uri = &params.text_document_position.text_document.uri;
        if !is_valid_rename(&params.new_name) {
            return Err(Error::invalid_params("invalid rename name"));
        }
        let Some(snapshot) = self.documents.snapshot(uri) else {
            return Ok(None);
        };
        Ok(rename_at(
            &snapshot,
            uri,
            params.text_document_position.position,
            &params.new_name,
        ))
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let uri = &params.text_document.uri;
        let Some(snapshot) = self.documents.snapshot(uri) else {
            return Ok(None);
        };
        let environment_names = self.settings.environment_names().await;
        Ok(Some(code_actions_at(
            &snapshot,
            uri,
            params.range,
            &environment_names,
        )))
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let Some(snapshot) = self
            .documents
            .snapshot(&params.text_document_position.text_document.uri)
        else {
            return Ok(None);
        };
        let variables = CompletionVariables::new(
            snapshot.text(),
            &self.settings.visible_variable_names().await,
        );
        Ok(Some(static_completions(
            &snapshot,
            params.text_document_position.position,
            &variables,
        )))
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
                if let Some(record) = &record {
                    let label = self
                        .open_snapshot(&uri)
                        .ok()
                        .and_then(|snapshot| {
                            select_request(&snapshot, Selector::Index(index))
                                .ok()
                                .map(|(_, block)| request_label(&snapshot, &block))
                        })
                        .unwrap_or_else(|| {
                            record.name.clone().unwrap_or_else(|| "request".to_owned())
                        });
                    present_record(
                        self.presenter.clone(),
                        self.settings.clone(),
                        &self.client,
                        record,
                        &label,
                    )
                    .await;
                }
                Ok(Some(json!({
                    "id": id,
                    "found": record.is_some(),
                    "status": record.map(|record| record.response.status),
                })))
            }
            CommandRequest::SwitchEnvironment { name } => {
                if !self.settings.switch_environment(&name).await {
                    return Err(Error::invalid_params("unknown environment"));
                }
                Ok(Some(json!({"switched": true})))
            }
            CommandRequest::ClearCookies => {
                clear_cookie_jar(self.cookie_jar.as_ref());
                Ok(Some(json!({"cleared": true})))
            }
            CommandRequest::ClearHistory => {
                self.execution.clear_records();
                if let Some(history) = self.history_store(false).await {
                    let cleared =
                        tokio::task::spawn_blocking(move || history.clear().is_ok()).await;
                    if !matches!(cleared, Ok(true)) {
                        tracing::warn!("history deletion failed");
                    }
                }
                Ok(Some(json!({"cleared": true})))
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

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::sync::{Arc, Mutex};

    use restclient_http::CookieJar;

    use super::clear_cookie_jar;

    #[test]
    fn clearing_the_native_cookie_jar_drops_stored_cookies() {
        let jar = Arc::new(Mutex::new(CookieJar::new()));
        jar.lock()
            .expect("unpoisoned jar")
            .store_response_header("session=secret-value; Path=/", "https://example.test/api")
            .expect("valid cookie");
        assert!(jar
            .lock()
            .expect("unpoisoned jar")
            .request_header("https://example.test/api")
            .expect("valid url")
            .is_some());

        assert!(clear_cookie_jar(Some(&jar)));

        assert!(jar
            .lock()
            .expect("unpoisoned jar")
            .request_header("https://example.test/api")
            .expect("valid url")
            .is_none());
        assert!(clear_cookie_jar(None));
    }
}
