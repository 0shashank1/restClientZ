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

mod checksum;
mod install;
mod platform;
mod resolve;
mod settings;

/// Zed extension implementation for REST Client.
struct RestClientExtension;

impl RestClientExtension {
    /// Finds a cached install that passed SHA-256 verification in M7-T4.
    /// Returns a cached install that passed checksum verification.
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
        let command = match resolution {
            Some(resolution) => {
                zed::set_language_server_installation_status(
                    language_server_id,
                    &zed::LanguageServerInstallationStatus::None,
                );
                resolution.path
            }
            None => install::install(language_server_id)?,
        };
        Ok(zed::Command {
            command,
            args: Vec::new(),
            env: Vec::new(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<Option<zed::serde_json::Value>> {
        let value = settings::settings_value(worktree)?;
        Ok(Some(settings::normalize_configuration(value)))
    }

    fn language_server_workspace_configuration(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<Option<zed::serde_json::Value>> {
        let value = settings::settings_value(worktree)?;
        Ok(Some(settings::normalize_configuration(value)))
    }
}

zed::register_extension!(RestClientExtension);
