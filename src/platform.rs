//! Pure mapping from Zed's platform pair to a release asset (D-067).
//!
//! Zed reports only OS and CPU architecture, so Linux installs always select
//! the `gnu` archive; `musl` archives are still published for manual installs
//! and are listed in [`RELEASE_TRIPLES`] to keep the naming contract shared
//! with `release.yml`.

use zed_extension_api::{Architecture, DownloadedFileType, Os};

/// The exact target triples emitted by the release workflow (mirrored in T6).
// Documentation-only contract until the workflow exists; tested below.
#[cfg(test)]
pub(crate) const RELEASE_TRIPLES: [&str; 8] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
];

/// Shared `SHA256SUMS` asset name for every release.
pub(crate) const CHECKSUMS_ASSET: &str = "SHA256SUMS";

/// Download/extraction details for one Zed platform pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AssetTarget {
    /// Target triple embedded in the asset filename.
    pub(crate) triple: &'static str,
    /// Archive filename extension.
    pub(crate) extension: &'static str,
    /// How `zed::download_file` should extract the archive.
    pub(crate) file_type: DownloadedFileType,
}

/// Resolves a Zed platform pair to the release asset to download.
///
/// Returns `None` for 32-bit x86, which has no release asset.
pub(crate) fn asset_target(os: Os, arch: Architecture) -> Option<AssetTarget> {
    let (triple, extension, file_type) = match (os, arch) {
        (Os::Mac, Architecture::Aarch64) => (
            "aarch64-apple-darwin",
            "tar.gz",
            DownloadedFileType::GzipTar,
        ),
        (Os::Mac, Architecture::X8664) => {
            ("x86_64-apple-darwin", "tar.gz", DownloadedFileType::GzipTar)
        }
        (Os::Linux, Architecture::Aarch64) => (
            "aarch64-unknown-linux-gnu",
            "tar.gz",
            DownloadedFileType::GzipTar,
        ),
        (Os::Linux, Architecture::X8664) => (
            "x86_64-unknown-linux-gnu",
            "tar.gz",
            DownloadedFileType::GzipTar,
        ),
        (Os::Windows, Architecture::Aarch64) => {
            ("aarch64-pc-windows-msvc", "zip", DownloadedFileType::Zip)
        }
        (Os::Windows, Architecture::X8664) => {
            ("x86_64-pc-windows-msvc", "zip", DownloadedFileType::Zip)
        }
        _ => return None,
    };
    Some(AssetTarget {
        triple,
        extension,
        file_type,
    })
}

/// Builds the exact release asset name from prompt.md §5.6.
pub(crate) fn asset_name(version: &str, target: AssetTarget) -> String {
    format!(
        "restclient-lsp-{version}-{}.{}",
        target.triple, target.extension
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn every_supported_platform_has_a_published_triple() {
        let cases = [
            (
                Os::Mac,
                Architecture::Aarch64,
                "aarch64-apple-darwin",
                "tar.gz",
                DownloadedFileType::GzipTar,
            ),
            (
                Os::Mac,
                Architecture::X8664,
                "x86_64-apple-darwin",
                "tar.gz",
                DownloadedFileType::GzipTar,
            ),
            (
                Os::Linux,
                Architecture::Aarch64,
                "aarch64-unknown-linux-gnu",
                "tar.gz",
                DownloadedFileType::GzipTar,
            ),
            (
                Os::Linux,
                Architecture::X8664,
                "x86_64-unknown-linux-gnu",
                "tar.gz",
                DownloadedFileType::GzipTar,
            ),
            (
                Os::Windows,
                Architecture::Aarch64,
                "aarch64-pc-windows-msvc",
                "zip",
                DownloadedFileType::Zip,
            ),
            (
                Os::Windows,
                Architecture::X8664,
                "x86_64-pc-windows-msvc",
                "zip",
                DownloadedFileType::Zip,
            ),
        ];
        for (os, arch, triple, extension, file_type) in cases {
            let target = asset_target(os, arch).expect("supported platform");
            assert_eq!(target.triple, triple);
            assert_eq!(target.extension, extension);
            assert_eq!(target.file_type, file_type);
            assert!(RELEASE_TRIPLES.contains(&target.triple));
            assert_eq!(
                asset_name("1.2.3", target),
                format!("restclient-lsp-1.2.3-{triple}.{extension}")
            );
        }
    }

    #[test]
    fn unsupported_32_bit_x86_is_rejected() {
        for os in [Os::Mac, Os::Linux, Os::Windows] {
            assert_eq!(asset_target(os, Architecture::X86), None);
        }
    }

    #[test]
    fn release_triples_cover_all_published_archives() {
        assert_eq!(RELEASE_TRIPLES.len(), 8);
        assert!(RELEASE_TRIPLES.contains(&"aarch64-unknown-linux-musl"));
        assert!(RELEASE_TRIPLES.contains(&"x86_64-unknown-linux-musl"));
        assert_eq!(CHECKSUMS_ASSET, "SHA256SUMS");
    }

    #[test]
    fn release_workflow_mirrors_the_asset_contract() {
        const WORKFLOW: &str = include_str!("../.github/workflows/release.yml");
        for triple in RELEASE_TRIPLES {
            assert!(WORKFLOW.contains(triple), "missing target {triple}");
        }
        assert!(WORKFLOW.contains("--version \"$VERSION\""));
        assert!(WORKFLOW.contains("--target \"${{ matrix.target }}\""));
        assert!(WORKFLOW.contains("--archive \"${{ matrix.archive }}\""));
        assert!(WORKFLOW.contains("SHA256SUMS"));
    }
}
