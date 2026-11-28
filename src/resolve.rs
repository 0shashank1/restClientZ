//! Pure helpers for resolving the `restclient-lsp` binary (D-068).
//!
//! Nothing here performs I/O: the extension hook gathers the three candidate
//! paths (user setting, `$PATH`, verified cached install) and this module
//! applies the priority order. Cached installs carry a marker written only
//! after checksum verification in M7-T4.

use zed_extension_api::Os;

/// Language server name used by `extension.toml` and for settings lookup.
pub(crate) const SERVER_NAME: &str = "restclient-lsp";

/// Marker file placed in a cached version directory after SHA-256 verification.
pub(crate) const VERIFIED_MARKER: &str = ".sha256-verified";

/// Value-free status text: it must never contain paths or setting values.
pub(crate) const NOT_FOUND_STATUS: &str = "restclient-lsp not found";

/// Where a resolved command came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// `lsp.restclient-lsp.settings.binary.path`.
    Setting,
    /// `worktree.which("restclient-lsp")`.
    Path,
    /// A cached install with a verification marker.
    Cache,
}

/// A binary path together with the source it was selected from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Resolution {
    pub(crate) path: String,
    pub(crate) source: Source,
}

/// Applies the documented resolution order to already-collected candidates.
///
/// Empty strings are ignored so a blank setting cannot shadow a valid binary.
pub(crate) fn select_resolution(
    setting_path: Option<String>,
    path_path: Option<String>,
    cached_path: Option<String>,
) -> Option<Resolution> {
    if let Some(path) = setting_path.filter(|path| !path.is_empty()) {
        return Some(Resolution {
            path,
            source: Source::Setting,
        });
    }
    if let Some(path) = path_path.filter(|path| !path.is_empty()) {
        return Some(Resolution {
            path,
            source: Source::Path,
        });
    }
    cached_path
        .filter(|path| !path.is_empty())
        .map(|path| Resolution {
            path,
            source: Source::Cache,
        })
}

/// Executable name inside a downloaded archive.
pub(crate) fn cached_binary_name(os: Os) -> &'static str {
    if os == Os::Windows {
        "restclient-lsp.exe"
    } else {
        SERVER_NAME
    }
}

/// Directory name used for one downloaded release version.
// M7-T4 will use this when creating the download directory.
#[cfg(test)]
pub(crate) fn version_dir_name(version: &str) -> String {
    format!("{SERVER_NAME}-{version}")
}

/// Path of the executable inside a cached version directory.
pub(crate) fn binary_path(version_dir: &str, os: Os) -> String {
    format!("{version_dir}/{}", cached_binary_name(os))
}

/// Path of the verification marker inside a cached version directory.
pub(crate) fn marker_path(version_dir: &str) -> String {
    format!("{version_dir}/{VERIFIED_MARKER}")
}

/// Deterministically picks a cached version directory from directory names.
///
/// Lexicographic order is sufficient because M7-T4 keeps only one installed
/// version; this is a safe pick, not a semantic-version comparison.
pub(crate) fn newest_cached_dir<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let prefix = format!("{SERVER_NAME}-");
    names.filter(|name| name.starts_with(&prefix)).max()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn settings_override_wins_over_path_and_cache() {
        let resolution = select_resolution(
            Some("/custom/lsp".into()),
            Some("/usr/bin/restclient-lsp".into()),
            Some("restclient-lsp-0.1.0/restclient-lsp".into()),
        )
        .expect("a resolution");
        assert_eq!(resolution.path, "/custom/lsp");
        assert_eq!(resolution.source, Source::Setting);
    }

    #[test]
    fn path_wins_over_cache() {
        let resolution = select_resolution(
            None,
            Some("/usr/bin/restclient-lsp".into()),
            Some("restclient-lsp-0.1.0/restclient-lsp".into()),
        )
        .expect("a resolution");
        assert_eq!(resolution.path, "/usr/bin/restclient-lsp");
        assert_eq!(resolution.source, Source::Path);
    }

    #[test]
    fn cache_is_used_when_no_other_candidate_exists() {
        let resolution = select_resolution(
            None,
            None,
            Some("restclient-lsp-0.1.0/restclient-lsp".into()),
        )
        .expect("a resolution");
        assert_eq!(resolution.path, "restclient-lsp-0.1.0/restclient-lsp");
        assert_eq!(resolution.source, Source::Cache);
    }

    #[test]
    fn empty_candidates_are_ignored() {
        assert_eq!(
            select_resolution(Some(String::new()), None, Some("cached".into())),
            Some(Resolution {
                path: "cached".into(),
                source: Source::Cache,
            })
        );
        assert_eq!(select_resolution(Some(String::new()), None, None), None);
    }

    #[test]
    fn cached_paths_follow_platform_and_version_contract() {
        assert_eq!(cached_binary_name(Os::Windows), "restclient-lsp.exe");
        assert_eq!(cached_binary_name(Os::Linux), SERVER_NAME);
        assert_eq!(cached_binary_name(Os::Mac), SERVER_NAME);
        assert_eq!(version_dir_name("0.1.0"), "restclient-lsp-0.1.0");
        assert_eq!(
            binary_path("restclient-lsp-0.1.0", Os::Windows),
            "restclient-lsp-0.1.0/restclient-lsp.exe"
        );
        assert_eq!(
            marker_path("restclient-lsp-0.1.0"),
            "restclient-lsp-0.1.0/.sha256-verified"
        );
    }

    #[test]
    fn cached_directory_selection_is_deterministic_and_filtered() {
        let names = ["languages", "restclient-lsp-0.1.0", "restclient-lsp-0.2.0"];
        assert_eq!(
            newest_cached_dir(names.iter().copied()),
            Some("restclient-lsp-0.2.0")
        );
        assert_eq!(newest_cached_dir(["languages"].into_iter()), None);
    }

    #[test]
    fn failure_status_is_fixed_and_value_free() {
        assert_eq!(NOT_FOUND_STATUS, "restclient-lsp not found");
        assert!(!NOT_FOUND_STATUS.contains('/'));
    }
}
