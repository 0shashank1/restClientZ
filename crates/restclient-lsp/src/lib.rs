//! Native REST Client language server library.
//!
//! M5 owns the language-server base: incremental document sync, diagnostics,
//! document symbols and folding ranges. M6 adds typed settings, request
//! execution, commands and response presentation. Richer editor features are
//! added in later milestones.
//!
//! Logs go to stderr via `tracing`; stdout is reserved for LSP messages.

#![forbid(unsafe_code)]

mod code_actions;
mod code_lens;
mod commands;
mod completion;
mod diagnostics;
mod dispatch;
mod documents;
mod execution;
mod folding;
mod history;
mod hover;
mod logging;
mod navigation;
mod position;
mod presenter;
mod runtime;
mod server;
mod settings;
mod symbols;

pub use code_actions::code_actions_at;
pub use code_lens::request_code_lenses;
pub use commands::{
    request_id, CANCEL, CLEAR_COOKIES, CLEAR_HISTORY, COPY_AS_CURL, M6_COMMANDS, M8_COMMANDS,
    OPEN_LAST_RESPONSE, SEND, SEND_ALL, SWITCH_ENVIRONMENT,
};
pub use completion::{static_completions, CompletionVariables};
pub use diagnostics::{compute_diagnostics, DiagnosticEvent, Diagnostics, DEBOUNCE};
pub use dispatch::{parse_command, select_request, CommandRequest, Selector};
pub use documents::{DocumentSnapshot, DocumentStore};
pub use execution::{ExecutionError, ExecutionRecord, ExecutionService, DEFAULT_MAX_RECORDS};
pub use folding::folding_ranges;
pub(crate) use history::{HistoryEntry, HistoryStore};
pub use hover::hover_at;
pub use logging::{init_logging, log_filter, DEFAULT_LOG_FILTER};
pub use navigation::{definition_at, is_valid_rename, prepare_rename_at, references_at, rename_at};
pub use position::{
    byte_span_to_lsp_range, byte_to_lsp_position, from_lsp_position, lsp_range_to_byte_span,
    to_lsp_position,
};
pub use presenter::{request_label, DocumentPresenter, PresentError, ResponsePresenter};
pub use runtime::{
    load_workspace_environment, resolver_for, NativeSystemProvider, WorkspaceEnvironment,
};
pub use server::Backend;
pub use settings::{
    fetch_settings, has_settings, settings_from_value, spawn_refresh, supports_configuration,
    supports_work_done_progress, workspace_root, Presentation, Settings, SettingsError,
    SettingsStore, UnresolvedVariables, DEFAULT_RESPONSE_FILES,
};
pub use symbols::document_symbols;

use tower_lsp_server::ls_types::{
    CodeActionKind, CodeActionOptions, CodeActionProviderCapability, CodeLensOptions,
    CompletionOptions, ExecuteCommandOptions, FoldingRangeProviderCapability,
    HoverProviderCapability, OneOf, RenameOptions, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, TextDocumentSyncOptions, WorkDoneProgressOptions,
};

/// Capabilities implemented by the M5/M6 server plus M8 completion, hover,
/// navigation and code actions.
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
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        definition_provider: Some(OneOf::Left(true)),
        references_provider: Some(OneOf::Left(true)),
        rename_provider: Some(OneOf::Right(RenameOptions {
            prepare_provider: Some(true),
            work_done_progress_options: WorkDoneProgressOptions::default(),
        })),
        code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
            // The empty kind covers command-style actions that carry no kind.
            code_action_kinds: Some(vec![
                CodeActionKind::EMPTY,
                CodeActionKind::REFACTOR_EXTRACT,
            ]),
            resolve_provider: Some(false),
            ..CodeActionOptions::default()
        })),
        completion_provider: Some(CompletionOptions {
            trigger_characters: Some(
                ["{", "$", ".", " ", ":"]
                    .iter()
                    .map(|character| (*character).to_owned())
                    .collect(),
            ),
            ..CompletionOptions::default()
        }),
        code_lens_provider: Some(CodeLensOptions {
            resolve_provider: Some(false),
        }),
        execute_command_provider: Some(ExecuteCommandOptions {
            commands: M8_COMMANDS
                .iter()
                .map(|command| (*command).to_owned())
                .collect(),
            work_done_progress_options: WorkDoneProgressOptions::default(),
        }),
        ..ServerCapabilities::default()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)] // fixed protocol fixtures must fail loudly
mod tests {
    use tower_lsp_server::ls_types::{
        CodeActionKind, CodeActionProviderCapability, OneOf, RenameOptions,
        TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    };

    use super::{base_capabilities, M8_COMMANDS};

    #[test]
    fn base_capabilities_advertise_execution_commands() {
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
        assert_eq!(
            caps.completion_provider
                .and_then(|provider| provider.trigger_characters),
            Some(["{", "$", ".", " ", ":"].map(str::to_owned).to_vec())
        );
        assert!(caps.hover_provider.is_some());
        assert_eq!(caps.definition_provider, Some(OneOf::Left(true)));
        assert_eq!(caps.references_provider, Some(OneOf::Left(true)));
        assert!(matches!(
            caps.rename_provider,
            Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                ..
            }))
        ));
        let Some(CodeActionProviderCapability::Options(code_actions)) = &caps.code_action_provider
        else {
            panic!("expected code action options");
        };
        assert_eq!(
            code_actions.code_action_kinds,
            Some(vec![
                CodeActionKind::EMPTY,
                CodeActionKind::REFACTOR_EXTRACT
            ])
        );
        assert_eq!(code_actions.resolve_provider, Some(false));
        assert_eq!(
            caps.code_lens_provider
                .and_then(|provider| provider.resolve_provider),
            Some(false)
        );
        assert_eq!(
            caps.execute_command_provider
                .as_ref()
                .map(|provider| provider.commands.clone()),
            Some(M8_COMMANDS.iter().map(|id| (*id).to_owned()).collect())
        );
    }
}
