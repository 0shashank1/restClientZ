//! Definition, references and rename for file variables and `@name` requests (M8-T4).
//!
//! All occurrences are collected in source order, so duplicate declarations
//! are handled deterministically: definition targets the first declaration,
//! references and rename include every occurrence in byte-span order. Every
//! range is converted through [`DocumentSnapshot::byte_range`] and therefore
//! uses LSP UTF-16 units.

use std::collections::HashMap;

use restclient_core::parse_request_variable;
use restclient_syntax::Span;
use tower_lsp_server::ls_types::{
    GotoDefinitionResponse, Location, Position, PrepareRenameResponse, TextEdit, Uri, WorkspaceEdit,
};

use crate::{
    completion::{is_identifier, request_name},
    position::from_lsp_position,
    DocumentSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SymbolKind {
    FileVariable,
    RequestName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Occurrence {
    kind: SymbolKind,
    name: String,
    span: Span,
    declaration: bool,
}

fn push_occurrence(
    occurrences: &mut Vec<Occurrence>,
    kind: SymbolKind,
    name: &str,
    start: usize,
    declaration: bool,
) {
    occurrences.push(Occurrence {
        kind,
        name: name.to_owned(),
        span: Span::new(start, start + name.len()),
        declaration,
    });
}

fn scan_line(occurrences: &mut Vec<Occurrence>, line: &str, offset: usize) {
    let trimmed = line.trim();
    let leading = line.len() - trimmed.len();

    if let Some(declaration) = trimmed.strip_prefix('@') {
        if let Some((name, _)) = declaration.split_once('=') {
            let name = name.trim();
            if is_identifier(name) {
                let index = trimmed.find(name).unwrap_or(0);
                push_occurrence(
                    occurrences,
                    SymbolKind::FileVariable,
                    name,
                    offset + leading + index,
                    true,
                );
            }
        }
    } else if let Some(name) = request_name(trimmed) {
        let index = trimmed.find(name).unwrap_or(0);
        push_occurrence(
            occurrences,
            SymbolKind::RequestName,
            name,
            offset + leading + index,
            true,
        );
    }

    let mut search = 0;
    while let Some(relative) = line.get(search..).and_then(|rest| rest.find("{{")) {
        let open = search + relative;
        let Some(close) = line
            .get(open + 2..)
            .and_then(|rest| rest.find("}}"))
            .map(|relative| open + 2 + relative)
        else {
            break;
        };
        let escaped = open > 0 && line.as_bytes().get(open - 1) == Some(&b'\\');
        if !escaped {
            let raw = &line[open + 2..close];
            let expression = raw.trim();
            let inner = open + 2 + (raw.len() - raw.trim_start().len());
            if let Ok(variable) = parse_request_variable(expression) {
                let (restclient_core::RequestVariable::ResponseStatus { name: owner }
                | restclient_core::RequestVariable::Header { name: owner, .. }
                | restclient_core::RequestVariable::Body { name: owner, .. }) = variable
                else {
                    continue;
                };
                push_occurrence(
                    occurrences,
                    SymbolKind::RequestName,
                    &owner,
                    offset + inner,
                    false,
                );
            } else if !expression.starts_with('$') && is_identifier(expression) {
                push_occurrence(
                    occurrences,
                    SymbolKind::FileVariable,
                    expression,
                    offset + inner,
                    false,
                );
            }
        }
        search = close + 2;
    }
}

fn occurrences(source: &str) -> Vec<Occurrence> {
    let mut found = Vec::new();
    let mut offset = 0;
    for raw in source.split_inclusive('\n') {
        let line = raw
            .strip_suffix('\n')
            .map_or(raw, |line| line.strip_suffix('\r').unwrap_or(line));
        scan_line(&mut found, line, offset);
        offset += raw.len();
    }
    found
}

fn cursor_byte(snapshot: &DocumentSnapshot, position: Position) -> usize {
    snapshot
        .line_index()
        .position_to_byte(snapshot.text(), from_lsp_position(position))
}

fn target(all: &[Occurrence], cursor: usize) -> Option<&Occurrence> {
    all.iter()
        .find(|occurrence| occurrence.span.start <= cursor && cursor <= occurrence.span.end)
}

fn matching<'a>(all: &'a [Occurrence], selected: &Occurrence) -> Vec<&'a Occurrence> {
    all.iter()
        .filter(|occurrence| occurrence.kind == selected.kind && occurrence.name == selected.name)
        .collect()
}

fn location(snapshot: &DocumentSnapshot, uri: &Uri, occurrence: &Occurrence) -> Location {
    Location::new(uri.clone(), snapshot.byte_range(occurrence.span))
}

/// Returns the first declaration for the symbol under `position`.
#[must_use]
pub fn definition_at(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    position: Position,
) -> Option<GotoDefinitionResponse> {
    let all = occurrences(snapshot.text());
    let selected = target(&all, cursor_byte(snapshot, position))?;
    let declaration = matching(&all, selected)
        .into_iter()
        .find(|occurrence| occurrence.declaration)?;
    Some(GotoDefinitionResponse::Scalar(location(
        snapshot,
        uri,
        declaration,
    )))
}

/// Returns every occurrence of the symbol under `position` in source order.
#[must_use]
pub fn references_at(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    position: Position,
    include_declaration: bool,
) -> Option<Vec<Location>> {
    let all = occurrences(snapshot.text());
    let selected = target(&all, cursor_byte(snapshot, position))?;
    Some(
        matching(&all, selected)
            .into_iter()
            .filter(|occurrence| include_declaration || !occurrence.declaration)
            .map(|occurrence| location(snapshot, uri, occurrence))
            .collect(),
    )
}

/// Returns the range and placeholder for a renameable symbol.
#[must_use]
pub fn prepare_rename_at(
    snapshot: &DocumentSnapshot,
    position: Position,
) -> Option<PrepareRenameResponse> {
    let all = occurrences(snapshot.text());
    let selected = target(&all, cursor_byte(snapshot, position))?;
    Some(PrepareRenameResponse::RangeWithPlaceholder {
        range: snapshot.byte_range(selected.span),
        placeholder: selected.name.clone(),
    })
}

/// Returns `true` when `name` is a valid file-variable or `@name` identifier.
#[must_use]
pub fn is_valid_rename(name: &str) -> bool {
    is_identifier(name)
}

/// Builds a single-document workspace edit renaming every occurrence.
#[must_use]
pub fn rename_at(
    snapshot: &DocumentSnapshot,
    uri: &Uri,
    position: Position,
    new_name: &str,
) -> Option<WorkspaceEdit> {
    if !is_valid_rename(new_name) {
        return None;
    }
    let all = occurrences(snapshot.text());
    let selected = target(&all, cursor_byte(snapshot, position))?;
    let edits = matching(&all, selected)
        .into_iter()
        .map(|occurrence| TextEdit::new(snapshot.byte_range(occurrence.span), new_name.to_owned()))
        .collect();
    Some(WorkspaceEdit {
        changes: Some(HashMap::from([(uri.clone(), edits)])),
        ..WorkspaceEdit::default()
    })
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)]
mod tests {
    use std::str::FromStr;

    use tower_lsp_server::ls_types::{
        DidOpenTextDocumentParams, GotoDefinitionResponse, Position, PrepareRenameResponse,
        TextDocumentItem, Uri,
    };

    use super::{definition_at, prepare_rename_at, references_at, rename_at};
    use crate::DocumentStore;

    const URI: &str = "file:///tmp/navigation.http";
    const SOURCE: &str = concat!(
        "@host = https://example.test\n",
        "@token = \"😀\"\n",
        "### login\n",
        "# @name login\n",
        "GET {{host}}/login HTTP/1.1\n",
        "X-Note: 😀 {{token}}\n",
        "X-Trace: {{login.response.status}}\n",
    );

    fn snapshot() -> crate::DocumentSnapshot {
        let store = DocumentStore::new();
        let uri = Uri::from_str(URI).expect("valid uri");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "http".into(),
                version: 1,
                text: SOURCE.into(),
            },
        });
        store.snapshot(&uri).expect("open document")
    }

    #[test]
    fn definition_finds_declaration_from_reference() {
        let snapshot = snapshot();
        let uri = Uri::from_str(URI).expect("valid uri");
        let response = definition_at(&snapshot, &uri, Position::new(5, 15))
            .expect("definition from token reference");
        let GotoDefinitionResponse::Scalar(location) = response else {
            panic!("expected a scalar location");
        };
        assert_eq!(location.range.start.line, 1);
        assert_eq!(location.range.start.character, 1);
        assert_eq!(location.range.end.character, 6);
    }

    #[test]
    fn references_follow_include_declaration() {
        let snapshot = snapshot();
        let uri = Uri::from_str(URI).expect("valid uri");
        let with = references_at(&snapshot, &uri, Position::new(1, 3), true)
            .expect("references from declaration");
        assert_eq!(with.len(), 2);
        let without = references_at(&snapshot, &uri, Position::new(1, 3), false)
            .expect("references without declaration");
        assert_eq!(without.len(), 1);
        assert_eq!(without[0].range.start.line, 5);
        assert_eq!(without[0].range.start.character, 13);
        assert_eq!(without[0].range.end.character, 18);
    }

    #[test]
    fn request_name_references_ignore_other_symbols() {
        let snapshot = snapshot();
        let uri = Uri::from_str(URI).expect("valid uri");
        let locations = references_at(&snapshot, &uri, Position::new(6, 14), true)
            .expect("references from request variable");
        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0].range.start.line, 3);
        assert_eq!(locations[1].range.start.line, 6);
    }

    #[test]
    fn prepare_rename_uses_utf16_ranges() {
        let snapshot = snapshot();
        let Some(PrepareRenameResponse::RangeWithPlaceholder { range, placeholder }) =
            prepare_rename_at(&snapshot, Position::new(5, 15))
        else {
            panic!("expected a rename range");
        };
        assert_eq!(range.start, Position::new(5, 13));
        assert_eq!(range.end, Position::new(5, 18));
        assert_eq!(placeholder, "token");
    }

    #[test]
    fn rename_edits_every_occurrence() {
        let snapshot = snapshot();
        let uri = Uri::from_str(URI).expect("valid uri");
        let edit = rename_at(&snapshot, &uri, Position::new(1, 3), "apiToken")
            .expect("rename workspace edit");
        let changes = edit.changes.expect("uri-keyed changes");
        let edits = changes.get(&uri).expect("uri has edits");
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].new_text, "apiToken");
        assert_eq!(edits[1].range.start, Position::new(5, 13));
        assert_eq!(changes.len(), 1);
    }

    #[test]
    fn duplicate_declarations_are_handled_deterministically() {
        let store = DocumentStore::new();
        let uri = Uri::from_str(URI).expect("valid uri");
        let source = "@host = https://one.test\n@host = https://two.test\nGET {{host}}\n";
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "http".into(),
                version: 1,
                text: source.into(),
            },
        });
        let document = store.snapshot(&uri).expect("open document");

        let GotoDefinitionResponse::Scalar(location) =
            definition_at(&document, &uri, Position::new(2, 8)).expect("definition")
        else {
            panic!("expected a scalar location");
        };
        assert_eq!(location.range.start.line, 0);

        let edit = rename_at(&document, &uri, Position::new(2, 8), "server")
            .expect("rename workspace edit");
        let changes = edit.changes.expect("uri-keyed changes");
        let edits = changes.get(&uri).expect("uri has edits");
        assert_eq!(edits.len(), 3);
        assert_eq!(edits[0].range.start.line, 0);
        assert_eq!(edits[1].range.start.line, 1);
        assert_eq!(edits[2].range.start.line, 2);
    }

    #[test]
    fn non_symbols_and_invalid_names_are_rejected() {
        let snapshot = snapshot();
        let uri = Uri::from_str(URI).expect("valid uri");
        assert!(definition_at(&snapshot, &uri, Position::new(4, 0)).is_none());
        assert!(prepare_rename_at(&snapshot, Position::new(4, 0)).is_none());
        assert!(rename_at(&snapshot, &uri, Position::new(1, 3), "a b").is_none());
    }
}
