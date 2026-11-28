//! Native REST Client language server library.
//!
//! M5 owns the language-server base: incremental document sync, diagnostics,
//! document symbols and folding ranges. M6 adds typed settings, request
//! execution, commands and response presentation. Richer editor features are
//! added in later milestones.
//!
//! Logs go to stderr via `tracing`; stdout is reserved for LSP messages.

#![forbid(unsafe_code)]

mod diagnostics;
mod documents;
mod execution;
mod folding;
mod logging;
mod position;
mod runtime;
mod server;
mod settings;
mod symbols;

pub use diagnostics::{compute_diagnostics, DiagnosticEvent, Diagnostics, DEBOUNCE};
pub use documents::{DocumentSnapshot, DocumentStore};
pub use execution::{ExecutionError, ExecutionRecord, ExecutionService, DEFAULT_MAX_RECORDS};
pub use folding::folding_ranges;
pub use logging::{init_logging, log_filter, DEFAULT_LOG_FILTER};
pub use position::{
    byte_span_to_lsp_range, byte_to_lsp_position, from_lsp_position, lsp_range_to_byte_span,
    to_lsp_position,
};
pub use runtime::{
    load_workspace_environment, resolver_for, NativeSystemProvider, WorkspaceEnvironment,
};
pub use server::Backend;
pub use settings::{
    fetch_settings, has_settings, settings_from_value, spawn_refresh, supports_configuration,
    workspace_root, Presentation, Settings, SettingsError, SettingsStore, UnresolvedVariables,
};
pub use symbols::document_symbols;

use tower_lsp_server::ls_types::{
    FoldingRangeProviderCapability, OneOf, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, TextDocumentSyncOptions,
};

/// Capabilities implemented by the M5 base server.
///
/// Command, completion, hover and other providers are intentionally omitted
/// until their implementing milestones so clients never advertise unsupported
/// features.
#[must_use]
pub fn base_capabilities() -> ServerCapabilities {
    ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Options(
            TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::INCREMENTAL),
                ..TextDocumentSyncOptions::default()
            },
        )),
        document_symbol_provider: Some(OneOf::Left(true)),
        folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
        ..ServerCapabilities::default()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)] // fixed protocol fixtures must fail loudly
mod tests {
    use tower_lsp_server::ls_types::{
        TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    };

    use super::base_capabilities;

    #[test]
    fn base_capabilities_advertise_only_m5_features() {
        let caps = base_capabilities();
        assert!(matches!(
            &caps.text_document_sync,
            Some(TextDocumentSyncCapability::Options(
                TextDocumentSyncOptions {
                    open_close: Some(true),
                    change: Some(TextDocumentSyncKind::INCREMENTAL),
                    ..
                }
            ))
        ));
        assert!(caps.document_symbol_provider.is_some());
        assert!(caps.folding_range_provider.is_some());
        assert!(caps.completion_provider.is_none());
        assert!(caps.hover_provider.is_none());
        assert!(caps.code_action_provider.is_none());
        assert!(caps.code_lens_provider.is_none());
    }
}
