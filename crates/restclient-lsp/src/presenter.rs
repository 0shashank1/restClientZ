//! Response presentation as redacted `.httpresp` documents.
//!
//! The trait keeps presentation strategies behind a seam so transcripts can
//! inject a scripted presenter. All file content comes from
//! [`restclient_http::format_httpresp`], which redacts sensitive headers and
//! summarizes binary bodies before anything reaches disk.

use std::{
    fmt, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use restclient_http::format_httpresp;
use restclient_syntax::RequestBlock;
use thiserror::Error;

use crate::{DocumentSnapshot, ExecutionRecord, Settings};

/// A value-free presentation failure.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum PresentError {
    /// No workspace root was recorded at initialization.
    #[error("no workspace root is available for response files")]
    NoWorkspace,
    /// The response directory could not be created.
    #[error("cannot create the response directory: {kind}")]
    CreateDir {
        /// Stable I/O classification; no path is included.
        kind: ErrorKind,
    },
    /// The response file could not be written.
    #[error("cannot write the response file: {kind}")]
    Write {
        /// Stable I/O classification; no path is included.
        kind: ErrorKind,
    },
}

/// A strategy for making a completed response available to the editor.
pub trait ResponsePresenter: fmt::Debug + Send + Sync {
    /// Writes the response and returns its absolute path.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError`] with a stable I/O classification and no path
    /// or response values.
    fn write_response(
        &self,
        root: &Path,
        settings: &Settings,
        record: &ExecutionRecord,
        label: &str,
    ) -> Result<PathBuf, PresentError>;
}

/// Writes `<name-or-line>-<timestamp>.httpresp` files under `responseDir`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DocumentPresenter;

impl ResponsePresenter for DocumentPresenter {
    fn write_response(
        &self,
        root: &Path,
        settings: &Settings,
        record: &ExecutionRecord,
        label: &str,
    ) -> Result<PathBuf, PresentError> {
        if root.as_os_str().is_empty() {
            return Err(PresentError::NoWorkspace);
        }
        let directory = if settings.response_dir.is_absolute() {
            settings.response_dir.clone()
        } else {
            root.join(&settings.response_dir)
        };
        fs::create_dir_all(&directory)
            .map_err(|error| PresentError::CreateDir { kind: error.kind() })?;

        let safe_label = sanitize_label(label);
        restrict_directory(&directory)?;
        let path = directory.join(format!("{safe_label}-{}.httpresp", timestamp_nanos()));
        let text = format_httpresp(&record.response, record.name.as_deref());
        fs::write(&path, text).map_err(|error| PresentError::Write { kind: error.kind() })?;
        restrict_file(&path)?;
        rotate(&directory, &safe_label, settings.max_responses);
        Ok(path)
    }
}

/// Builds the filename label from `# @name` or the 1-based request line.
#[must_use]
pub fn request_label(snapshot: &DocumentSnapshot, block: &RequestBlock) -> String {
    match &block.name {
        Some(name) => sanitize_label(&name.value),
        None => format!(
            "L{}",
            snapshot.byte_to_position(block.method.span.start).line + 1
        ),
    }
}

fn sanitize_label(label: &str) -> String {
    let cleaned = label
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '_'
            }
        })
        .take(64)
        .collect::<String>();
    let trimmed = cleaned.trim_start_matches('.');
    if trimmed.is_empty() {
        "request".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn timestamp_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> Result<(), PresentError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| PresentError::CreateDir { kind: error.kind() })
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> Result<(), PresentError> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file(path: &Path) -> Result<(), PresentError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| PresentError::Write { kind: error.kind() })
}

#[cfg(not(unix))]
fn restrict_file(_path: &Path) -> Result<(), PresentError> {
    Ok(())
}

fn rotate(directory: &Path, label: &str, max_responses: usize) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let prefix = format!("{label}-");
    let mut files = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_name().to_string_lossy().starts_with(&prefix)
                && entry.file_name().to_string_lossy().ends_with(".httpresp")
        })
        .collect::<Vec<_>>();
    files.sort_by_key(fs::DirEntry::file_name);
    let excess = files.len().saturating_sub(max_responses.max(1));
    for entry in files.into_iter().take(excess) {
        let _ = fs::remove_file(entry.path());
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use restclient_http::{Header, PreparedRequest, RawResponse, Timing};
    use restclient_syntax::{parse_document, Item};

    use super::{request_label, DocumentPresenter, ResponsePresenter};
    use crate::{DocumentSnapshot, DocumentStore, ExecutionRecord, Settings};

    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

    fn temp_root() -> PathBuf {
        let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let root = std::env::temp_dir().join(format!("restclient-presenter-{unique}-{nanos}"));
        std::fs::create_dir_all(&root).expect("create temporary workspace");
        root
    }

    fn record(name: Option<&str>) -> ExecutionRecord {
        let mut response = RawResponse::new(200, "OK", "HTTP/1.1", r#"{"ok":true}"#);
        response
            .headers
            .push(Header::new("Set-Cookie", "token=top-secret"));
        let mut timing = Timing::default();
        timing.total = Duration::from_millis(123);
        response.timing = timing;
        ExecutionRecord {
            id: "file:///x.http#0".to_owned(),
            name: name.map(str::to_owned),
            request: PreparedRequest::new("GET", "https://example.test").with_name("login"),
            response,
        }
    }

    fn settings(max_responses: usize) -> Settings {
        Settings {
            max_responses,
            ..Settings::default()
        }
    }

    #[test]
    fn writes_redacted_httpresp_layout() {
        let root = temp_root();
        let path = DocumentPresenter
            .write_response(&root, &settings(5), &record(Some("login")), "login")
            .expect("write response");
        let text = std::fs::read_to_string(&path).expect("read response document");

        assert!(path.starts_with(root.join(".restclient/responses")));
        assert!(path.to_string_lossy().ends_with(".httpresp"));
        assert!(text.starts_with("HTTP/1.1 200 OK\n"));
        assert!(text.contains("# duration: 123ms  size: 11B  request: login\n"));
        assert!(text.contains("Set-Cookie: ***\n"));
        assert!(text.contains("{\"ok\":true}"));
        assert!(!text.contains("top-secret"));
        std::fs::remove_dir_all(root).expect("remove temporary workspace");
    }

    #[test]
    fn keeps_only_the_last_n_files_per_label() {
        let root = temp_root();
        let max = 2;
        let mut paths = Vec::new();
        for _ in 0..4 {
            paths.push(
                DocumentPresenter
                    .write_response(&root, &settings(max), &record(None), "L1")
                    .expect("write response"),
            );
        }
        assert!(
            paths.windows(2).all(|pair| pair[0] != pair[1]),
            "back-to-back writes must not collide"
        );
        let directory = root.join(".restclient/responses");
        let files = std::fs::read_dir(&directory)
            .expect("read response directory")
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        assert_eq!(files.len(), max);
        assert!(files
            .iter()
            .all(|entry| entry.file_name().to_string_lossy().starts_with("L1-")));
        std::fs::remove_dir_all(root).expect("remove temporary workspace");
    }

    #[test]
    fn isolates_labels_and_reports_missing_workspace() {
        let root = temp_root();
        let path = DocumentPresenter
            .write_response(&root, &settings(5), &record(None), "../secret/name")
            .expect("write sanitized response");
        assert_eq!(
            path.parent(),
            Some(root.join(".restclient/responses").as_path())
        );
        assert!(path
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .starts_with("_secret_name-"));

        assert_eq!(
            DocumentPresenter.write_response(
                std::path::Path::new(""),
                &settings(5),
                &record(None),
                "login"
            ),
            Err(super::PresentError::NoWorkspace)
        );
        std::fs::remove_dir_all(root).expect("remove temporary workspace");
    }

    #[test]
    fn label_uses_name_or_one_based_line() {
        let source =
            "### login\n# @name login\nGET /one HTTP/1.1\n\n### other\nGET /two HTTP/1.1\n";
        let store = DocumentStore::new();
        let uri = tower_lsp_server::ls_types::Uri::from_file_path("/tmp/labels.http")
            .expect("valid file URI");
        store.open(&tower_lsp_server::ls_types::DidOpenTextDocumentParams {
            text_document: tower_lsp_server::ls_types::TextDocumentItem::new(
                uri.clone(),
                "http".to_owned(),
                1,
                source.to_owned(),
            ),
        });
        let snapshot = store.snapshot(&uri).expect("open document");
        let requests = parse_document(source)
            .items
            .into_iter()
            .filter_map(|item| match item {
                Item::Request(block) => Some(*block),
                _ => None,
            })
            .collect::<Vec<_>>();

        let snapshot = DocumentSnapshot::clone(&snapshot);
        assert_eq!(request_label(&snapshot, &requests[0]), "login");
        assert_eq!(request_label(&snapshot, &requests[1]), "L6");
    }
}
