//! Typed send errors with stable, machine-readable kinds.

use thiserror::Error;

/// Stable classification of a [`SendError`], suitable for settings and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SendErrorKind {
    /// The URL could not be parsed.
    InvalidUrl,
    /// DNS resolution failed.
    Dns,
    /// The TCP connection failed.
    Connect,
    /// TLS verification or negotiation failed.
    Tls,
    /// A configured timeout elapsed.
    Timeout,
    /// The request was cancelled by the caller.
    Cancelled,
    /// The response body exceeded the configured cap.
    BodyTooLarge,
    /// Too many redirects were followed.
    TooManyRedirects,
    /// A header name or value was malformed.
    InvalidHeader,
    /// Proxy configuration or connection failed.
    Proxy,
    /// A generic local I/O error.
    Io,
    /// A Digest challenge could not be answered.
    Auth,
}

/// Errors produced while preparing, sending or reading a request.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum SendError {
    /// The request URL is invalid.
    #[error("invalid URL '{url}': {message}")]
    InvalidUrl {
        /// The URL text that failed to parse.
        url: String,
        /// Parser diagnostic.
        message: String,
    },

    /// DNS lookup failed.
    #[error("DNS lookup failed for '{host}': {message}")]
    Dns {
        /// Host that could not be resolved.
        host: String,
        /// Underlying diagnostic.
        message: String,
    },

    /// The connection could not be established.
    #[error("could not connect to '{host}': {message}")]
    Connect {
        /// Target host.
        host: String,
        /// Underlying diagnostic.
        message: String,
    },

    /// TLS negotiation or verification failed.
    #[error("TLS error for '{host}': {message}")]
    Tls {
        /// Target host.
        host: String,
        /// Underlying diagnostic.
        message: String,
    },

    /// A timeout elapsed.
    #[error("request timed out during {phase}: {message}")]
    Timeout {
        /// Phase that timed out (`connect`, `total` or `read`).
        phase: &'static str,
        /// Underlying diagnostic.
        message: String,
    },

    /// The caller cancelled the request.
    #[error("request cancelled")]
    Cancelled,

    /// The body exceeded the configured cap.
    #[error("response body exceeds {limit} bytes ({actual} bytes received)")]
    BodyTooLarge {
        /// Configured maximum body size.
        limit: usize,
        /// Number of bytes observed before stopping.
        actual: usize,
    },

    /// Redirects exceeded the configured limit.
    #[error("too many redirects (maximum {max})")]
    TooManyRedirects {
        /// Configured redirect limit.
        max: usize,
    },

    /// A header was malformed.
    #[error("invalid header '{name}': {message}")]
    InvalidHeader {
        /// Header name.
        name: String,
        /// Validation diagnostic.
        message: String,
    },

    /// Proxy configuration or connection failed.
    #[error("proxy error: {message}")]
    Proxy {
        /// Underlying diagnostic.
        message: String,
    },

    /// A local I/O operation failed.
    #[error("I/O error: {message}")]
    Io {
        /// Underlying diagnostic.
        message: String,
    },

    /// A Digest challenge could not be parsed or answered.
    #[error("Digest authentication failed: {reason}")]
    Auth {
        /// Fixed, value-free reason.
        reason: &'static str,
    },
}

impl SendError {
    /// Returns the stable classification of this error.
    #[must_use]
    pub const fn kind(&self) -> SendErrorKind {
        match self {
            Self::InvalidUrl { .. } => SendErrorKind::InvalidUrl,
            Self::Dns { .. } => SendErrorKind::Dns,
            Self::Connect { .. } => SendErrorKind::Connect,
            Self::Tls { .. } => SendErrorKind::Tls,
            Self::Timeout { .. } => SendErrorKind::Timeout,
            Self::Cancelled => SendErrorKind::Cancelled,
            Self::BodyTooLarge { .. } => SendErrorKind::BodyTooLarge,
            Self::TooManyRedirects { .. } => SendErrorKind::TooManyRedirects,
            Self::InvalidHeader { .. } => SendErrorKind::InvalidHeader,
            Self::Proxy { .. } => SendErrorKind::Proxy,
            Self::Io { .. } => SendErrorKind::Io,
            Self::Auth { .. } => SendErrorKind::Auth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SendError, SendErrorKind};

    #[test]
    fn errors_have_stable_kinds() {
        let errors = [
            (
                SendError::InvalidUrl {
                    url: "x".to_owned(),
                    message: "bad".to_owned(),
                },
                SendErrorKind::InvalidUrl,
            ),
            (
                SendError::Dns {
                    host: "x".to_owned(),
                    message: "bad".to_owned(),
                },
                SendErrorKind::Dns,
            ),
            (
                SendError::Connect {
                    host: "x".to_owned(),
                    message: "bad".to_owned(),
                },
                SendErrorKind::Connect,
            ),
            (
                SendError::Tls {
                    host: "x".to_owned(),
                    message: "bad".to_owned(),
                },
                SendErrorKind::Tls,
            ),
            (
                SendError::Timeout {
                    phase: "connect",
                    message: "slow".to_owned(),
                },
                SendErrorKind::Timeout,
            ),
            (SendError::Cancelled, SendErrorKind::Cancelled),
            (
                SendError::BodyTooLarge {
                    limit: 1,
                    actual: 2,
                },
                SendErrorKind::BodyTooLarge,
            ),
            (
                SendError::TooManyRedirects { max: 10 },
                SendErrorKind::TooManyRedirects,
            ),
            (
                SendError::InvalidHeader {
                    name: "X".to_owned(),
                    message: "bad".to_owned(),
                },
                SendErrorKind::InvalidHeader,
            ),
            (
                SendError::Proxy {
                    message: "bad".to_owned(),
                },
                SendErrorKind::Proxy,
            ),
            (
                SendError::Io {
                    message: "bad".to_owned(),
                },
                SendErrorKind::Io,
            ),
            (
                SendError::Auth {
                    reason: "unsupported challenge",
                },
                SendErrorKind::Auth,
            ),
        ];
        for (error, kind) in errors {
            assert_eq!(error.kind(), kind);
            assert_ne!(error.to_string(), "");
        }
    }
}
