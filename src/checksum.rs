//! SHA-256 digest and `SHA256SUMS` helpers for release assets (D-066/D-069).
//!
//! Kept dependency-free apart from the pinned `sha2` crate so the WASM
//! extension stays small; no I/O happens here.

use sha2::{Digest, Sha256};

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Errors produced while matching or verifying a checksum line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChecksumError {
    /// A non-empty line did not have a `<digest>  <name>` shape.
    MalformedLine,
    /// The asset appears more than once in `SHA256SUMS`.
    DuplicateAsset,
    /// No line matches the requested asset name.
    AssetNotFound,
    /// The digest is not 64 hexadecimal digits.
    InvalidDigest,
    /// The computed digest differs from the published one.
    Mismatch,
}

/// Returns the lowercase hex SHA-256 digest of `bytes`.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    out
}

fn is_hex_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Finds the published digest for the exact asset name.
///
/// Accepts the two separators emitted by GNU `sha256sum` (`"  "` for text
/// mode and `" *"` for binary mode), CRLF line endings and uppercase digests.
/// Comment lines and blank lines are ignored. Any malformed non-comment line
/// rejects the whole file rather than silently skipping a potential match.
pub(crate) fn find_checksum(sums: &str, asset_name: &str) -> Result<String, ChecksumError> {
    let mut found: Option<String> = None;
    for raw_line in sums.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (digest, name) = line
            .split_once("  ")
            .or_else(|| line.split_once(" *"))
            .ok_or(ChecksumError::MalformedLine)?;
        if !is_hex_digest(digest) {
            return Err(ChecksumError::InvalidDigest);
        }
        if name != asset_name {
            continue;
        }
        if found.is_some() {
            return Err(ChecksumError::DuplicateAsset);
        }
        found = Some(digest.to_ascii_lowercase());
    }
    found.ok_or(ChecksumError::AssetNotFound)
}

/// Verifies `archive` against the exact `SHA256SUMS` line for `asset_name`.
pub(crate) fn verify_archive(
    sums: &str,
    asset_name: &str,
    archive: &[u8],
) -> Result<String, ChecksumError> {
    let expected = find_checksum(sums, asset_name)?;
    if sha256_hex(archive) != expected {
        return Err(ChecksumError::Mismatch);
    }
    Ok(expected)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    const ASSET: &str = "restclient-lsp-0.1.0-x86_64-unknown-linux-gnu.tar.gz";
    const DIGEST: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn known_vectors_match_standard_sha256() {
        assert_eq!(sha256_hex(b"abc"), DIGEST);
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn exact_asset_line_is_matched_and_verified() {
        let sums =
            format!("# release checksums\n{DIGEST}  other-asset.tar.gz\n{DIGEST}  {ASSET}\n");
        assert_eq!(find_checksum(&sums, ASSET).expect("digest"), DIGEST);
        assert_eq!(
            verify_archive(&sums, ASSET, b"abc").expect("verified"),
            DIGEST
        );
    }

    #[test]
    fn binary_marker_uppercase_and_crlf_are_accepted() {
        let sums = format!("{}\r\n", DIGEST.to_ascii_uppercase() + " *" + ASSET);
        assert_eq!(find_checksum(&sums, ASSET).expect("digest"), DIGEST);
    }

    #[test]
    fn corrupt_archive_is_rejected() {
        let sums = format!("{DIGEST}  {ASSET}\n");
        assert_eq!(
            verify_archive(&sums, ASSET, b"not abc"),
            Err(ChecksumError::Mismatch)
        );
    }

    #[test]
    fn missing_or_wrong_asset_is_rejected() {
        let sums = format!("{DIGEST}  another-asset.tar.gz\n");
        assert_eq!(
            find_checksum(&sums, ASSET),
            Err(ChecksumError::AssetNotFound)
        );
        assert_eq!(
            find_checksum(&sums, "another asset"),
            Err(ChecksumError::AssetNotFound)
        );
    }

    #[test]
    fn malformed_duplicate_and_invalid_lines_are_rejected() {
        assert_eq!(
            find_checksum("not a checksum line\n", ASSET),
            Err(ChecksumError::MalformedLine)
        );
        let duplicate = format!("{DIGEST}  {ASSET}\n{DIGEST}  {ASSET}\n");
        assert_eq!(
            find_checksum(&duplicate, ASSET),
            Err(ChecksumError::DuplicateAsset)
        );
        let invalid = format!("{}  {ASSET}\n", "z".repeat(64));
        assert_eq!(
            find_checksum(&invalid, ASSET),
            Err(ChecksumError::InvalidDigest)
        );
    }
}
