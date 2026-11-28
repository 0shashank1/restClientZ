//! Versioned in-memory text documents with LSP incremental sync.
//!
//! The store is the only mutable document state in the server. Snapshots hand
//! pure parser/resolver code an immutable `&str` plus the matching `LineIndex`.

use std::{
    collections::HashMap,
    sync::{RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use restclient_syntax::{LineIndex, Span};
use tower_lsp_server::ls_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams, Position,
    Range, TextDocumentContentChangeEvent, TextDocumentItem, Uri,
};

use crate::position::{byte_span_to_lsp_range, lsp_range_to_byte_span};

/// An immutable view of one document at a specific version.
#[derive(Debug, Clone)]
pub struct DocumentSnapshot {
    version: i32,
    text: String,
    line_index: LineIndex,
}

impl DocumentSnapshot {
    /// The document version this snapshot was taken from.
    #[must_use]
    pub const fn version(&self) -> i32 {
        self.version
    }

    /// The full document text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The line index shared with the parser for byte↔UTF-16 conversion.
    #[must_use]
    pub const fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    /// Converts a byte offset into an LSP UTF-16 position.
    #[must_use]
    pub fn byte_to_position(&self, byte: usize) -> Position {
        byte_span_to_lsp_range(&self.line_index, &self.text, Span::new(byte, byte)).start
    }

    /// Converts a byte span into an LSP range.
    #[must_use]
    pub fn byte_range(&self, span: Span) -> Range {
        byte_span_to_lsp_range(&self.line_index, &self.text, span)
    }
}

#[derive(Debug, Clone)]
struct TextDocument {
    uri: Uri,
    version: i32,
    text: String,
    line_index: LineIndex,
}

impl TextDocument {
    fn from_item(item: &TextDocumentItem) -> Self {
        let line_index = LineIndex::new(&item.text);
        Self {
            uri: item.uri.clone(),
            version: item.version,
            text: item.text.clone(),
            line_index,
        }
    }

    fn apply_change(&mut self, change: &TextDocumentContentChangeEvent) {
        match change.range {
            Some(range) => {
                let span = lsp_range_to_byte_span(&self.line_index, &self.text, range);
                let start = span.start.min(span.end);
                let end = span.end;
                if self.text.is_char_boundary(start) && self.text.is_char_boundary(end) {
                    self.text.replace_range(start..end, &change.text);
                }
            }
            None => self.text.clone_from(&change.text),
        }
        self.line_index = LineIndex::new(&self.text);
    }

    fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            version: self.version,
            text: self.text.clone(),
            line_index: self.line_index.clone(),
        }
    }
}

/// concurrent, versioned map of open documents.
#[derive(Debug, Default)]
pub struct DocumentStore {
    documents: RwLock<HashMap<Uri, TextDocument>>,
}

impl DocumentStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a document opened by the client.
    pub fn open(&self, params: &DidOpenTextDocumentParams) {
        let document = TextDocument::from_item(&params.text_document);
        self.write().insert(document.uri.clone(), document);
    }

    /// Applies all content changes in order and updates the version.
    ///
    /// Returns `false` and does nothing when the document is not open.
    #[must_use]
    pub fn change(&self, params: &DidChangeTextDocumentParams) -> bool {
        let uri = &params.text_document.uri;
        let mut documents = self.write();
        let Some(document) = documents.get_mut(uri) else {
            return false;
        };
        for change in &params.content_changes {
            document.apply_change(change);
        }
        document.version = params.text_document.version;
        true
    }

    /// Removes a closed document. Returns `false` when it was not open.
    #[must_use]
    pub fn close(&self, params: &DidCloseTextDocumentParams) -> bool {
        self.write().remove(&params.text_document.uri).is_some()
    }

    /// Returns a snapshot of an open document.
    #[must_use]
    pub fn snapshot(&self, uri: &Uri) -> Option<DocumentSnapshot> {
        self.read().get(uri).map(TextDocument::snapshot)
    }

    /// Returns the current version of an open document.
    #[must_use]
    pub fn version(&self, uri: &Uri) -> Option<i32> {
        self.read().get(uri).map(|document| document.version)
    }

    fn read(&self) -> RwLockReadGuard<'_, HashMap<Uri, TextDocument>> {
        self.documents
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<Uri, TextDocument>> {
        self.documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use restclient_syntax::Span;
    use tower_lsp_server::ls_types::{
        DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
        Position, Range, TextDocumentContentChangeEvent, TextDocumentIdentifier, TextDocumentItem,
        Uri, VersionedTextDocumentIdentifier,
    };

    use super::DocumentStore;

    fn uri(name: &str) -> Uri {
        Uri::from_str(&format!("file:///tmp/{name}")).expect("valid file URI")
    }

    fn open(store: &DocumentStore, document_uri: &Uri, text: &str, version: i32) {
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                version,
                text.to_owned(),
            ),
        });
    }

    fn change(
        store: &DocumentStore,
        document_uri: &Uri,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
    ) -> bool {
        store.change(&DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: document_uri.clone(),
                version,
            },
            content_changes: changes,
        })
    }

    #[test]
    fn open_snapshot_and_close_manage_versions() {
        let store = DocumentStore::new();
        let document_uri = uri("open.http");
        open(&store, &document_uri, "GET /one HTTP/1.1\n", 3);

        let snapshot = store.snapshot(&document_uri).expect("open document");
        assert_eq!(snapshot.version(), 3);
        assert_eq!(snapshot.text(), "GET /one HTTP/1.1\n");
        assert_eq!(snapshot.line_index().line_count(), 2);
        assert_eq!(
            snapshot.byte_range(Span::new(0, 3)).start,
            Position::new(0, 0)
        );
        assert_eq!(
            snapshot.byte_range(Span::new(0, 3)).end,
            Position::new(0, 3)
        );

        assert!(store.close(&DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier {
                uri: document_uri.clone(),
            },
        }));
        assert!(store.snapshot(&document_uri).is_none());
        assert!(!store.close(&DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier { uri: document_uri },
        }));
    }

    #[test]
    fn incremental_changes_apply_in_order() {
        let store = DocumentStore::new();
        let document_uri = uri("incremental.http");
        open(&store, &document_uri, "GET /one HTTP/1.1\nHost: a\n", 1);

        assert!(change(
            &store,
            &document_uri,
            2,
            vec![TextDocumentContentChangeEvent {
                range: Some(Range::new(Position::new(0, 4), Position::new(0, 8))),
                range_length: None,
                text: "/two".to_owned(),
            }]
        ));
        assert!(change(
            &store,
            &document_uri,
            3,
            vec![TextDocumentContentChangeEvent {
                range: Some(Range::new(Position::new(1, 6), Position::new(1, 7))),
                range_length: None,
                text: "b".to_owned(),
            }]
        ));

        let snapshot = store.snapshot(&document_uri).expect("open document");
        assert_eq!(snapshot.version(), 3);
        assert_eq!(snapshot.text(), "GET /two HTTP/1.1\nHost: b\n");
    }

    #[test]
    fn full_change_replaces_document_and_unknown_changes_are_ignored() {
        let store = DocumentStore::new();
        let document_uri = uri("full.http");
        open(&store, &document_uri, "old", 1);

        assert!(change(
            &store,
            &document_uri,
            2,
            vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: "GET /new HTTP/1.1".to_owned(),
            }]
        ));
        assert_eq!(
            store.snapshot(&document_uri).expect("open document").text(),
            "GET /new HTTP/1.1"
        );

        let missing = uri("missing.http");
        assert!(!change(
            &store,
            &missing,
            9,
            vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: "ignored".to_owned(),
            }]
        ));
        assert!(store.snapshot(&missing).is_none());
    }

    #[test]
    fn out_of_bounds_and_emoji_edits_do_not_panic() {
        let store = DocumentStore::new();
        let document_uri = uri("emoji.http");
        open(&store, &document_uri, "a😀b\r\nsecond", 1);

        assert!(change(
            &store,
            &document_uri,
            2,
            vec![
                TextDocumentContentChangeEvent {
                    range: Some(Range::new(Position::new(99, 99), Position::new(99, 99))),
                    range_length: None,
                    text: "!".to_owned(),
                },
                TextDocumentContentChangeEvent {
                    range: Some(Range::new(Position::new(u32::MAX, 0), Position::new(0, 0))),
                    range_length: None,
                    text: "?".to_owned(),
                },
                TextDocumentContentChangeEvent {
                    range: Some(Range::new(Position::new(0, 3), Position::new(0, 4))),
                    range_length: None,
                    text: "X".to_owned(),
                },
            ]
        ));

        let snapshot = store.snapshot(&document_uri).expect("open document");
        assert_eq!(snapshot.text(), "?aXb\r\nsecond!");
        assert_eq!(snapshot.version(), 2);
        assert_eq!(snapshot.byte_to_position(3), Position::new(0, 3));
    }
}
