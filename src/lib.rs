//! WASM extension entry point for REST Client in Zed.
//!
//! This crate intentionally stays tiny: it registers the language and language
//! server through `extension.toml` and locates the native `restclient-lsp`
//! binary. All request semantics live in the native crates under `crates/`.

// `zed::register_extension!` generates undocumented WASM export functions.
#![allow(missing_docs)]

use zed::settings::LspSettings;
use zed_extension_api as zed;

// T1/T2 pure helpers; M7-T3/T4 will wire them into the extension hooks.
#[cfg(test)]
mod checksum;
#[cfg(test)]
mod platform;

/// Zed extension implementation for REST Client.
struct RestClientExtension;

impl zed::Extension for RestClientExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        // M7 will add cached downloads and checksum verification. For now the
        // user can point at a binary via settings or install it on PATH.
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;
        if let Some(path) = settings.binary.and_then(|binary| binary.path) {
            return Ok(zed::Command {
                command: path,
                args: Vec::new(),
                env: Vec::new(),
            });
        }
        if let Some(path) = worktree.which("restclient-lsp") {
            return Ok(zed::Command {
                command: path,
                args: Vec::new(),
                env: Vec::new(),
            });
        }
        Err("restclient-lsp not found: install it on PATH or set \
             lsp.restclient-lsp.settings.binary.path"
            .into())
    }
}

zed::register_extension!(RestClientExtension);
