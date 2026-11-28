//! Download and verify the language server release (D-069).
//!
//! Zed's `download_file` decompresses `GzipTar`/`Zip` assets immediately, so
//! the archive is first downloaded uncompressed and hashed; only after the
//! digest matches is it downloaded again with the extraction type. This adds
//! one request but guarantees verification happens before extraction.

use std::fs;

use zed_extension_api::{self as zed, GithubRelease, GithubReleaseAsset, LanguageServerId, Result};

use crate::{checksum, platform, resolve};

/// Repository identifier passed to `latest_github_release`.
///
/// The manifest still contains the OQ-006 placeholder URL; replace both when
/// the real repository is known. Do not guess an owner/repository here.
pub(crate) const RELEASE_REPOSITORY: &str = "example/restclientzed";

/// Stage of a failed install, used only to select a fixed status message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureStage {
    UnsupportedPlatform,
    UpdateCheck,
    ChecksumAsset,
    ChecksumDownload,
    AssetSelection,
    ArchiveDownload,
    ArchiveRead,
    Checksum,
    Extract,
    Install,
}

/// Value-free status text: never include paths, URLs, versions or settings.
pub(crate) fn failure_message(stage: FailureStage) -> &'static str {
    match stage {
        FailureStage::UnsupportedPlatform => "unsupported platform for restclient-lsp",
        FailureStage::UpdateCheck => "failed to check for restclient-lsp update",
        FailureStage::ChecksumAsset => "release has no SHA256SUMS asset",
        FailureStage::ChecksumDownload => "failed to download checksums",
        FailureStage::AssetSelection => "release has no asset for this platform",
        FailureStage::ArchiveDownload => "failed to download restclient-lsp archive",
        FailureStage::ArchiveRead => "failed to read downloaded archive",
        FailureStage::Checksum => "restclient-lsp checksum verification failed",
        FailureStage::Extract => "failed to extract restclient-lsp archive",
        FailureStage::Install => "failed to install restclient-lsp",
    }
}

fn fail(id: &LanguageServerId, stage: FailureStage) -> String {
    let message = failure_message(stage);
    zed::set_language_server_installation_status(
        id,
        &zed::LanguageServerInstallationStatus::Failed(message.into()),
    );
    message.into()
}

/// Finds a release asset by its exact filename.
pub(crate) fn find_asset<'a>(
    release: &'a GithubRelease,
    name: &str,
) -> Option<&'a GithubReleaseAsset> {
    release.assets.iter().find(|asset| asset.name == name)
}

/// Rejects release tags that could escape the extension working directory.
pub(crate) fn is_safe_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && !version.contains("..")
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
}

/// Path of the downloaded checksum file inside a version directory.
pub(crate) fn checksums_path(version_dir: &str) -> String {
    format!("{version_dir}/{}", platform::CHECKSUMS_ASSET)
}

/// Path of the uncompressed archive copy that is hashed before extraction.
pub(crate) fn archive_path(version_dir: &str, asset_name: &str) -> String {
    format!("{version_dir}/{asset_name}")
}

/// True for an old cached version directory that should be removed.
pub(crate) fn is_stale_cached_dir(name: &str, current_version_dir: &str) -> bool {
    name.starts_with(&format!("{}-", resolve::SERVER_NAME)) && name != current_version_dir
}

fn remove_stale_versions(current_version_dir: &str) {
    let Ok(entries) = fs::read_dir(".") else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if is_stale_cached_dir(&name, current_version_dir) {
            fs::remove_dir_all(entry.path()).ok();
        }
    }
}

/// Downloads, verifies and installs the latest release; returns the binary path.
pub(crate) fn install(id: &LanguageServerId) -> Result<String> {
    zed::set_language_server_installation_status(
        id,
        &zed::LanguageServerInstallationStatus::CheckingForUpdate,
    );

    let (os, arch) = zed::current_platform();
    let Some(target) = platform::asset_target(os, arch) else {
        return Err(fail(id, FailureStage::UnsupportedPlatform));
    };

    let release = zed::latest_github_release(
        RELEASE_REPOSITORY,
        zed::GithubReleaseOptions {
            require_assets: true,
            pre_release: false,
        },
    )
    .map_err(|_| fail(id, FailureStage::UpdateCheck))?;
    if !is_safe_version(&release.version) {
        return Err(fail(id, FailureStage::UpdateCheck));
    }

    let asset_name = platform::asset_name(&release.version, target);
    let Some(asset) = find_asset(&release, &asset_name) else {
        return Err(fail(id, FailureStage::AssetSelection));
    };
    let Some(sums) = find_asset(&release, platform::CHECKSUMS_ASSET) else {
        return Err(fail(id, FailureStage::ChecksumAsset));
    };

    let version_dir = resolve::version_dir_name(&release.version);
    fs::create_dir_all(&version_dir).map_err(|_| fail(id, FailureStage::Install))?;
    let sums_path = checksums_path(&version_dir);
    zed::download_file(
        &sums.download_url,
        &sums_path,
        zed::DownloadedFileType::Uncompressed,
    )
    .map_err(|_| fail(id, FailureStage::ChecksumDownload))?;
    let sums_text =
        fs::read_to_string(&sums_path).map_err(|_| fail(id, FailureStage::ChecksumDownload))?;

    let archive = archive_path(&version_dir, &asset_name);
    zed::set_language_server_installation_status(
        id,
        &zed::LanguageServerInstallationStatus::Downloading,
    );
    zed::download_file(
        &asset.download_url,
        &archive,
        zed::DownloadedFileType::Uncompressed,
    )
    .map_err(|_| fail(id, FailureStage::ArchiveDownload))?;
    let archive_bytes = fs::read(&archive).map_err(|_| fail(id, FailureStage::ArchiveRead))?;

    let Ok(expected) = checksum::verify_archive(&sums_text, &asset_name, &archive_bytes) else {
        fs::remove_dir_all(&version_dir).ok();
        return Err(fail(id, FailureStage::Checksum));
    };
    fs::remove_file(&archive).ok();

    zed::download_file(&asset.download_url, &version_dir, target.file_type)
        .map_err(|_| fail(id, FailureStage::Extract))?;

    let binary = resolve::binary_path(&version_dir, os);
    if !fs::metadata(&binary).is_ok_and(|stat| stat.is_file()) {
        return Err(fail(id, FailureStage::Install));
    }
    zed::make_file_executable(&binary).map_err(|_| fail(id, FailureStage::Install))?;
    fs::write(resolve::marker_path(&version_dir), expected)
        .map_err(|_| fail(id, FailureStage::Install))?;
    remove_stale_versions(&version_dir);
    Ok(binary)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    fn asset(name: &str) -> GithubReleaseAsset {
        GithubReleaseAsset {
            name: name.into(),
            download_url: "https://example.invalid/asset".into(),
        }
    }

    fn release(names: &[&str]) -> GithubRelease {
        GithubRelease {
            version: "0.1.0".into(),
            assets: names.iter().map(|name| asset(name)).collect(),
        }
    }

    #[test]
    fn assets_are_matched_by_exact_name() {
        let release = release(&[
            "SHA256SUMS",
            "restclient-lsp-0.1.0-x86_64-unknown-linux-gnu.tar.gz",
        ]);
        let found = find_asset(&release, "SHA256SUMS").expect("checksums asset");
        assert_eq!(found.name, "SHA256SUMS");
        assert!(find_asset(&release, "SHA256SUMS.txt").is_none());
    }

    #[test]
    fn only_safe_version_tags_are_accepted() {
        assert!(is_safe_version("0.1.0"));
        assert!(is_safe_version("v1.2.3+build.4"));
        assert!(!is_safe_version(""));
        assert!(!is_safe_version("../escape"));
        assert!(!is_safe_version("0.1.0/x"));
        assert!(!is_safe_version(&"a".repeat(65)));
    }

    #[test]
    fn cached_paths_and_stale_detection_follow_the_contract() {
        let dir = resolve::version_dir_name("0.1.0");
        assert_eq!(checksums_path(&dir), "restclient-lsp-0.1.0/SHA256SUMS");
        assert_eq!(
            archive_path(&dir, "asset.tar.gz"),
            "restclient-lsp-0.1.0/asset.tar.gz"
        );
        assert!(is_stale_cached_dir("restclient-lsp-0.0.9", &dir));
        assert!(!is_stale_cached_dir(&dir, &dir));
        assert!(!is_stale_cached_dir("languages", &dir));
    }

    #[test]
    fn failure_messages_never_contain_paths_or_urls() {
        let stages = [
            FailureStage::UnsupportedPlatform,
            FailureStage::UpdateCheck,
            FailureStage::ChecksumAsset,
            FailureStage::ChecksumDownload,
            FailureStage::AssetSelection,
            FailureStage::ArchiveDownload,
            FailureStage::ArchiveRead,
            FailureStage::Checksum,
            FailureStage::Extract,
            FailureStage::Install,
        ];
        for stage in stages {
            let message = failure_message(stage);
            assert!(!message.contains('/'));
            assert!(!message.contains('\\'));
            assert!(!message.contains("http"));
            assert!(!message.contains("restclient-lsp-"));
        }
    }

    #[test]
    fn repository_identifier_matches_the_manifest_placeholder() {
        assert_eq!(RELEASE_REPOSITORY, "example/restclientzed");
    }
}
