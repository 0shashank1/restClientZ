//! Immutable request/response snapshots and a bounded in-memory store.
//!
//! `ResponseStore` is the data behind request variables such as
//! `{{login.response.body.$.token}}`. It is a pure value: the HTTP layer
//! creates snapshots and inserts them; nothing here performs I/O.

use serde::{Deserialize, Serialize};

/// Default number of named responses kept by a new store.
pub const DEFAULT_MAX_RESPONSES: usize = 20;

/// A single header captured in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderSnapshot {
    name: String,
    value: String,
}

impl HeaderSnapshot {
    /// Creates a header snapshot.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Returns the header name as it appeared on the wire.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the header value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// A snapshot of a request that was sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestSnapshot {
    name: String,
    method: String,
    url: String,
    headers: Vec<HeaderSnapshot>,
    body: String,
}

impl RequestSnapshot {
    /// Creates a snapshot with no headers or body.
    #[must_use]
    pub fn new(name: impl Into<String>, method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            method: method.into(),
            url: url.into(),
            headers: Vec::new(),
            body: String::new(),
        }
    }

    /// Replaces the captured headers.
    #[must_use]
    pub fn with_headers(mut self, headers: Vec<HeaderSnapshot>) -> Self {
        self.headers = headers;
        self
    }

    /// Replaces the captured body.
    #[must_use]
    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    /// Returns the request name (from `# @name` or the line number fallback).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the HTTP method.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// Returns the resolved URL.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns all captured headers.
    #[must_use]
    pub fn headers(&self) -> &[HeaderSnapshot] {
        &self.headers
    }

    /// Looks up a header by name, case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        header_value(&self.headers, name)
    }

    /// Returns the raw request body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

/// A snapshot of the response that was received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseSnapshot {
    status: u16,
    status_text: String,
    headers: Vec<HeaderSnapshot>,
    body: String,
}

impl ResponseSnapshot {
    /// Creates a snapshot with no headers or body.
    #[must_use]
    pub fn new(status: u16, status_text: impl Into<String>) -> Self {
        Self {
            status,
            status_text: status_text.into(),
            headers: Vec::new(),
            body: String::new(),
        }
    }

    /// Replaces the captured headers.
    #[must_use]
    pub fn with_headers(mut self, headers: Vec<HeaderSnapshot>) -> Self {
        self.headers = headers;
        self
    }

    /// Replaces the captured body.
    #[must_use]
    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    /// Returns the numeric status code.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Returns the status text (for example `OK`).
    #[must_use]
    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    /// Returns all captured headers.
    #[must_use]
    pub fn headers(&self) -> &[HeaderSnapshot] {
        &self.headers
    }

    /// Looks up a header by name, case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        header_value(&self.headers, name)
    }

    /// Returns the raw response body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

fn header_value<'a>(headers: &'a [HeaderSnapshot], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(HeaderSnapshot::value)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoreEntry {
    name: String,
    request: RequestSnapshot,
    response: ResponseSnapshot,
}

/// A bounded FIFO store of the most recent named request/response pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseStore {
    entries: Vec<StoreEntry>,
    max_entries: usize,
}

impl Default for ResponseStore {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_RESPONSES)
    }
}

impl ResponseStore {
    /// Creates an empty store. A `max_entries` of 0 means unlimited.
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries,
        }
    }

    /// Returns the configured entry limit (0 means unlimited).
    #[must_use]
    pub const fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Inserts or replaces the snapshot pair for a request name.
    ///
    /// Replacing an existing name keeps its original position. When the limit
    /// is exceeded, the oldest inserted entry is dropped.
    pub fn insert(
        &mut self,
        name: impl Into<String>,
        request: RequestSnapshot,
        response: ResponseSnapshot,
    ) {
        let name = name.into();
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.name == name) {
            entry.request = request;
            entry.response = response;
            return;
        }
        self.entries.push(StoreEntry {
            name,
            request,
            response,
        });
        if self.max_entries > 0 && self.entries.len() > self.max_entries {
            self.entries.remove(0);
        }
    }

    /// Returns the snapshots for a named request, if it has been executed.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<(&RequestSnapshot, &ResponseSnapshot)> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| (&entry.request, &entry.response))
    }

    /// Removes and returns the snapshots for a named request.
    pub fn remove(&mut self, name: &str) -> Option<(RequestSnapshot, ResponseSnapshot)> {
        self.entries
            .iter()
            .position(|entry| entry.name == name)
            .map(|index| {
                let entry = self.entries.remove(index);
                (entry.request, entry.response)
            })
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when no snapshots are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over stored request names in insertion order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HeaderSnapshot, RequestSnapshot, ResponseSnapshot, ResponseStore, DEFAULT_MAX_RESPONSES,
    };

    fn pair(name: &str, status: u16) -> (RequestSnapshot, ResponseSnapshot) {
        let request = RequestSnapshot::new(name, "GET", "https://example.com")
            .with_headers(vec![HeaderSnapshot::new("X-Request-Id", "req-1")])
            .with_body("request body");
        let response = ResponseSnapshot::new(status, "OK")
            .with_headers(vec![HeaderSnapshot::new(
                "Content-Type",
                "application/json",
            )])
            .with_body("{\"token\":\"abc\"}");
        (request, response)
    }

    #[test]
    fn snapshots_expose_captured_data() {
        let (request, response) = pair("login", 200);
        assert_eq!(request.name(), "login");
        assert_eq!(request.method(), "GET");
        assert_eq!(request.url(), "https://example.com");
        assert_eq!(request.body(), "request body");
        assert_eq!(request.header("x-request-id"), Some("req-1"));
        assert_eq!(request.headers().len(), 1);
        assert_eq!(response.status(), 200);
        assert_eq!(response.status_text(), "OK");
        assert_eq!(response.body(), "{\"token\":\"abc\"}");
        assert_eq!(response.header("CONTENT-TYPE"), Some("application/json"));
    }

    #[test]
    fn store_inserts_gets_removes_and_clears() {
        let mut store = ResponseStore::new(0);
        assert!(store.is_empty());
        let (request, response) = pair("login", 200);
        store.insert("login", request, response);
        assert_eq!(store.len(), 1);
        assert!(store.get("login").is_some());
        assert!(store.get("missing").is_none());
        assert_eq!(store.names().collect::<Vec<_>>(), ["login"]);
        assert!(store.remove("login").is_some());
        assert!(store.is_empty());
        store.insert("login", pair("login", 200).0, pair("login", 200).1);
        store.clear();
        assert!(store.is_empty());
    }

    #[test]
    fn replacement_keeps_position() {
        let mut store = ResponseStore::new(0);
        store.insert("a", pair("a", 200).0, pair("a", 200).1);
        store.insert("b", pair("b", 200).0, pair("b", 200).1);
        store.insert("a", pair("a", 404).0, pair("a", 404).1);
        assert_eq!(store.names().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(
            store.get("a").map(|(_, response)| response.status()),
            Some(404)
        );
    }

    #[test]
    fn store_evicts_oldest_entry_at_limit() {
        let mut store = ResponseStore::new(2);
        store.insert("a", pair("a", 200).0, pair("a", 200).1);
        store.insert("b", pair("b", 200).0, pair("b", 200).1);
        store.insert("c", pair("c", 200).0, pair("c", 200).1);
        assert_eq!(store.names().collect::<Vec<_>>(), ["b", "c"]);
        assert!(store.get("a").is_none());
        assert_eq!(store.max_entries(), 2);
    }

    #[test]
    fn default_store_has_documented_limit() {
        assert_eq!(
            ResponseStore::default().max_entries(),
            DEFAULT_MAX_RESPONSES
        );
    }
}
