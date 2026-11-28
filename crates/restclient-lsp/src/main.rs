//! REST Client language server binary.
//!
//! Logs go to stderr only; stdout is reserved for LSP messages.

use restclient_lsp::{init_logging, Backend};
use tower_lsp_server::{LspService, Server};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_logging()?;

    let (service, socket) = LspService::new(Backend::new);
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
    Ok(())
}
