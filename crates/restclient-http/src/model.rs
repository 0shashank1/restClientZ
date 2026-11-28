//! Pure data types describing a request ready to send and the response that
//! comes back. Nothing in this module performs I/O or async work.

use std::{fmt, time::Duration};

use restclient_core::redact_header_value;

use crate::digest::DigestCredentials;

/// A single HTTP header, preserving the name's original casing.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Header {
    /// Header name, without the trailing colon.
    pub name: String,
    /// Header value.
    pub value: String,
}

impl Header {
    /// Creates a header from arbitrary strings.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Returns true when `name` matches case-insensitively.
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// Returns a copy with sensitive header values replaced by `***`.
    #[must_use]
    pub fn redacted(&self) -> Self {
        Self {
            name: self.name.clone(),
            value: redact_header_value(&self.name, &self.value).into_owned(),
        }
    }
}

impl fmt::Debug for Header {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let redacted = self.redacted();
        formatter
            .debug_struct("Header")
            .field("name", &redacted.name)
            .field("value", &redacted.value)
            .finish()
    }
}

/// A fully resolved request ready for a [`Transport`](crate::Transport).
///
/// `Debug` is implemented manually so sensitive headers never reach logs.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PreparedRequest {
    /// Request name from `# @name`, used for the response store.
    pub name: Option<String>,
    /// HTTP method in upper case (custom verbs are preserved).
    pub method: String,
    /// Absolute, resolved request URL.
    pub url: String,
    /// Headers in source order, including any defaults added by settings.
    pub headers: Vec<Header>,
    /// Encoded request body; empty for bodyless requests.
    pub body: Vec<u8>,
    /// Out-of-band digest credentials; never serialized as a header.
    pub(crate) digest_auth: Option<DigestCredentials>,
}

impl PreparedRequest {
    /// Creates a request with no name, headers or body.
    #[must_use]
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: None,
            method: method.into(),
            url: url.into(),
            headers: Vec::new(),
            body: Vec::new(),
            digest_auth: None,
        }
    }

    /// Attaches the request name used for response storage.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Decodes the body as UTF-8, replacing invalid sequences.
    #[must_use]
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Appends a header.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(Header::new(name, value));
        self
    }

    /// Replaces the body.
    #[must_use]
    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Attaches out-of-band digest credentials for the native transport.
    #[must_use]
    pub(crate) fn with_digest_auth(mut self, credentials: DigestCredentials) -> Self {
        self.digest_auth = Some(credentials);
        self
    }

    /// Finds a header by name, case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|header| header.is(name))
            .map(|header| header.value.as_str())
    }

    /// Returns the `Content-Type` header value, if present.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }

    /// Returns a copy with every sensitive header redacted.
    #[must_use]
    pub fn redacted(&self) -> Self {
        Self {
            name: self.name.clone(),
            method: self.method.clone(),
            url: self.url.clone(),
            headers: self.headers.iter().map(Header::redacted).collect(),
            body: self.body.clone(),
            digest_auth: None,
        }
    }
}

impl fmt::Debug for PreparedRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PreparedRequest")
            .field("name", &self.name)
            .field("method", &self.method)
            .field("url", &self.url)
            .field("headers", &self.redacted().headers)
            .field("body_len", &self.body.len())
            .field("digest_auth", &self.digest_auth.as_ref().map(|_| "***"))
            .finish_non_exhaustive()
    }
}

/// Proxy selection for a send. Explicit proxies carry their own exclude list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProxyConfig {
    /// Read `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY` from the environment.
    System,
    /// Use this proxy for all schemes.
    All {
        /// Proxy URL, e.g. `http://proxy.local:8080`.
        url: String,
        /// Hosts that bypass the proxy.
        exclude_hosts: Vec<String>,
    },
    /// Use this proxy only for HTTP requests.
    Http {
        /// Proxy URL.
        url: String,
        /// Hosts that bypass the proxy.
        exclude_hosts: Vec<String>,
    },
    /// Use this proxy only for HTTPS requests.
    Https {
        /// Proxy URL.
        url: String,
        /// Hosts that bypass the proxy.
        exclude_hosts: Vec<String>,
    },
}

/// Per-send options derived from user settings and request directives.
///
/// A zero duration means "no timeout". `max_body_bytes` caps the downloaded
/// body; a larger response is truncated and flagged in [`RawResponse`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SendOptions {
    /// Whether redirects are followed.
    pub follow_redirects: bool,
    /// Maximum number of redirects when enabled.
    pub max_redirects: usize,
    /// Total request timeout; zero disables it.
    pub timeout: Duration,
    /// Connection timeout; zero disables it.
    pub connect_timeout: Duration,
    /// Optional per-read timeout.
    pub read_timeout: Option<Duration>,
    /// Maximum response body size in bytes.
    pub max_body_bytes: usize,
    /// Whether cookies are stored and sent for this request.
    pub use_cookies: bool,
    /// Proxy selection.
    pub proxy: Option<ProxyConfig>,
    /// Whether TLS certificates are verified.
    pub reject_unauthorized: bool,
    /// Headers added to every request from settings.
    pub default_headers: Vec<Header>,
    /// Optional `User-Agent` override.
    pub user_agent: Option<String>,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self {
            follow_redirects: true,
            max_redirects: 10,
            timeout: Duration::ZERO,
            connect_timeout: Duration::from_secs(10),
            read_timeout: None,
            max_body_bytes: 50 * 1024 * 1024,
            use_cookies: true,
            proxy: None,
            reject_unauthorized: true,
            default_headers: Vec::new(),
            user_agent: None,
        }
    }
}

impl SendOptions {
    /// Sets whether redirects are followed.
    #[must_use]
    pub fn with_follow_redirects(mut self, follow: bool) -> Self {
        self.follow_redirects = follow;
        self
    }

    /// Sets the maximum number of redirects.
    #[must_use]
    pub fn with_max_redirects(mut self, max: usize) -> Self {
        self.max_redirects = max;
        self
    }

    /// Sets the total request timeout; zero disables it.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the connection timeout; zero disables it.
    #[must_use]
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Sets the optional per-read timeout.
    #[must_use]
    pub fn with_read_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.read_timeout = timeout;
        self
    }

    /// Sets the maximum response body size in bytes.
    #[must_use]
    pub fn with_max_body_bytes(mut self, limit: usize) -> Self {
        self.max_body_bytes = limit;
        self
    }

    /// Sets whether cookies are stored and sent.
    #[must_use]
    pub fn with_cookies(mut self, use_cookies: bool) -> Self {
        self.use_cookies = use_cookies;
        self
    }

    /// Sets the proxy selection.
    #[must_use]
    pub fn with_proxy(mut self, proxy: Option<ProxyConfig>) -> Self {
        self.proxy = proxy;
        self
    }

    /// Sets whether TLS certificates are verified.
    #[must_use]
    pub fn with_reject_unauthorized(mut self, reject: bool) -> Self {
        self.reject_unauthorized = reject;
        self
    }

    /// Adds a default header applied to every request.
    #[must_use]
    pub fn with_default_header(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.default_headers.push(Header::new(name, value));
        self
    }

    /// Sets the `User-Agent` override.
    #[must_use]
    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }
}

/// Timing phases captured for a send. Missing phases are `None` when a
/// transport cannot measure them separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Timing {
    /// Wall-clock duration from start to completion.
    pub total: Duration,
    /// DNS lookup duration.
    pub dns: Option<Duration>,
    /// TCP connect duration.
    pub connect: Option<Duration>,
    /// TLS handshake duration.
    pub tls: Option<Duration>,
    /// Time to first response byte.
    pub ttfb: Option<Duration>,
    /// Time spent reading the body after the first byte.
    pub download: Option<Duration>,
}

/// A response received from a transport, before presentation formatting.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RawResponse {
    /// Numeric status code.
    pub status: u16,
    /// Status text, e.g. `OK`.
    pub status_text: String,
    /// HTTP version label, e.g. `HTTP/1.1`.
    pub version: String,
    /// Response headers in wire order.
    pub headers: Vec<Header>,
    /// Response body bytes, possibly truncated.
    pub body: Vec<u8>,
    /// Timing measurements.
    pub timing: Timing,
    /// True when the body was cut short by `max_body_bytes`.
    pub truncated: bool,
    /// Final URL after redirects.
    pub url: String,
}

impl RawResponse {
    /// Creates a response with no headers, timing measurements or URL.
    #[must_use]
    pub fn new(
        status: u16,
        status_text: impl Into<String>,
        version: impl Into<String>,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            status,
            status_text: status_text.into(),
            version: version.into(),
            headers: Vec::new(),
            body: body.into(),
            timing: Timing::default(),
            truncated: false,
            url: String::new(),
        }
    }

    /// Appends a response header.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(Header::new(name, value));
        self
    }

    /// Sets the final URL after redirects.
    #[must_use]
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Sets the timing measurements.
    #[must_use]
    pub fn with_timing(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
    }

    /// Marks the body as truncated by the configured body-size limit.
    #[must_use]
    pub const fn with_truncated(mut self, truncated: bool) -> Self {
        self.truncated = truncated;
        self
    }

    /// Finds a header by name, case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|header| header.is(name))
            .map(|header| header.value.as_str())
    }

    /// Returns the `Content-Type` header value, if present.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }

    /// Returns true for 2xx status codes.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Decodes the body as UTF-8, replacing invalid sequences.
    #[must_use]
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Returns the body length in bytes.
    #[must_use]
    pub fn body_len(&self) -> usize {
        self.body.len()
    }
}

impl fmt::Debug for RawResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RawResponse")
            .field("status", &self.status)
            .field("status_text", &self.status_text)
            .field("version", &self.version)
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(Header::redacted)
                    .collect::<Vec<_>>(),
            )
            .field("body_len", &self.body.len())
            .field("truncated", &self.truncated)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)] // fixed fixtures and exhaustive variant checks
mod tests {
    use super::{Header, PreparedRequest, ProxyConfig, RawResponse, SendOptions, Timing};
    use std::time::Duration;

    #[test]
    fn headers_are_case_insensitive() {
        let request = PreparedRequest::new("GET", "https://example.com")
            .with_header("Content-Type", "application/json");
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert_eq!(request.content_type(), Some("application/json"));
        assert!(request.header("authorization").is_none());
    }

    #[test]
    fn debug_redacts_sensitive_headers() {
        let request = PreparedRequest::new("GET", "https://example.com")
            .with_header("Authorization", "Bearer hunter2")
            .with_header("X-Api-Key", "s3cr3t")
            .with_header("Accept", "application/json");
        let debug = format!("{request:?}");
        assert!(!debug.contains("hunter2"));
        assert!(!debug.contains("s3cr3t"));
        assert!(debug.contains("application/json"));
        let redacted = request.redacted();
        assert_eq!(redacted.header("authorization"), Some("***"));
        assert_eq!(redacted.header("accept"), Some("application/json"));
    }

    #[test]
    fn default_options_follow_safe_defaults() {
        let options = SendOptions::default();
        assert!(options.follow_redirects);
        assert_eq!(options.max_body_bytes, 50 * 1024 * 1024);
        assert!(options.reject_unauthorized);
        assert_eq!(options.timeout, Duration::ZERO);
        assert!(options.proxy.is_none());
    }

    #[test]
    fn proxy_variants_keep_exclude_lists() {
        let proxy = ProxyConfig::All {
            url: "http://proxy.local:8080".to_owned(),
            exclude_hosts: vec!["localhost".to_owned()],
        };
        match proxy {
            ProxyConfig::All { url, exclude_hosts } => {
                assert_eq!(url, "http://proxy.local:8080");
                assert_eq!(exclude_hosts, ["localhost"]);
            }
            other => panic!("unexpected proxy variant: {other:?}"),
        }
    }

    #[test]
    fn response_helpers_report_status_and_body() {
        let response = RawResponse {
            status: 200,
            status_text: "OK".to_owned(),
            version: "HTTP/1.1".to_owned(),
            headers: vec![Header::new("Content-Type", "text/plain")],
            body: b"hello".to_vec(),
            timing: Timing {
                total: Duration::from_millis(5),
                ..Timing::default()
            },
            truncated: false,
            url: "https://example.com".to_owned(),
        };
        assert!(response.is_success());
        assert_eq!(response.body_text(), "hello");
        assert_eq!(response.body_len(), 5);
        assert_eq!(response.content_type(), Some("text/plain"));
    }
}
