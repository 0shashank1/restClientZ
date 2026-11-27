//! In-memory cookie jar with explicit, inspectable semantics.
//!
//! The jar wraps `cookie_store` so domain/path/expiry matching is correct
//! while keeping storage policy under our control (the LSP decides when to
//! persist it and `@no-cookie-jar` simply bypasses it).

use std::io::Cursor;

use cookie_store::{serde::json as cookie_json, CookieStore};
use url::Url;

use crate::SendError;

/// A bounded-by-policy collection of cookies for one workspace/session.
#[derive(Clone, Default)]
pub struct CookieJar {
    store: CookieStore,
}

impl CookieJar {
    /// Creates an empty jar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            store: CookieStore::new(),
        }
    }

    /// Records one `Set-Cookie` header value for `request_url`.
    ///
    /// Malformed cookies are ignored rather than failing the send, matching
    /// browser behaviour.
    ///
    /// # Errors
    ///
    /// Returns [`SendError::InvalidUrl`] when `request_url` cannot be parsed.
    pub fn store_response_header(
        &mut self,
        header_value: &str,
        request_url: &str,
    ) -> Result<(), SendError> {
        let url = Url::parse(request_url).map_err(|error| SendError::InvalidUrl {
            url: request_url.to_owned(),
            message: error.to_string(),
        })?;
        let _ = self.store.parse(header_value, &url);
        Ok(())
    }

    /// Builds the `Cookie` header for `request_url`, if any cookies match.
    ///
    /// # Errors
    ///
    /// Returns [`SendError::InvalidUrl`] when `request_url` cannot be parsed.
    pub fn request_header(&self, request_url: &str) -> Result<Option<String>, SendError> {
        let url = Url::parse(request_url).map_err(|error| SendError::InvalidUrl {
            url: request_url.to_owned(),
            message: error.to_string(),
        })?;
        let cookies = self.store.matches(&url);
        if cookies.is_empty() {
            return Ok(None);
        }
        let pairs = cookies
            .into_iter()
            .map(|cookie| format!("{}={}", cookie.name(), cookie.value()));
        Ok(Some(pairs.collect::<Vec<_>>().join("; ")))
    }

    /// Removes all cookies.
    pub fn clear(&mut self) {
        self.store.clear();
    }

    /// Counts cookies that have not expired.
    #[must_use]
    pub fn len(&self) -> usize {
        self.store.iter_unexpired().count()
    }

    /// Returns true when no unexpired cookies remain.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Serializes all cookies, including session cookies, as JSON for
    /// LSP-side persistence.
    ///
    /// # Errors
    ///
    /// Returns [`SendError::Io`] when serialization or UTF-8 conversion fails.
    pub fn to_json(&self) -> Result<String, SendError> {
        let mut buffer = Vec::new();
        cookie_json::save_incl_expired_and_nonpersistent(&self.store, &mut buffer).map_err(
            |error| SendError::Io {
                message: error.to_string(),
            },
        )?;
        String::from_utf8(buffer).map_err(|error| SendError::Io {
            message: error.to_string(),
        })
    }

    /// Restores cookies from JSON previously produced by [`Self::to_json`].
    ///
    /// # Errors
    ///
    /// Returns [`SendError::Io`] when the JSON cannot be deserialized.
    pub fn from_json(json: &str) -> Result<Self, SendError> {
        let store =
            cookie_json::load_all(Cursor::new(json.as_bytes())).map_err(|error| SendError::Io {
                message: error.to_string(),
            })?;
        Ok(Self { store })
    }
}

impl std::fmt::Debug for CookieJar {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CookieJar")
            .field("cookies", &self.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)] // fixed fixtures must succeed or the test should fail loudly
mod tests {
    use super::CookieJar;

    const URL: &str = "https://example.com/api";

    #[test]
    fn stores_and_sends_matching_cookies() {
        let mut jar = CookieJar::new();
        assert!(jar.is_empty());
        jar.store_response_header("session=abc; Path=/", URL)
            .expect("store cookie");
        assert_eq!(jar.len(), 1);
        assert_eq!(
            jar.request_header(URL).expect("cookie header").as_deref(),
            Some("session=abc")
        );
        assert_eq!(
            jar.request_header("https://other.test/api")
                .expect("cookie header"),
            None
        );
    }

    #[test]
    fn overwrites_cookies_with_the_same_name() {
        let mut jar = CookieJar::new();
        jar.store_response_header("session=one; Path=/", URL)
            .expect("first cookie");
        jar.store_response_header("session=two; Path=/", URL)
            .expect("second cookie");
        assert_eq!(jar.len(), 1);
        assert_eq!(
            jar.request_header(URL).expect("cookie header").as_deref(),
            Some("session=two")
        );
    }

    #[test]
    fn clear_and_json_round_trip() {
        let mut jar = CookieJar::new();
        jar.store_response_header("session=abc; Path=/", URL)
            .expect("store cookie");
        let json = jar.to_json().expect("serialize");
        let restored = CookieJar::from_json(&json).expect("deserialize");
        assert_eq!(
            restored
                .request_header(URL)
                .expect("cookie header")
                .as_deref(),
            Some("session=abc")
        );
        jar.clear();
        assert!(jar.is_empty());
    }

    #[test]
    fn invalid_url_is_typed() {
        let mut jar = CookieJar::new();
        let error = jar
            .store_response_header("a=b", "not a url")
            .expect_err("invalid URL");
        assert_eq!(error.kind(), crate::SendErrorKind::InvalidUrl);
    }

    #[test]
    fn debug_never_prints_cookie_values() {
        let mut jar = CookieJar::new();
        jar.store_response_header("session=hunter2; Path=/", URL)
            .expect("store cookie");
        let debug = format!("{jar:?}");
        assert!(!debug.contains("hunter2"));
    }
}
