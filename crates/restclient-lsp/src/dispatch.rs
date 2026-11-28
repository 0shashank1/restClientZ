//! Parsing and request selection for `workspace/executeCommand`.
//!
//! Argument shapes are part of the code-lens contract (D-060): lens commands
//! send exactly one JSON object. Every rejection uses a fixed message so a
//! malformed request cannot echo document values into an error response.

use std::str::FromStr;

use restclient_syntax::{parse_document, RequestBlock};
use serde_json::Value;
use tower_lsp_server::{jsonrpc::Error, ls_types::Uri};

use crate::{
    commands::{
        CANCEL, CLEAR_COOKIES, CLEAR_HISTORY, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND, SEND_ALL,
        SWITCH_ENVIRONMENT,
    },
    DocumentSnapshot,
};

/// How one command identifies a request in a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    /// Zero-based position in source order, as emitted by the Send lens.
    Index(usize),
    /// One-based line number, matching Zed's `$ZED_ROW` and the cURL lens.
    Line(u32),
}

/// A validated `workspace/executeCommand` request.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandRequest {
    /// Sends one selected request.
    Send {
        /// Document URI from the lens arguments.
        uri: String,
        /// Request selection from the lens arguments.
        selector: Selector,
    },
    /// Sends every request in a document, in source order.
    SendAll {
        /// Document URI from the lens arguments.
        uri: String,
    },
    /// Cancels an in-flight send by its deterministic id.
    Cancel {
        /// Cancellation id from the lens arguments.
        id: String,
    },
    /// Prepares one request and returns a redacted cURL command.
    CopyAsCurl {
        /// Document URI from the lens arguments.
        uri: String,
        /// Request selection from the lens arguments.
        selector: Selector,
    },
    /// Looks up the cached response for one request.
    OpenLastResponse {
        /// Document URI from the lens arguments.
        uri: String,
        /// Zero-based request index from the lens arguments.
        index: usize,
    },
    /// Selects one configured environment by name.
    SwitchEnvironment {
        /// Environment name; no variable values are ever included.
        name: String,
    },
    /// Clears the shared native cookie jar.
    ClearCookies,
    /// Clears cached response records.
    ClearHistory,
}

/// Parses one command and its arguments.
///
/// # Errors
///
/// Returns a fixed `-32601` error for unknown or unadvertised commands and a
/// fixed `-32602` error for malformed arguments. Neither includes user values.
pub fn parse_command(command: &str, arguments: &[Value]) -> Result<CommandRequest, Error> {
    match command {
        CLEAR_COOKIES | CLEAR_HISTORY => {
            if !arguments.is_empty() {
                return Err(Error::invalid_params("expected no arguments"));
            }
            if command == CLEAR_COOKIES {
                Ok(CommandRequest::ClearCookies)
            } else {
                Ok(CommandRequest::ClearHistory)
            }
        }
        SWITCH_ENVIRONMENT => {
            let [Value::Object(object)] = arguments else {
                return Err(Error::invalid_params("expected one arguments object"));
            };
            if object.len() != 1 {
                return Err(Error::invalid_params("expected only a name"));
            }
            let Some(name) = object.get("name").and_then(Value::as_str) else {
                return Err(Error::invalid_params("name must be a non-empty string"));
            };
            if name.is_empty() {
                return Err(Error::invalid_params("name must be a non-empty string"));
            }
            Ok(CommandRequest::SwitchEnvironment {
                name: name.to_owned(),
            })
        }
        SEND | SEND_ALL | CANCEL | COPY_AS_CURL | OPEN_LAST_RESPONSE => {
            let [Value::Object(object)] = arguments else {
                return Err(Error::invalid_params("expected one arguments object"));
            };
            match command {
                SEND | COPY_AS_CURL => {
                    let uri = parse_uri(object)?;
                    let selector = parse_selector(object)?;
                    if command == SEND {
                        Ok(CommandRequest::Send { uri, selector })
                    } else {
                        Ok(CommandRequest::CopyAsCurl { uri, selector })
                    }
                }
                SEND_ALL => Ok(CommandRequest::SendAll {
                    uri: parse_uri(object)?,
                }),
                CANCEL => {
                    let Some(id) = object.get("id").and_then(Value::as_str) else {
                        return Err(Error::invalid_params("id must be a non-empty string"));
                    };
                    if id.is_empty() {
                        return Err(Error::invalid_params("id must be a non-empty string"));
                    }
                    Ok(CommandRequest::Cancel { id: id.to_owned() })
                }
                OPEN_LAST_RESPONSE => {
                    let uri = parse_uri(object)?;
                    let index = object
                        .get("requestIndex")
                        .and_then(Value::as_u64)
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or_else(|| Error::invalid_params("requestIndex must be a usize"))?;
                    Ok(CommandRequest::OpenLastResponse { uri, index })
                }
                _ => Err(Error::method_not_found()),
            }
        }
        _ => Err(Error::method_not_found()),
    }
}

fn parse_uri(object: &serde_json::Map<String, Value>) -> Result<String, Error> {
    let Some(uri) = object.get("uri").and_then(Value::as_str) else {
        return Err(Error::invalid_params("uri must be a string"));
    };
    Uri::from_str(uri).map_err(|_| Error::invalid_params("uri must be a valid URI"))?;
    Ok(uri.to_owned())
}

fn parse_selector(object: &serde_json::Map<String, Value>) -> Result<Selector, Error> {
    let index = object.get("requestIndex");
    let line = object.get("line");
    match (index, line) {
        (Some(index), None) => {
            let index = index
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| Error::invalid_params("requestIndex must be a usize"))?;
            Ok(Selector::Index(index))
        }
        (None, Some(line)) => {
            let line = line
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| Error::invalid_params("line must be a positive integer"))?;
            Ok(Selector::Line(line))
        }
        (Some(_), Some(_)) => Err(Error::invalid_params("expected one request selector")),
        (None, None) => Err(Error::invalid_params("missing request selector")),
    }
}

/// Resolves a selector against a snapshot and returns its index and a clone
/// of the request block, so the caller can move it into a spawned task.
///
/// # Errors
///
/// Returns a fixed `-32602` error when no request matches.
pub fn select_request(
    snapshot: &DocumentSnapshot,
    selector: Selector,
) -> Result<(usize, RequestBlock), Error> {
    let document = parse_document(snapshot.text());
    match selector {
        Selector::Index(index) => document
            .requests()
            .nth(index)
            .cloned()
            .map(|block| (index, block))
            .ok_or_else(|| Error::invalid_params("request index is out of range")),
        Selector::Line(line) => document
            .requests()
            .enumerate()
            .find(|(_, request)| {
                snapshot.byte_to_position(request.method.span.start).line + 1 == line
            })
            .map(|(index, request)| (index, request.clone()))
            .ok_or_else(|| Error::invalid_params("no request starts on that line")),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use std::str::FromStr;

    use serde_json::json;
    use tower_lsp_server::ls_types::{DidOpenTextDocumentParams, TextDocumentItem, Uri};

    use super::{parse_command, select_request, CommandRequest, Selector};
    use crate::{
        commands::{
            CANCEL, CLEAR_COOKIES, CLEAR_HISTORY, COPY_AS_CURL, OPEN_LAST_RESPONSE, SEND, SEND_ALL,
            SWITCH_ENVIRONMENT,
        },
        DocumentSnapshot, DocumentStore,
    };

    const URI: &str = "file:///tmp/dispatch.http";

    fn snapshot(text: &str) -> DocumentSnapshot {
        let store = DocumentStore::new();
        let uri = Uri::from_str(URI).expect("valid file URI");
        store.open(&DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                uri.clone(),
                "http".to_owned(),
                1,
                text.to_owned(),
            ),
        });
        store.snapshot(&uri).expect("open document")
    }

    #[test]
    fn parses_all_advertised_command_shapes() {
        assert_eq!(
            parse_command(SEND, &[json!({"uri": URI, "requestIndex": 2})]),
            Ok(CommandRequest::Send {
                uri: URI.to_owned(),
                selector: Selector::Index(2)
            })
        );
        assert_eq!(
            parse_command(SEND, &[json!({"uri": URI, "line": 4})]),
            Ok(CommandRequest::Send {
                uri: URI.to_owned(),
                selector: Selector::Line(4)
            })
        );
        assert_eq!(
            parse_command(SEND_ALL, &[json!({"uri": URI})]),
            Ok(CommandRequest::SendAll {
                uri: URI.to_owned()
            })
        );
        assert_eq!(
            parse_command(CANCEL, &[json!({"id": "file:///x.http#0"})]),
            Ok(CommandRequest::Cancel {
                id: "file:///x.http#0".to_owned()
            })
        );
        assert_eq!(
            parse_command(COPY_AS_CURL, &[json!({"uri": URI, "line": 2})]),
            Ok(CommandRequest::CopyAsCurl {
                uri: URI.to_owned(),
                selector: Selector::Line(2)
            })
        );
        assert_eq!(
            parse_command(
                OPEN_LAST_RESPONSE,
                &[json!({"uri": URI, "requestIndex": 1})]
            ),
            Ok(CommandRequest::OpenLastResponse {
                uri: URI.to_owned(),
                index: 1
            })
        );
        assert_eq!(
            parse_command(SWITCH_ENVIRONMENT, &[json!({"name": "dev"})]),
            Ok(CommandRequest::SwitchEnvironment {
                name: "dev".to_owned()
            })
        );
        assert_eq!(
            parse_command(CLEAR_COOKIES, &[]),
            Ok(CommandRequest::ClearCookies)
        );
        assert_eq!(
            parse_command(CLEAR_HISTORY, &[]),
            Ok(CommandRequest::ClearHistory)
        );
    }

    #[test]
    fn malformed_arguments_use_fixed_invalid_params_codes() {
        let cases = [
            (SEND, vec![json!({"requestIndex": 0})]),
            (SEND, vec![json!({"uri": URI})]),
            (
                SEND,
                vec![json!({"uri": URI, "requestIndex": 0, "line": 1})],
            ),
            (SEND, vec![json!({"uri": URI, "line": 0})]),
            (SEND, vec![json!({"uri": "not a uri", "line": 1})]),
            (SEND, vec![json!({"uri": URI, "line": -1})]),
            (CANCEL, vec![json!({"id": ""})]),
            (SEND_ALL, vec![]),
            (SEND_ALL, vec![json!({"uri": URI}), json!({})]),
            (OPEN_LAST_RESPONSE, vec![json!({"uri": URI})]),
            (SWITCH_ENVIRONMENT, vec![]),
            (SWITCH_ENVIRONMENT, vec![json!({})]),
            (SWITCH_ENVIRONMENT, vec![json!({"name": ""})]),
            (SWITCH_ENVIRONMENT, vec![json!({"name": 1})]),
            (
                SWITCH_ENVIRONMENT,
                vec![json!({"name": "dev-secret", "uri": URI})],
            ),
            (CLEAR_COOKIES, vec![json!({})]),
            (CLEAR_HISTORY, vec![json!({"uri": URI})]),
        ];
        for (command, arguments) in cases {
            let error = parse_command(command, &arguments).expect_err("invalid arguments");
            assert_eq!(error.code.code(), -32602, "{command} {arguments:?}");
            assert!(!error.message.contains(URI));
            assert!(!error.message.contains("dev-secret"));
        }
    }

    #[test]
    fn unknown_commands_are_method_not_found() {
        for (command, arguments) in [
            ("nope", vec![json!({"uri": URI, "line": 1})]),
            ("restclient.unknown", vec![]),
        ] {
            let error = parse_command(command, &arguments).expect_err("unknown");
            assert_eq!(error.code.code(), -32601);
            assert!(!error.message.contains(command));
        }
    }

    #[test]
    fn selectors_resolve_index_and_one_based_line() {
        let snapshot = snapshot("### one\nGET /one HTTP/1.1\n\n### two\nPOST /two HTTP/1.1\n");
        let (index, block) = select_request(&snapshot, Selector::Index(1)).expect("second request");
        assert_eq!(index, 1);
        assert_eq!(block.method.value.name(), "POST");

        let (line_index, block) = select_request(&snapshot, Selector::Line(5)).expect("line 5");
        assert_eq!(line_index, 1);
        assert_eq!(block.method.value.name(), "POST");
    }

    #[test]
    fn out_of_range_selectors_return_fixed_errors() {
        let snapshot = snapshot("GET /one HTTP/1.1\n");
        assert_eq!(
            select_request(&snapshot, Selector::Index(3))
                .expect_err("no third request")
                .code
                .code(),
            -32602
        );
        assert_eq!(
            select_request(&snapshot, Selector::Line(7))
                .expect_err("no request on line 7")
                .code
                .code(),
            -32602
        );
    }
}
