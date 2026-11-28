//! Off-loop request execution with injectable transport and cancellation.
//!
//! The service never owns a runtime task: LSP handlers spawn [`send`](Self::send)
//! themselves, so the message loop stays responsive. Responses are cached in
//! a bounded FIFO, and in-flight sends are keyed by caller-provided ids. The
//! `RequestPreparer` is supplied per send so the LSP can rebuild it from the
//! current document and settings (D-059).

use std::{
    collections::{HashMap, VecDeque},
    fmt,
    sync::{Arc, Mutex},
};

use restclient_http::{
    PrepareError, PreparedRequest, RawResponse, RequestPreparer, SendErrorKind, SharedTransport,
};
use restclient_syntax::RequestBlock;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

/// Default number of retained response records.
pub const DEFAULT_MAX_RECORDS: usize = 20;

/// One completed send. Raw request/response data is kept for presentation but
/// never printed by `Debug`, since headers and bodies may contain secrets.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExecutionRecord {
    /// Caller-provided id used for cancellation and lookups.
    pub id: String,
    /// Request name from `# @name`, if present.
    pub name: Option<String>,
    /// The interpolated request sent to the transport.
    pub request: PreparedRequest,
    /// The response returned by the transport.
    pub response: RawResponse,
}

impl fmt::Debug for ExecutionRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExecutionRecord")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("status", &self.response.status)
            .field("body_bytes", &self.response.body.len())
            .field("truncated", &self.response.truncated)
            .field("total_ms", &self.response.timing.total.as_millis())
            .finish_non_exhaustive()
    }
}

/// A typed, value-free execution failure.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExecutionError {
    /// The request could not be prepared.
    #[error("request could not be prepared: {code}")]
    Prepare {
        /// Stable preparation stage that failed.
        code: &'static str,
    },
    /// The transport failed or cancelled the send.
    #[error("request failed: {kind:?}")]
    Send {
        /// Stable transport error classification.
        kind: SendErrorKind,
    },
    /// The id already belongs to an in-flight send.
    #[error("request is already running: {id}")]
    AlreadyRunning {
        /// Conflicting request id.
        id: String,
    },
    /// The id does not belong to an in-flight send.
    #[error("request is not running: {id}")]
    NotRunning {
        /// Unknown request id.
        id: String,
    },
}

#[derive(Default)]
struct State {
    records: VecDeque<ExecutionRecord>,
    running: HashMap<String, CancellationToken>,
}

/// Prepares, sends and records requests without touching the LSP loop.
#[derive(Clone)]
pub struct ExecutionService {
    transport: SharedTransport,
    state: Arc<Mutex<State>>,
    max_records: usize,
}

impl fmt::Debug for ExecutionService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counts = self
            .state
            .lock()
            .ok()
            .map(|state| (state.records.len(), state.running.len()));
        formatter
            .debug_struct("ExecutionService")
            .field("max_records", &self.max_records)
            .field("records", &counts.map_or(0, |(records, _)| records))
            .field("running", &counts.map_or(0, |(_, running)| running))
            .finish_non_exhaustive()
    }
}

impl ExecutionService {
    /// Creates a service around an injected transport.
    #[must_use]
    pub fn new(transport: SharedTransport, max_records: usize) -> Self {
        Self {
            transport,
            state: Arc::new(Mutex::new(State::default())),
            max_records: max_records.max(1),
        }
    }

    /// Executes one request block. Call this from a spawned task.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError`] for duplicate ids, preparation failures and
    /// transport failures. The failure text never includes request values.
    pub async fn send(
        &self,
        id: impl Into<String>,
        preparer: &RequestPreparer,
        block: &RequestBlock,
    ) -> Result<ExecutionRecord, ExecutionError> {
        let id = id.into();
        let token = CancellationToken::new();
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| ExecutionError::NotRunning { id: id.clone() })?;
            if state.running.contains_key(&id) {
                return Err(ExecutionError::AlreadyRunning { id });
            }
            state.running.insert(id.clone(), token.clone());
        }

        let outcome = self.execute(&id, preparer, block, token).await;
        if let Ok(mut state) = self.state.lock() {
            state.running.remove(&id);
        }
        let record = outcome?;
        if let Ok(mut state) = self.state.lock() {
            state.records.push_back(record.clone());
            while state.records.len() > self.max_records {
                state.records.pop_front();
            }
        }
        Ok(record)
    }

    async fn execute(
        &self,
        id: &str,
        preparer: &RequestPreparer,
        block: &RequestBlock,
        token: CancellationToken,
    ) -> Result<ExecutionRecord, ExecutionError> {
        let prepared_send = preparer
            .prepare(block)
            .map_err(|error| ExecutionError::Prepare {
                code: prepare_code(&error),
            })?;
        let response = self
            .transport
            .send(&prepared_send.request, &prepared_send.options, token)
            .await
            .map_err(|error| ExecutionError::Send { kind: error.kind() })?;
        Ok(ExecutionRecord {
            id: id.to_owned(),
            name: prepared_send.request.name.clone(),
            request: prepared_send.request,
            response,
        })
    }

    /// Cancels an in-flight send.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::NotRunning`] when the id is unknown or the
    /// send already completed.
    pub fn cancel(&self, id: &str) -> Result<(), ExecutionError> {
        let token = self
            .state
            .lock()
            .ok()
            .and_then(|state| state.running.get(id).cloned())
            .ok_or_else(|| ExecutionError::NotRunning { id: id.to_owned() })?;
        token.cancel();
        Ok(())
    }

    /// Whether an id currently belongs to an in-flight send.
    #[must_use]
    pub fn is_running(&self, id: &str) -> bool {
        self.state
            .lock()
            .is_ok_and(|state| state.running.contains_key(id))
    }

    /// Returns a cached record by id.
    #[must_use]
    pub fn record(&self, id: &str) -> Option<ExecutionRecord> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.records.iter().find(|record| record.id == id).cloned())
    }

    /// Returns the most recent completed record.
    #[must_use]
    pub fn last_record(&self) -> Option<ExecutionRecord> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.records.back().cloned())
    }

    /// Returns all cached records, oldest first.
    #[must_use]
    pub fn records(&self) -> Vec<ExecutionRecord> {
        self.state.lock().map_or_else(
            |_| Vec::new(),
            |state| state.records.iter().cloned().collect(),
        )
    }

    /// Removes all cached records.
    pub fn clear_records(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.records.clear();
        }
    }
}

fn prepare_code(error: &PrepareError) -> &'static str {
    match error {
        PrepareError::Resolve { .. } => "resolve",
        PrepareError::InvalidUrl { .. } => "invalid-url",
        PrepareError::InvalidAuthorization(_) => "invalid-authorization",
        PrepareError::WorkspaceEscape { .. } => "workspace-escape",
        PrepareError::Symlink { .. } => "symlink",
        PrepareError::Io { .. } => "include-io",
        PrepareError::UnsupportedEncoding(_) => "unsupported-encoding",
        PrepareError::InvalidText { .. } => "invalid-text",
        PrepareError::InvalidGraphQlBody => "invalid-graphql-body",
        PrepareError::InvalidGraphQlJson { .. } => "invalid-graphql-json",
        PrepareError::MissingGraphQlQuery => "missing-graphql-query",
        PrepareError::InvalidGraphQlVariables => "invalid-graphql-variables",
        PrepareError::UnsupportedBody => "unsupported-body",
        _ => "other",
    }
}
