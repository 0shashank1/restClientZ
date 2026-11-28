//! WASM extension entry point for REST Client in Zed.
//!
//! This crate intentionally stays tiny: it registers the language and language
//! server through `extension.toml` and locates the native `restclient-lsp`
//! binary. All request semantics live in the native crates under `crates/`.

// `zed::register_extension!` generates undocumented WASM export functions.
#![allow(missing_docs)]

use std::fs;

use zed::settings::LspSettings;
use zed_extension_api as zed;

mod resolve;

// T1/T2 pure helpers; M7-T4 will wire them into download verification.
#[cfg(test)]
mod checksum;
#[cfg(test)]
mod platform;

/// Zed extension implementation for REST Client.
struct RestClientExtension;

impl RestClientExtension {
    /// Finds a cached install that passed SHA-256 verification in M7-T4.
    fn cached_install(os: zed::Os) -> Option<String> {
        let entries = fs::read_dir(".").ok()?;
        let names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect();
        let version_dir = resolve::newest_cached_dir(names.iter().map(String::as_str))?;
        let binary = resolve::binary_path(version_dir, os);
        let marker = resolve::marker_path(version_dir);
        let is_file = |path: &str| fs::metadata(path).is_ok_and(|stat| stat.is_file());
        if is_file(&binary) && is_file(&marker) {
            Some(binary)
        } else {
            None
        }
    }
}

impl zed::Extension for RestClientExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let settings = LspSettings::for_worktree(resolve::SERVER_NAME, worktree)?;
        let setting_path = settings.binary.and_then(|binary| binary.path);
        let path_path = worktree.which(resolve::SERVER_NAME);
        let cached_path = Self::cached_install(zed::current_platform().0);

        let resolution = resolve::select_resolution(setting_path, path_path, cached_path);
        let status = match &resolution {
            Some(_) => zed::LanguageServerInstallationStatus::None,
            None => zed::LanguageServerInstallationStatus::Failed(resolve::NOT_FOUND_STATUS.into()),
        };
        zed::set_language_server_installation_status(language_server_id, &status);

        let resolution = resolution.ok_or(resolve::NOT_FOUND_STATUS)?;
        Ok(zed::Command {
            command: resolution.path,
            args: Vec::new(),
            env: Vec::new(),
        })
    }
}

zed::register_extension!(RestClientExtension);
