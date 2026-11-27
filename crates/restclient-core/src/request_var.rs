//! Request variables: `{{login.response.body.$.token}}` and friends.
//!
//! Expressions are parsed once into a [`RequestVariable`], then evaluated
//! lazily against a [`ResponseStore`]. A request that has not run produces
//! [`ResolveError::NotYetExecuted`] rather than a partial value.
//!
//! Body selectors starting with `$` are `JSONPath`; everything else is an
//! `XPath` 1.0 expression (see [`BodySelector::XPath`] for the supported
//! semantics). `*` selects the whole body unchanged.

use serde_json::Value;
use serde_json_path::JsonPath;
use xmloxide::xpath::{evaluate, parser, XPathNode, XPathValue};
use xmloxide::Document;

use crate::{ResolveError, ResolvedValue, ResponseSnapshot, ResponseStore, Sensitivity};

/// Which part of a saved request/response pair is being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Side {
    /// Data captured from the request that was sent.
    Request,
    /// Data captured from the response that was received.
    Response,
}

/// How to select a value from a captured body.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BodySelector {
    /// The entire body, unchanged.
    Whole,
    /// A RFC 9535 `JSONPath` expression, including the leading `$`.
    JsonPath(String),
    /// An `XPath` 1.0 expression, for example `//item/@id`.
    ///
    /// `XPath` is parsed and validated once when the request variable is
    /// parsed, then evaluated lazily against the XML body. Absolute paths
    /// (starting with `/` or `//`) are evaluated from the document root;
    /// other expressions use the root element as their context node.
    /// Node-set matches are returned in document order and joined with
    /// commas: elements and text nodes contribute their text content,
    /// attributes their value. String, number and boolean results use the
    /// `XPath` 1.0 string conversion.
    XPath(String),
}

/// A parsed request-variable expression.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RequestVariable {
    /// `<name>.response.status`.
    ResponseStatus {
        /// Request name from `# @name`.
        name: String,
    },
    /// `<name>.(request|response).headers.<header>`.
    Header {
        /// Request name from `# @name`.
        name: String,
        /// Which side of the exchange to read.
        side: Side,
        /// Header name, matched case-insensitively.
        header: String,
    },
    /// `<name>.(request|response).body` or `.body.<selector>`.
    Body {
        /// Request name from `# @name`.
        name: String,
        /// Which side of the exchange to read.
        side: Side,
        /// Selector applied to the body.
        selector: BodySelector,
    },
}

/// Parses a request-variable expression.
///
/// # Errors
///
/// Returns [`ResolveError::InvalidExpression`] for an unknown shape and
/// [`ResolveError::InvalidPath`] for an invalid `JSONPath` or `XPath`.
pub fn parse_request_variable(expression: &str) -> Result<RequestVariable, ResolveError> {
    let (name, side, tail) = split_side(expression)?;
    if name.is_empty() || tail.is_empty() {
        return Err(invalid(
            expression,
            "expected <name>.request|response.<field>",
        ));
    }

    let variable = match side {
        Side::Response if tail == "status" || tail == "statusCode" => {
            RequestVariable::ResponseStatus { name }
        }
        Side::Response | Side::Request if tail == "body" => RequestVariable::Body {
            name,
            side,
            selector: BodySelector::Whole,
        },
        _ if let Some(header) = tail.strip_prefix("headers.") => {
            if header.is_empty() {
                return Err(invalid(expression, "header name is empty"));
            }
            RequestVariable::Header {
                name,
                side,
                header: header.to_owned(),
            }
        }
        _ if let Some(path) = tail.strip_prefix("body.") => RequestVariable::Body {
            name,
            side,
            selector: parse_selector(path, expression)?,
        },
        _ => return Err(invalid(expression, "unknown request-variable field")),
    };
    Ok(variable)
}

/// Returns true when an expression has request-variable syntax.
///
/// The resolver uses this to route `{{login.response.body.$.token}}` to the
/// lazy store lookup before trying file variables and environments.
#[must_use]
pub(crate) fn is_request_variable(expression: &str) -> bool {
    expression.contains(".response.") || expression.contains(".request.")
}

/// Resolves a parsed request variable against the response store.
///
/// # Errors
///
/// Returns [`ResolveError::NotYetExecuted`] when the named request has not
/// been run, and other typed errors for bad paths or missing headers.
pub fn resolve_request_variable(
    variable: &RequestVariable,
    store: &ResponseStore,
) -> Result<ResolvedValue, ResolveError> {
    let name = match variable {
        RequestVariable::ResponseStatus { name }
        | RequestVariable::Header { name, .. }
        | RequestVariable::Body { name, .. } => name,
    };
    let (request, response) = store
        .get(name)
        .ok_or_else(|| ResolveError::NotYetExecuted { name: name.clone() })?;

    let (text, field) = match variable {
        RequestVariable::ResponseStatus { .. } => (response.status().to_string(), "status"),
        RequestVariable::Header { side, header, .. } => {
            let snapshot = snapshot(*side, request, response);
            let value = found_or_error(snapshot.header(header), header)?;
            (value, header.as_str())
        }
        RequestVariable::Body { side, selector, .. } => {
            let snapshot = snapshot(*side, request, response);
            match selector {
                BodySelector::Whole => (snapshot.body().to_owned(), "body"),
                BodySelector::JsonPath(path) => {
                    let value = json_path_value(path, snapshot.body())?;
                    (value, path.as_str())
                }
                BodySelector::XPath(path) => {
                    let value = xpath_value(path, snapshot.body())?;
                    (value, path.as_str())
                }
            }
        }
    };

    let sensitivity = most_sensitive(name, field);
    Ok(ResolvedValue::new(text, sensitivity))
}

fn split_side(expression: &str) -> Result<(String, Side, &str), ResolveError> {
    if let Some((name, tail)) = expression.split_once(".response.") {
        return Ok((name.to_owned(), Side::Response, tail));
    }
    if let Some((name, tail)) = expression.split_once(".request.") {
        return Ok((name.to_owned(), Side::Request, tail));
    }
    Err(invalid(expression, "expected .response. or .request."))
}

fn parse_selector(path: &str, expression: &str) -> Result<BodySelector, ResolveError> {
    if path == "*" {
        return Ok(BodySelector::Whole);
    }
    if path.is_empty() {
        return Err(invalid(expression, "body path is empty"));
    }
    if path.starts_with('$') {
        JsonPath::parse(path).map_err(|error| ResolveError::InvalidPath {
            kind: "JSONPath",
            path: path.to_owned(),
            detail: error.to_string(),
        })?;
        return Ok(BodySelector::JsonPath(path.to_owned()));
    }
    parser::parse(path).map_err(|error| ResolveError::InvalidPath {
        kind: "XPath",
        path: path.to_owned(),
        detail: error.to_string(),
    })?;
    Ok(BodySelector::XPath(path.to_owned()))
}

fn found_or_error(value: Option<&str>, header: &str) -> Result<String, ResolveError> {
    value
        .map(str::to_owned)
        .ok_or_else(|| ResolveError::InvalidExpression {
            expression: header.to_owned(),
            detail: "header not present in snapshot".to_owned(),
        })
}

fn most_sensitive(name: &str, field: &str) -> Sensitivity {
    if Sensitivity::from_name(name).is_secret() || Sensitivity::from_name(field).is_secret() {
        Sensitivity::Secret
    } else {
        Sensitivity::Public
    }
}

fn snapshot<'a>(
    side: Side,
    request: &'a crate::RequestSnapshot,
    response: &'a ResponseSnapshot,
) -> &'a dyn ResponseSnapshotLike {
    match side {
        Side::Request => request,
        Side::Response => response,
    }
}

/// Both snapshot kinds expose the same header/body accessors.
trait ResponseSnapshotLike {
    fn header(&self, name: &str) -> Option<&str>;
    fn body(&self) -> &str;
}

impl ResponseSnapshotLike for crate::RequestSnapshot {
    fn header(&self, name: &str) -> Option<&str> {
        crate::RequestSnapshot::header(self, name)
    }

    fn body(&self) -> &str {
        crate::RequestSnapshot::body(self)
    }
}

impl ResponseSnapshotLike for ResponseSnapshot {
    fn header(&self, name: &str) -> Option<&str> {
        ResponseSnapshot::header(self, name)
    }

    fn body(&self) -> &str {
        ResponseSnapshot::body(self)
    }
}

fn json_path_value(path: &str, body: &str) -> Result<String, ResolveError> {
    let parsed = JsonPath::parse(path).map_err(|error| ResolveError::InvalidPath {
        kind: "JSONPath",
        path: path.to_owned(),
        detail: error.to_string(),
    })?;
    let value: Value = serde_json::from_str(body).map_err(|error| ResolveError::InvalidPath {
        kind: "JSONPath",
        path: path.to_owned(),
        detail: format!("response body is not valid JSON: {error}"),
    })?;
    let nodes = parsed.query(&value).all();
    let parts: Vec<String> = nodes.into_iter().map(value_to_text).collect();
    Ok(parts.join(","))
}

fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
    }
}

fn xpath_value(path: &str, body: &str) -> Result<String, ResolveError> {
    let document = Document::parse_str(body).map_err(|error| ResolveError::InvalidPath {
        kind: "XPath",
        path: path.to_owned(),
        detail: format!("response body is not valid XML: {error}"),
    })?;
    let context = document.root_element().unwrap_or_else(|| document.root());
    let value = evaluate(&document, context, path).map_err(|error| ResolveError::InvalidPath {
        kind: "XPath",
        path: path.to_owned(),
        detail: error.to_string(),
    })?;
    Ok(xpath_to_text(&document, &value))
}

fn xpath_to_text(document: &Document, value: &XPathValue) -> String {
    match value {
        XPathValue::NodeSet(nodes) => nodes
            .iter()
            .filter_map(|&node| node_text(document, node))
            .collect::<Vec<_>>()
            .join(","),
        XPathValue::String(text) => text.clone(),
        XPathValue::Number(_) | XPathValue::Boolean(_) => value.to_xpath_string(),
    }
}

fn node_text(document: &Document, node: XPathNode) -> Option<String> {
    match node {
        XPathNode::Attribute { owner, index } => {
            let index = usize::try_from(index).ok()?;
            document
                .attributes(owner)
                .get(index)
                .map(|attribute| attribute.value.clone())
        }
        XPathNode::Node(id) => Some(document.text_content(id)),
    }
}

fn invalid(expression: &str, detail: &str) -> ResolveError {
    ResolveError::InvalidExpression {
        expression: expression.to_owned(),
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)] // fixtures below are fixed and must parse
mod tests {
    use super::{
        parse_request_variable, resolve_request_variable, BodySelector, RequestVariable, Side,
    };
    use crate::{
        HeaderSnapshot, RequestSnapshot, ResolveError, ResponseSnapshot, ResponseStore, MASK,
    };

    fn store() -> ResponseStore {
        let request = RequestSnapshot::new("login", "POST", "https://example.com/login")
            .with_headers(vec![HeaderSnapshot::new("X-Client", "cli")])
            .with_body("{\"user\":\"alice\"}");
        let response = ResponseSnapshot::new(200, "OK")
            .with_headers(vec![HeaderSnapshot::new("X-Token", "secret-value")])
            .with_body("{\"token\":\"abc123\",\"items\":[1,2],\"name\":\"Ada\"}");
        let mut store = ResponseStore::new(0);
        store.insert("login", request, response);
        store
    }

    fn xml_store() -> ResponseStore {
        let request = RequestSnapshot::new("items", "GET", "https://example.com/items");
        let response = ResponseSnapshot::new(200, "OK").with_body(
            "<root><item id=\"1\">Alpha</item><item id=\"2\">Beta</item><token>xyz</token></root>",
        );
        let mut store = ResponseStore::new(0);
        store.insert("items", request, response);
        store
    }

    #[test]
    fn parses_status_headers_and_body_paths() {
        assert_eq!(
            parse_request_variable("login.response.status"),
            Ok(RequestVariable::ResponseStatus {
                name: "login".to_owned()
            })
        );
        assert_eq!(
            parse_request_variable("login.response.headers.X-Token"),
            Ok(RequestVariable::Header {
                name: "login".to_owned(),
                side: Side::Response,
                header: "X-Token".to_owned(),
            })
        );
        assert_eq!(
            parse_request_variable("login.request.body.*"),
            Ok(RequestVariable::Body {
                name: "login".to_owned(),
                side: Side::Request,
                selector: BodySelector::Whole,
            })
        );
        assert_eq!(
            parse_request_variable("login.response.body.$.items[0]"),
            Ok(RequestVariable::Body {
                name: "login".to_owned(),
                side: Side::Response,
                selector: BodySelector::JsonPath("$.items[0]".to_owned()),
            })
        );
    }

    #[test]
    fn rejects_unknown_shapes_and_bad_jsonpath() {
        assert!(matches!(
            parse_request_variable("login"),
            Err(ResolveError::InvalidExpression { .. })
        ));
        assert!(matches!(
            parse_request_variable("login.response.cookies"),
            Err(ResolveError::InvalidExpression { .. })
        ));
        assert!(matches!(
            parse_request_variable("login.response.body.$.["),
            Err(ResolveError::InvalidPath { .. })
        ));
    }

    #[test]
    fn resolves_jsonpath_and_whole_body() {
        let store = store();
        let variable = parse_request_variable("login.response.body.$.token").expect("path");
        let value = resolve_request_variable(&variable, &store).expect("token");
        assert_eq!(value.text(), "abc123");
        assert_eq!(value.masked(), MASK);

        let variable = parse_request_variable("login.request.body.*").expect("path");
        let value = resolve_request_variable(&variable, &store).expect("body");
        assert_eq!(value.text(), "{\"user\":\"alice\"}");
    }

    #[test]
    fn resolves_status_and_headers_case_insensitively() {
        let store = store();
        let variable = parse_request_variable("login.response.status").expect("status");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("status")
                .text(),
            "200"
        );

        let variable = parse_request_variable("login.response.headers.x-token").expect("header");
        let value = resolve_request_variable(&variable, &store).expect("header");
        assert_eq!(value.text(), "secret-value");
        assert_eq!(value.masked(), MASK);
    }

    #[test]
    fn missing_request_is_a_typed_error() {
        let store = store();
        let variable = parse_request_variable("logout.response.status").expect("status");
        assert_eq!(
            resolve_request_variable(&variable, &store),
            Err(ResolveError::NotYetExecuted {
                name: "logout".to_owned()
            })
        );
    }

    #[test]
    fn jsonpath_supports_arrays_and_objects() {
        let store = store();
        let variable = parse_request_variable("login.response.body.$.items[*]").expect("path");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("items")
                .text(),
            "1,2"
        );
        let variable = parse_request_variable("login.response.body.$.items").expect("path");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("array")
                .text(),
            "[1,2]"
        );
    }

    #[test]
    fn parses_xpath_selectors_and_rejects_invalid_paths() {
        assert_eq!(
            parse_request_variable("items.response.body.//item/@id"),
            Ok(RequestVariable::Body {
                name: "items".to_owned(),
                side: Side::Response,
                selector: BodySelector::XPath("//item/@id".to_owned()),
            })
        );
        assert!(matches!(
            parse_request_variable("items.response.body.//item["),
            Err(ResolveError::InvalidPath { kind: "XPath", .. })
        ));
    }

    #[test]
    fn resolves_xpath_attributes_and_element_text() {
        let store = xml_store();
        let variable = parse_request_variable("items.response.body.//item/@id").expect("xpath");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("ids")
                .text(),
            "1,2"
        );
        let variable = parse_request_variable("items.response.body.//item").expect("xpath");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("items")
                .text(),
            "Alpha,Beta"
        );
    }

    #[test]
    fn resolves_xpath_scalar_functions() {
        let store = xml_store();
        let variable = parse_request_variable("items.response.body.count(//item)").expect("xpath");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("count")
                .text(),
            "2"
        );
        let variable =
            parse_request_variable("items.response.body.string(//item[2])").expect("xpath");
        assert_eq!(
            resolve_request_variable(&variable, &store)
                .expect("string")
                .text(),
            "Beta"
        );
    }

    #[test]
    fn xpath_secret_paths_are_masked_and_bad_xml_is_typed() {
        let store = xml_store();
        let variable = parse_request_variable("items.response.body.//token").expect("xpath");
        let value = resolve_request_variable(&variable, &store).expect("token");
        assert_eq!(value.text(), "xyz");
        assert_eq!(value.masked(), MASK);

        let request = RequestSnapshot::new("items", "GET", "https://example.com/items");
        let mut broken = ResponseStore::new(0);
        broken.insert(
            "items",
            request,
            ResponseSnapshot::new(200, "OK").with_body("<root><item></root>"),
        );
        assert!(matches!(
            resolve_request_variable(&variable, &broken),
            Err(ResolveError::InvalidPath { kind: "XPath", .. })
        ));
    }
}
