//! Native REST Client language server library.
//!
//! M5 owns only the language-server base: incremental document sync,
//! diagnostics, document symbols and folding ranges. Request execution,
//! commands and richer editor features are added in later milestones.
//!
//! Logs go to stderr via `tracing`; stdout is reserved for LSP messages.

#![forbid(unsafe_code)]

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
#[allow(clippy::expect_used, clippy::panic, clippy::unused_async_trait_impl)] // fixed protocol fixtures must fail loudly; trait futures are intentionally trivial
mod tests {
    use tower_lsp_server::{
        jsonrpc::Result, ls_types::InitializeParams, ls_types::InitializeResult, LanguageServer,
        LspService, Server,
    };

    use super::base_capabilities;

    #[derive(Debug)]
    struct Stub;

    impl LanguageServer for Stub {
        async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
            Ok(InitializeResult {
                capabilities: base_capabilities(),
                ..InitializeResult::default()
            })
        }

        async fn shutdown(&self) -> Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn in_memory_server_api_works() {
        let capabilities = base_capabilities();
        assert!(capabilities.text_document_sync.is_some());
        assert!(capabilities.document_symbol_provider.is_some());
        assert!(capabilities.folding_range_provider.is_some());

        let (service, socket) = LspService::new(|_client| Stub);
        let (server_io, client_io) = tokio::io::duplex(1024);
        let (server_read, server_write) = tokio::io::split(server_io);
        let server = Server::new(server_read, server_write, socket);
        let task = tokio::spawn(async move { server.serve(service).await });

        drop(client_io);
        let _ = task.await;
    }
}
