//! Async transport seam, scripted mock and shared send invariants.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::{PreparedRequest, RawResponse, SendError, SendOptions};

/// Async boundary for sending one prepared request.
///
/// Implemented by the real reqwest transport (M4-T4) and by [`MockTransport`]
/// in unit and integration tests. `cancel` is checked cooperatively at each
/// await point; cancellation always returns [`SendError::Cancelled`].
#[async_trait]
pub trait Transport: Send + Sync {
    /// Sends `request` using `options`, or returns a typed error.
    ///
    /// # Errors
    ///
    /// Returns a [`SendError`] describing transport, timeout, cancellation or
    /// body-size failures.
    async fn send(
        &self,
        request: &PreparedRequest,
        options: &SendOptions,
        cancel: CancellationToken,
    ) -> Result<RawResponse, SendError>;
}

/// Returns the cancellation error when `cancel` has been triggered.
///
/// # Errors
///
/// Returns [`SendError::Cancelled`] when the token has been cancelled.
pub fn cancelled(token: &CancellationToken) -> Result<(), SendError> {
    if token.is_cancelled() {
        Err(SendError::Cancelled)
    } else {
        Ok(())
    }
}

/// Truncates `body` to `limit` bytes and reports whether it was cut short.
///
/// This is the shared implementation used by real and mock transports so the
/// truncation notice in [`RawResponse::truncated`] always means the same thing.
pub fn enforce_body_limit(body: &mut Vec<u8>, limit: usize) -> bool {
    if body.len() > limit {
        body.truncate(limit);
        true
    } else {
        false
    }
}

/// A scripted transport used by tests. Responses are returned FIFO; the
/// requests it receives are recorded for assertions.
#[derive(Debug, Default)]
pub struct MockTransport {
    script: Mutex<VecDeque<Result<RawResponse, SendError>>>,
    received: Mutex<Vec<PreparedRequest>>,
}

impl MockTransport {
    /// Creates an empty mock. An empty script yields [`SendError::Io`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a successful response. A poisoned internal lock is ignored.
    pub fn push_response(&self, response: RawResponse) {
        if let Ok(mut script) = self.script.lock() {
            script.push_back(Ok(response));
        }
    }

    /// Queues an error response. A poisoned internal lock is ignored.
    pub fn push_error(&self, error: SendError) {
        if let Ok(mut script) = self.script.lock() {
            script.push_back(Err(error));
        }
    }

    /// Returns a copy of every request received so far, in order.
    #[must_use]
    pub fn received(&self) -> Vec<PreparedRequest> {
        self.received
            .lock()
            .map_or_else(|_| Vec::new(), |received| received.clone())
    }

    /// Clears both the script and the received-request log.
    pub fn clear(&self) {
        if let Ok(mut script) = self.script.lock() {
            script.clear();
        }
        if let Ok(mut received) = self.received.lock() {
            received.clear();
        }
    }
}

#[async_trait]
impl Transport for MockTransport {
    async fn send(
        &self,
        request: &PreparedRequest,
        _options: &SendOptions,
        cancel: CancellationToken,
    ) -> Result<RawResponse, SendError> {
        cancelled(&cancel)?;
        if let Ok(mut received) = self.received.lock() {
            received.push(request.clone());
        }
        let next = self
            .script
            .lock()
            .ok()
            .and_then(|mut script| script.pop_front());
        match next {
            Some(result) => {
                cancelled(&cancel)?;
                result
            }
            None => Err(SendError::Io {
                message: "mock transport has no scripted response".to_owned(),
            }),
        }
    }
}

/// Type alias for callers that need dynamic dispatch over a transport.
pub type SharedTransport = Arc<dyn Transport>;

#[cfg(test)]
#[allow(clippy::expect_used)] // fixed fixtures and mutex poisoning are test failures
mod tests {
    use std::sync::Arc;

    use super::{cancelled, enforce_body_limit, MockTransport, SharedTransport, Transport};
    use crate::{
        Header, PreparedRequest, RawResponse, SendError, SendErrorKind, SendOptions, Timing,
    };
    use tokio_util::sync::CancellationToken;

    fn response(status: u16) -> RawResponse {
        RawResponse {
            status,
            status_text: "OK".to_owned(),
            version: "HTTP/1.1".to_owned(),
            headers: vec![Header::new("Content-Type", "text/plain")],
            body: b"hello".to_vec(),
            timing: Timing::default(),
            truncated: false,
            url: "https://example.com".to_owned(),
        }
    }

    #[tokio::test]
    async fn mock_returns_scripted_responses_in_order() {
        let mock = MockTransport::new();
        mock.push_response(response(200));
        mock.push_response(response(201));
        let request = PreparedRequest::new("GET", "https://example.com");
        let token = CancellationToken::new();
        let first = mock
            .send(&request, &SendOptions::default(), token.clone())
            .await
            .expect("first response");
        let second = mock
            .send(&request, &SendOptions::default(), token)
            .await
            .expect("second response");
        assert_eq!((first.status, second.status), (200, 201));
        assert_eq!(mock.received().len(), 2);
    }

    #[tokio::test]
    async fn mock_propagates_errors_and_records_requests() {
        let mock = MockTransport::new();
        mock.push_error(SendError::Connect {
            host: "example.com".to_owned(),
            message: "refused".to_owned(),
        });
        let request = PreparedRequest::new("POST", "https://example.com").with_body(vec![1, 2, 3]);
        let error = mock
            .send(&request, &SendOptions::default(), CancellationToken::new())
            .await
            .expect_err("scripted error");
        assert_eq!(error.kind(), SendErrorKind::Connect);
        assert_eq!(mock.received(), vec![request]);
    }

    #[tokio::test]
    async fn cancelled_token_short_circuits_the_mock() {
        let mock = MockTransport::new();
        mock.push_response(response(200));
        let token = CancellationToken::new();
        token.cancel();
        let error = mock
            .send(
                &PreparedRequest::new("GET", "https://example.com"),
                &SendOptions::default(),
                token,
            )
            .await
            .expect_err("cancelled");
        assert_eq!(error.kind(), SendErrorKind::Cancelled);
        assert_eq!(mock.received().len(), 0);
    }

    #[tokio::test]
    async fn empty_script_is_a_typed_error() {
        let mock = MockTransport::new();
        let error = mock
            .send(
                &PreparedRequest::new("GET", "https://example.com"),
                &SendOptions::default(),
                CancellationToken::new(),
            )
            .await
            .expect_err("empty script");
        assert_eq!(error.kind(), SendErrorKind::Io);
    }

    #[tokio::test]
    async fn mock_is_object_safe() {
        let transport: SharedTransport = Arc::new(MockTransport::new());
        let result = transport
            .send(
                &PreparedRequest::new("GET", "https://example.com"),
                &SendOptions::default(),
                CancellationToken::new(),
            )
            .await;
        assert_eq!(result.expect_err("empty script").kind(), SendErrorKind::Io);
    }

    #[test]
    fn body_limit_truncates_and_reports() {
        let mut body = vec![7; 10];
        assert!(enforce_body_limit(&mut body, 4));
        assert_eq!(body, vec![7; 4]);
        let mut small = vec![1, 2];
        assert!(!enforce_body_limit(&mut small, 4));
        assert_eq!(small, vec![1, 2]);
    }

    #[test]
    fn cancelled_helper_matches_token_state() {
        let token = CancellationToken::new();
        assert!(cancelled(&token).is_ok());
        token.cancel();
        assert_eq!(
            cancelled(&token).expect_err("cancelled").kind(),
            SendErrorKind::Cancelled
        );
    }
}
