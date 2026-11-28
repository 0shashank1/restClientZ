//! Document symbols for the `.http` outline.

use restclient_syntax::{parse_document, Span, Template, TemplatePart};
use tower_lsp_server::ls_types::{DocumentSymbol, SymbolKind};

use crate::DocumentSnapshot;

/// Builds one symbol per request, in source order.
///
/// Named requests use their `# @name`; unnamed requests use `METHOD /path`.
/// Ranges are converted through the snapshot's [`restclient_syntax::LineIndex`],
/// so `character` values count UTF-16 code units.
#[must_use]
#[allow(deprecated)] // ls-types 0.0.6 still exposes the legacy `deprecated` field
pub fn document_symbols(snapshot: &DocumentSnapshot) -> Vec<DocumentSymbol> {
    let document = parse_document(snapshot.text());
    document
        .requests()
        .map(|request| {
            let name = request.name.as_ref().map_or_else(
                || {
                    let target = template_preview(&request.target.value);
                    if target.is_empty() {
                        request.method.value.name().to_owned()
                    } else {
                        format!("{} {}", request.method.value.name(), target)
                    }
                },
                |name| name.value.clone(),
            );
            let selection = match &request.name {
                Some(name) => name.span,
                None => Span::new(
                    request.method.span.start.min(request.target.span.start),
                    request.method.span.end.max(request.target.span.end),
                ),
            };
            DocumentSymbol {
                name,
                detail: Some(request.method.value.name().to_owned()),
                kind: SymbolKind::METHOD,
                tags: None,
                deprecated: None,
                range: snapshot.byte_range(request.span),
                selection_range: snapshot.byte_range(selection),
                children: None,
            }
        })
        .collect()
}

fn template_preview(template: &Template) -> String {
    let mut text = String::new();
    for part in &template.parts {
        match part {
            TemplatePart::Text(fragment) => text.push_str(fragment),
            TemplatePart::Variable(variable) => {
                text.push_str("{{");
                text.push_str(&variable.expression);
                text.push_str("}}");
            }
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use tower_lsp_server::ls_types::{
        DidOpenTextDocumentParams, Position, SymbolKind, TextDocumentItem, Uri,
    };

    use super::document_symbols;
    use crate::{DocumentSnapshot, DocumentStore};

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let document_uri = Uri::from_str("file:///tmp/symbols.http").expect("valid file URI");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&document_uri).expect("open document")
    }

    fn names(symbols: &[tower_lsp_server::ls_types::DocumentSymbol]) -> Vec<String> {
        symbols.iter().map(|symbol| symbol.name.clone()).collect()
    }

    #[test]
    fn named_and_unnamed_requests_become_symbols() {
        let text = "###\n# @name login\nPOST https://a😀/login HTTP/1.1\nContent-Type: application/json\n\n{}\n\n###\nGET /health😀 HTTP/1.1\n";
        let symbols = document_symbols(&snapshot(text));

        assert_eq!(names(&symbols), vec!["login", "GET /health😀"]);
        assert!(symbols
            .iter()
            .all(|symbol| symbol.kind == SymbolKind::METHOD));
        assert_eq!(symbols[0].detail.as_deref(), Some("POST"));
        assert_eq!(symbols[1].detail.as_deref(), Some("GET"));

        assert_eq!(symbols[0].selection_range.start, Position::new(1, 8));
        assert_eq!(symbols[0].selection_range.end, Position::new(1, 13));
        assert!(symbols[0].selection_range.start >= symbols[0].range.start);
        assert!(symbols[0].selection_range.end <= symbols[0].range.end);

        // The parser's target span ends after the whitespace before the
        // explicit version; the emoji occupies two UTF-16 code units.
        assert_eq!(symbols[1].selection_range.start, Position::new(8, 0));
        assert_eq!(symbols[1].selection_range.end, Position::new(8, 13));
    }

    #[test]
    fn empty_document_has_no_symbols() {
        assert_eq!(document_symbols(&snapshot("")), Vec::new());
    }

    #[test]
    fn file_variables_are_not_symbols() {
        assert_eq!(
            document_symbols(&snapshot("@host = https://example.test\n")),
            Vec::new()
        );
    }

    #[test]
    fn crlf_blocks_produce_one_symbol_each() {
        let symbols = document_symbols(&snapshot(
            "###\r\nGET /one HTTP/1.1\r\n\r\n###\r\nPOST /two HTTP/1.1\r\n\r\n",
        ));
        assert_eq!(names(&symbols), vec!["GET /one", "POST /two"]);
        assert!(symbols[0].range.end.line <= symbols[1].range.start.line);
    }

    #[test]
    fn variable_targets_keep_expression_text_without_values() {
        let secret = "sup3r-secret";
        let symbols = document_symbols(&snapshot(&format!(
            "@token = {secret}\nGET /{{{{token}}}} HTTP/1.1\n"
        )));
        assert_eq!(names(&symbols), vec!["GET /{{token}}"]);
        assert!(symbols.iter().all(|symbol| !symbol.name.contains(secret)));
    }
}
