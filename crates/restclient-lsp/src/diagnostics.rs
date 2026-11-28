//! Debounced LSP diagnostics for syntax and variable errors.
//!
//! The worker task owns all publishing. Notification handlers only enqueue a
//! small event, so the LSP message loop never waits on parsing or on the
//! client. Every pending event for a URI is coalesced after a short debounce;
//! a close event wins over earlier changes for that URI.

use std::{collections::HashMap, sync::Arc, time::Duration};

use restclient_core::{is_system_expression, EnvironmentSet, ResolveError, Resolver};
use restclient_syntax::{
    parse_document_with_diagnostics, Body, Document, Item, Severity as SyntaxSeverity, Template,
    TemplatePart, VarRef,
};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    time::sleep,
};
use tower_lsp_server::{
    ls_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Uri},
    Client,
};

use crate::DocumentStore;

/// Delay before publishing diagnostics after the last change event.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// A change request or a close notification queued for the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticEvent {
    /// Republish diagnostics for a document at a specific version.
    Changed {
        /// Document URI.
        uri: Uri,
        /// Version from the `didChange`/`didOpen` notification.
        version: i32,
    },
    /// Clear diagnostics for a closed document.
    Closed {
        /// Document URI.
        uri: Uri,
    },
}

/// Handle used by notification handlers to enqueue diagnostic work.
#[derive(Debug, Clone)]
pub struct Diagnostics {
    sender: UnboundedSender<DiagnosticEvent>,
}

impl Diagnostics {
    /// Starts the worker and returns its enqueue handle.
    #[must_use]
    pub fn spawn(client: Client, documents: Arc<DocumentStore>) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move { worker(client, documents, receiver).await });
        Self { sender }
    }

    /// Queues a debounced diagnostic refresh.
    pub fn changed(&self, uri: Uri, version: i32) {
        let _ = self.sender.send(DiagnosticEvent::Changed { uri, version });
    }

    /// Queues an immediate clear for a closed document.
    pub fn closed(&self, uri: Uri) {
        let _ = self.sender.send(DiagnosticEvent::Closed { uri });
    }
}

async fn worker(
    client: Client,
    documents: Arc<DocumentStore>,
    mut receiver: UnboundedReceiver<DiagnosticEvent>,
) {
    while let Some(first) = receiver.recv().await {
        for event in batch_events(&mut receiver, first, DEBOUNCE).await {
            match event {
                DiagnosticEvent::Closed { uri } => {
                    client.publish_diagnostics(uri, Vec::new(), None).await;
                }
                DiagnosticEvent::Changed { uri, version } => {
                    let Some(snapshot) = snapshot_if_current(&documents, &uri, version) else {
                        continue;
                    };
                    let diagnostics = compute_diagnostics(&snapshot);
                    client
                        .publish_diagnostics(uri, diagnostics, Some(version))
                        .await;
                }
            }
        }
    }
}

/// Coalesces queued events after `delay`, preserving first-seen URI order.
async fn batch_events(
    receiver: &mut UnboundedReceiver<DiagnosticEvent>,
    first: DiagnosticEvent,
    delay: Duration,
) -> Vec<DiagnosticEvent> {
    sleep(delay).await;
    let mut latest: HashMap<Uri, DiagnosticEvent> = HashMap::new();
    let mut order: Vec<Uri> = Vec::new();
    push_event(&mut latest, &mut order, first);
    while let Ok(event) = receiver.try_recv() {
        push_event(&mut latest, &mut order, event);
    }
    order
        .into_iter()
        .filter_map(|uri| latest.remove(&uri))
        .collect()
}

fn push_event(
    latest: &mut HashMap<Uri, DiagnosticEvent>,
    order: &mut Vec<Uri>,
    event: DiagnosticEvent,
) {
    let uri = match &event {
        DiagnosticEvent::Changed { uri, .. } | DiagnosticEvent::Closed { uri } => uri.clone(),
    };
    if !latest.contains_key(&uri) {
        order.push(uri.clone());
    }
    latest.insert(uri, event);
}

fn snapshot_if_current(
    documents: &DocumentStore,
    uri: &Uri,
    version: i32,
) -> Option<crate::DocumentSnapshot> {
    let snapshot = documents.snapshot(uri)?;
    (snapshot.version() == version).then_some(snapshot)
}

/// Computes LSP diagnostics for one immutable document snapshot.
///
/// Messages are fixed strings: resolved values, header values and secret
/// material are never copied into a diagnostic.
#[must_use]
pub fn compute_diagnostics(snapshot: &crate::DocumentSnapshot) -> Vec<Diagnostic> {
    let parsed = parse_document_with_diagnostics(snapshot.text());
    let mut diagnostics = Vec::new();

    for syntax in parsed.diagnostics {
        diagnostics.push(new_diagnostic(
            snapshot.byte_range(syntax.span),
            match syntax.severity {
                SyntaxSeverity::Error => DiagnosticSeverity::ERROR,
                SyntaxSeverity::Warning => DiagnosticSeverity::WARNING,
                SyntaxSeverity::Hint => DiagnosticSeverity::HINT,
                _ => DiagnosticSeverity::INFORMATION,
            },
            syntax.code.as_str(),
            syntax.message,
        ));
    }

    let resolver = Resolver::from_document(&parsed.document, EnvironmentSet::new());
    for variable in collect_variables(&parsed.document) {
        if is_system_expression(&variable.expression) {
            continue;
        }
        if let Err(error) = resolver.resolve(&variable.expression) {
            // A saved request's response is not available until the user runs
            // it, so that error is expected rather than a document problem.
            if matches!(error, ResolveError::NotYetExecuted { .. }) {
                continue;
            }
            let (code, message) = resolver_diagnostic(&error);
            diagnostics.push(new_diagnostic(
                snapshot.byte_range(variable.span),
                DiagnosticSeverity::WARNING,
                code,
                message.to_owned(),
            ));
        }
    }

    diagnostics.sort_by_key(|diagnostic| {
        (
            diagnostic.range.start.line,
            diagnostic.range.start.character,
        )
    });
    diagnostics
}

fn new_diagnostic(
    range: tower_lsp_server::ls_types::Range,
    severity: DiagnosticSeverity,
    code: &str,
    message: String,
) -> Diagnostic {
    Diagnostic {
        range,
        severity: Some(severity),
        code: Some(NumberOrString::String(code.to_owned())),
        source: Some("restclient".to_owned()),
        message,
        ..Diagnostic::default()
    }
}

fn resolver_diagnostic(error: &ResolveError) -> (&'static str, &'static str) {
    match error {
        ResolveError::Unresolved { .. } => ("unresolved-variable", "unresolved variable"),
        ResolveError::Cycle { .. } => ("variable-cycle", "cyclic variable reference"),
        ResolveError::Unknown { .. } => ("unknown-variable", "unknown variable"),
        ResolveError::UnknownEnvironment { .. } => ("unknown-environment", "unknown environment"),
        ResolveError::InvalidExpression { .. } => {
            ("invalid-variable-expression", "invalid variable expression")
        }
        ResolveError::RecursionLimit { .. } => {
            ("variable-recursion-limit", "variable reference is too deep")
        }
        ResolveError::InvalidPath { .. } => ("invalid-variable-path", "invalid variable path"),
        _ => ("variable-resolution-error", "variable resolution failed"),
    }
}

fn collect_variables(document: &Document) -> Vec<VarRef> {
    let mut variables = Vec::new();
    for item in &document.items {
        match item {
            Item::FileVariable(variable) => collect_template(&variable.value, &mut variables),
            Item::Request(request) => {
                collect_template(&request.target.value, &mut variables);
                for header in &request.headers {
                    collect_template(&header.value.value, &mut variables);
                }
                if let Some(body) = &request.body {
                    collect_body(&body.value, &mut variables);
                }
            }
            _ => {}
        }
    }
    variables
}

fn collect_body(body: &Body, variables: &mut Vec<VarRef>) {
    match body {
        Body::Raw(template) => collect_template(template, variables),
        Body::File { path, .. } => collect_template(path, variables),
        Body::Form(fields) => {
            for field in fields {
                collect_template(&field.value, variables);
            }
        }
        Body::Multipart { parts, .. } => {
            for part in parts {
                for header in &part.headers {
                    collect_template(&header.value.value, variables);
                }
                collect_body(&part.body.value, variables);
            }
        }
        _ => {}
    }
}

fn collect_template(template: &Template, variables: &mut Vec<VarRef>) {
    for part in &template.parts {
        if let TemplatePart::Variable(variable) = part {
            variables.push(variable.clone());
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::{str::FromStr, time::Duration};

    use tokio::sync::mpsc;
    use tower_lsp_server::ls_types::{
        DidOpenTextDocumentParams, NumberOrString, Position, TextDocumentItem, Uri,
    };

    use super::{batch_events, compute_diagnostics, snapshot_if_current, DiagnosticEvent};
    use crate::{DocumentSnapshot, DocumentStore};

    fn uri(name: &str) -> Uri {
        Uri::from_str(&format!("file:///tmp/{name}")).expect("valid file URI")
    }

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let document_uri = uri("diagnostics.http");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&document_uri).expect("open document")
    }

    #[test]
    fn syntax_diagnostics_map_to_lsp_codes_and_ranges() {
        let diagnostics = compute_diagnostics(&snapshot("GET {{}} HTTP/1.1"));
        let diagnostic = diagnostics
            .iter()
            .find(|item| item.code == Some(NumberOrString::String("empty-variable".to_owned())))
            .expect("empty-variable diagnostic");
        assert_eq!(diagnostic.range.start, Position::new(0, 4));
        assert!(diagnostic.message.contains("variable expression"));
    }

    #[test]
    fn unresolved_variables_warn_without_echoing_values() {
        let secret = "sup3r-s3cret-value";
        let text = format!(
            "@token = {secret}\nGET /a😀{{{{missing}}}} HTTP/1.1\nAuthorization: Bearer {secret}\n"
        );
        let diagnostics = compute_diagnostics(&snapshot(&text));
        let unresolved = diagnostics
            .iter()
            .find(|item| {
                item.code == Some(NumberOrString::String("unresolved-variable".to_owned()))
            })
            .expect("unresolved-variable diagnostic");
        assert_eq!(unresolved.range.start.character, 8);
        assert_eq!(unresolved.message, "unresolved variable");
        assert!(!unresolved.message.contains(secret));
        assert!(diagnostics
            .iter()
            .all(|item| !item.message.contains(secret)));
    }

    #[test]
    fn saved_request_variables_are_not_reported_as_errors() {
        let diagnostics =
            compute_diagnostics(&snapshot("GET {{login.response.body.$.token}} HTTP/1.1\n"));
        assert_eq!(diagnostics, Vec::new());
    }

    #[test]
    fn stale_versions_are_not_published() {
        let store = DocumentStore::new();
        let document_uri = uri("stale.http");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                2,
                "GET / HTTP/1.1".to_owned(),
            ),
        });
        assert!(snapshot_if_current(&store, &document_uri, 1).is_none());
        assert_eq!(
            snapshot_if_current(&store, &document_uri, 2).map(|item| item.version()),
            Some(2)
        );
    }

    #[tokio::test]
    async fn batching_coalesces_changes_and_lets_close_win() {
        let first_uri = uri("batch.http");
        let second_uri = uri("other.http");
        let (sender, mut receiver) = mpsc::unbounded_channel();
        sender
            .send(DiagnosticEvent::Changed {
                uri: first_uri.clone(),
                version: 1,
            })
            .expect("send first change");
        sender
            .send(DiagnosticEvent::Changed {
                uri: first_uri.clone(),
                version: 2,
            })
            .expect("send second change");
        sender
            .send(DiagnosticEvent::Closed {
                uri: first_uri.clone(),
            })
            .expect("send close");
        sender
            .send(DiagnosticEvent::Changed {
                uri: second_uri.clone(),
                version: 5,
            })
            .expect("send other change");
        let first = receiver.recv().await.expect("first queued event");
        let batch = batch_events(&mut receiver, first, Duration::ZERO).await;

        assert_eq!(
            batch,
            vec![
                DiagnosticEvent::Closed { uri: first_uri },
                DiagnosticEvent::Changed {
                    uri: second_uri,
                    version: 5,
                },
            ]
        );
    }
}
