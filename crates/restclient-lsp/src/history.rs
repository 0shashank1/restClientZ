//! Bounded persistent request history.
//!
//! History lives in a dedicated `history` directory beneath the configured
//! response directory. By default it stores only redacted metadata: request
//! name/method/target (without path, query or userinfo), status, timing, size
//! and redacted headers. Bodies, full targets and raw headers are stored only
//! when the explicit `allowUnredactedHistory` opt-in is enabled. On Unix the
//! directory is `0700` and the JSONL file is `0600`.

use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use restclient_core::redact_header_value;
use serde_json::{json, Value};
use thiserror::Error;

const HISTORY_FILE: &str = "history.jsonl";
const MAX_UNREDACTED_BODY_BYTES: usize = 4096;
static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

/// A failure while reading or writing persistent history.
#[derive(Debug, Error)]
#[non_exhaustive]
pub(crate) enum HistoryError {
    /// The history directory or file could not be accessed.
    #[error("history I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// A history entry could not be serialized.
    #[error("history entry could not be serialized")]
    Serialize,
}

/// Inputs used to build one redacted history entry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HistoryEntry<'a> {
    /// Optional request name from `# @name`.
    pub(crate) name: Option<&'a str>,
    /// Request method in upper case.
    pub(crate) method: &'a str,
    /// Full resolved request URL; only scheme and host are persisted.
    pub(crate) url: &'a str,
    /// Response status code.
    pub(crate) status: u16,
    /// Elapsed send time in milliseconds.
    pub(crate) duration_ms: u64,
    /// Response body size in bytes.
    pub(crate) body_size: usize,
    /// Response content type, when known.
    pub(crate) content_type: Option<&'a str>,
    /// Request headers as name/value pairs.
    pub(crate) request_headers: &'a [(String, String)],
    /// Response headers as name/value pairs.
    pub(crate) headers: &'a [(String, String)],
    /// Raw response body, used only when unredacted storage is enabled.
    pub(crate) body: Option<&'a [u8]>,
}

/// A bounded FIFO history store rooted at the configured response directory.
#[derive(Debug, Clone)]
pub(crate) struct HistoryStore {
    directory: PathBuf,
    max_entries: usize,
    store_unredacted: bool,
}

impl HistoryStore {
    /// Creates a store for `response_directory`.
    ///
    /// `max_entries` is clamped to at least one so a configured zero cannot
    /// silently disable recording while still creating files. Callers should
    /// skip recording when no workspace root is available.
    #[must_use]
    pub(crate) fn new(
        response_directory: &Path,
        max_entries: usize,
        store_unredacted: bool,
    ) -> Self {
        Self {
            directory: response_directory.join("history"),
            max_entries: max_entries.max(1),
            store_unredacted,
        }
    }

    /// Appends one entry and drops the oldest entries beyond the configured cap.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::Io`] when the directory or file cannot be
    /// accessed, or [`HistoryError::Serialize`] if an entry cannot be encoded.
    pub(crate) fn record(&self, entry: HistoryEntry<'_>) -> Result<(), HistoryError> {
        fs::create_dir_all(&self.directory)?;
        restrict_directory(&self.directory)?;

        let path = self.path();
        let mut entries = read_entries(&path)?;
        if entries.len() >= self.max_entries {
            let drop = entries.len() - self.max_entries + 1;
            entries.drain(0..drop);
        }
        entries.push(build_entry(entry, self.store_unredacted));

        let temporary = self.directory.join(format!(
            ".history-{}-{}.tmp",
            process::id(),
            NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        for value in &entries {
            serde_json::to_writer(&mut file, value).map_err(|_| HistoryError::Serialize)?;
            writeln!(file)?;
        }
        file.flush()?;
        restrict_file(&file)?;
        drop(file);
        if let Err(error) = fs::rename(&temporary, &path) {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
        Ok(())
    }

    /// Deletes the persistent history file, leaving the directory in place.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::Io`] when a missing file cannot be distinguished
    /// from another filesystem failure.
    pub(crate) fn clear(&self) -> Result<(), HistoryError> {
        match fs::remove_file(self.path()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Path of the JSONL history file.
    #[must_use]
    pub(crate) fn path(&self) -> PathBuf {
        self.directory.join(HISTORY_FILE)
    }
}

fn build_entry(entry: HistoryEntry<'_>, store_unredacted: bool) -> Value {
    let headers = redact_headers(entry.headers);
    let request_headers = redact_headers(entry.request_headers);
    let mut value = json!({
        "version": 1,
        "request": {
            "name": entry.name,
            "method": entry.method,
            "target": redact_target(entry.url),
            "headers": request_headers,
        },
        "response": {
            "status": entry.status,
            "bodyBytes": entry.body_size,
            "contentType": entry.content_type,
            "headers": headers,
        },
        "timing": {
            "durationMs": entry.duration_ms,
        },
    });
    if store_unredacted {
        value["request"]["target"] = json!(entry.url);
        value["request"]["headers"] = json!(raw_headers(entry.request_headers));
        value["response"]["headers"] = json!(raw_headers(entry.headers));
        value["response"]["unredactedBody"] = json!(entry.body.map(unredacted_body));
    }
    value
}

fn redact_headers(headers: &[(String, String)]) -> Vec<Value> {
    headers
        .iter()
        .map(|(name, value)| {
            json!({
                "name": name,
                "value": redact_header_value(name, value).into_owned(),
            })
        })
        .collect()
}

fn raw_headers(headers: &[(String, String)]) -> Vec<Value> {
    headers
        .iter()
        .map(|(name, value)| json!({"name": name, "value": value}))
        .collect()
}

fn unredacted_body(body: &[u8]) -> String {
    match std::str::from_utf8(body) {
        Ok(text) if text.len() <= MAX_UNREDACTED_BODY_BYTES => text.to_owned(),
        Ok(text) => {
            let mut end = MAX_UNREDACTED_BODY_BYTES;
            while !text.is_char_boundary(end) && end > 0 {
                end -= 1;
            }
            format!("{}…", &text[..end])
        }
        Err(_) => format!("<{} binary bytes>", body.len()),
    }
}

/// Keeps only scheme and authority, dropping userinfo, path, query and fragment.
fn redact_target(url: &str) -> String {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let (scheme, remainder) = match without_query.split_once("://") {
        Some((scheme, remainder)) => (scheme, remainder),
        None => ("", without_query),
    };
    let authority = remainder.split('/').next().unwrap_or(remainder);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    if scheme.is_empty() {
        host.to_owned()
    } else {
        format!("{scheme}://{host}")
    }
}

fn read_entries(path: &Path) -> Result<Vec<Value>, HistoryError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut entries = Vec::new();
    for line in BufReader::new(file).lines() {
        if let Ok(value) = serde_json::from_str::<Value>(&line?) {
            entries.push(value);
        }
    }
    Ok(entries)
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> Result<(), HistoryError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> Result<(), HistoryError> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file(file: &File) -> Result<(), HistoryError> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_file(_file: &File) -> Result<(), HistoryError> {
    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        process,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::{redact_target, HistoryEntry, HistoryStore};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    fn store(max_entries: usize, unredacted: bool) -> (HistoryStore, PathBuf) {
        let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("restclient-history-{}-{unique}", process::id()));
        let _ = fs::remove_dir_all(&root);
        (HistoryStore::new(&root, max_entries, unredacted), root)
    }

    fn entry<'a>(
        url: &'a str,
        body: &'a [u8],
        headers: &'a [(String, String)],
    ) -> HistoryEntry<'a> {
        HistoryEntry {
            name: Some("login"),
            method: "POST",
            url,
            status: 201,
            duration_ms: 12,
            body_size: body.len(),
            content_type: Some("application/json"),
            request_headers: &[],
            headers,
            body: Some(body),
        }
    }

    #[test]
    fn default_history_never_stores_body_values_or_secret_headers() {
        let (store, root) = store(3, false);
        let headers = [
            (
                "Authorization".to_owned(),
                "Bearer header-secret".to_owned(),
            ),
            ("X-Trace".to_owned(), "public".to_owned()),
        ];
        let body = br#"{"token":"body-secret"}"#;
        store
            .record(entry(
                "https://user:pass@example.test/private?token=query-secret#frag",
                body,
                &headers,
            ))
            .expect("record");

        let text = fs::read_to_string(store.path()).expect("history file");
        assert!(!text.contains("header-secret"));
        assert!(!text.contains("body-secret"));
        assert!(!text.contains("query-secret"));
        assert!(!text.contains("private"));
        assert!(text.contains("https://example.test"));
        assert!(text.contains("public"));
        assert!(!text.contains("unredactedBody"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(store.path())
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
            let dir_mode = fs::metadata(root.join("history"))
                .expect("dir metadata")
                .permissions()
                .mode();
            assert_eq!(dir_mode & 0o777, 0o700);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unredacted_opt_in_stores_a_bounded_body() {
        let (store, root) = store(2, true);
        let headers = [];
        let first = br#"{"marker":"first-secret"}"#;
        let second = br#"{"marker":"second-secret"}"#;
        let third = br#"{"marker":"third-secret"}"#;
        store
            .record(entry("https://example.test/a", first, &headers))
            .expect("record first");
        store
            .record(entry("https://example.test/b", second, &headers))
            .expect("record second");
        store
            .record(entry("https://example.test/c", third, &headers))
            .expect("record third");

        let text = fs::read_to_string(store.path()).expect("history file");
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("second-secret"));
        assert!(text.contains("third-secret"));
        assert!(!text.contains("first-secret"));

        store.clear().expect("clear");
        assert!(!store.path().exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn target_redaction_drops_userinfo_path_query_and_fragment() {
        assert_eq!(
            redact_target("https://user:pass@example.test/path?token=x#frag"),
            "https://example.test"
        );
        assert_eq!(
            redact_target("http://localhost:8080/a"),
            "http://localhost:8080"
        );
    }
}
