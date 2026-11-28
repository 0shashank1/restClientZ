//! Real HTTP transport built on reqwest with rustls and no OpenSSL.

use std::{
    sync::{Arc, Mutex, Once},
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::{stream::Stream, StreamExt};
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, SET_COOKIE, WWW_AUTHENTICATE},
    redirect, Client, Method, Proxy, Response, StatusCode, Url,
};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::{
    cancelled,
    digest::{self, DigestChallenge, DigestError},
    CookieJar, Header, PreparedRequest, ProxyConfig, RawResponse, SendError, SendOptions, Timing,
    Transport,
};

static TLS_PROVIDER: Once = Once::new();

/// Installs the pure-Rust ring provider once per process. reqwest is compiled
/// with `rustls-no-provider`, so no provider exists until this runs.
fn install_tls_provider() {
    TLS_PROVIDER.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Sends requests with reqwest. Cookies are held in a shared [`CookieJar`] so
/// the LSP can persist or clear them independently of a client instance.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    cookie_jar: Arc<Mutex<CookieJar>>,
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestTransport {
    /// Creates a transport with a fresh, empty cookie jar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cookie_jar: Arc::new(Mutex::new(CookieJar::new())),
        }
    }

    /// Creates a transport that shares `cookie_jar` with the caller.
    #[must_use]
    pub fn with_cookie_jar(cookie_jar: Arc<Mutex<CookieJar>>) -> Self {
        Self { cookie_jar }
    }

    /// Returns the shared cookie jar handle.
    #[must_use]
    pub fn cookie_jar(&self) -> &Arc<Mutex<CookieJar>> {
        &self.cookie_jar
    }

    fn store_cookies(&self, response: &Response, options: &SendOptions, url: &str) {
        if !options.use_cookies {
            return;
        }
        for value in &response.headers().get_all(SET_COOKIE) {
            if let Ok(text) = value.to_str() {
                if let Ok(mut jar) = self.cookie_jar.lock() {
                    let _ = jar.store_response_header(text, url);
                }
            }
        }
    }

    async fn complete_response(
        &self,
        response: Response,
        started: Instant,
        ttfb: Duration,
        options: &SendOptions,
        cancel: &CancellationToken,
    ) -> Result<RawResponse, SendError> {
        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or_default()
            .to_owned();
        let version = format!("{:?}", response.version());
        let final_url = response.url().to_string();
        let headers = response_headers(response.headers());
        self.store_cookies(&response, options, &final_url);

        let limit = options.max_body_bytes;
        let stream = response.bytes_stream();
        let (body, truncated) = match options.read_timeout {
            Some(duration) if !duration.is_zero() => {
                match tokio::time::timeout(duration, read_body(stream, limit, cancel)).await {
                    Ok(result) => result?,
                    Err(_) => {
                        return Err(SendError::Timeout {
                            phase: "read",
                            message: "read timeout elapsed".to_owned(),
                        })
                    }
                }
            }
            _ => read_body(stream, limit, cancel).await?,
        };
        let total = started.elapsed();
        Ok(RawResponse {
            status,
            status_text,
            version,
            headers,
            body,
            timing: Timing {
                total,
                dns: None,
                connect: None,
                tls: None,
                ttfb: Some(ttfb),
                download: Some(total.saturating_sub(ttfb)),
            },
            truncated,
            url: final_url,
        })
    }
}

fn auth_error(error: &DigestError) -> SendError {
    let reason = match error {
        DigestError::InvalidCredentials => "invalid digest credentials",
        DigestError::MissingRealm => "missing digest realm",
        DigestError::MissingNonce => "missing digest nonce",
        DigestError::MalformedChallenge => "malformed digest challenge",
        DigestError::UnsupportedAlgorithm => "unsupported digest algorithm",
        DigestError::UnsupportedQop => "unsupported digest qop",
    };
    SendError::Auth { reason }
}

fn digest_challenge(response: &Response) -> Result<DigestChallenge, SendError> {
    for value in response.headers().get_all(WWW_AUTHENTICATE) {
        let Ok(text) = value.to_str() else {
            continue;
        };
        match digest::parse_challenge(text) {
            Ok(Some(challenge)) => return Ok(challenge),
            Ok(None) => {}
            Err(error) => return Err(auth_error(&error)),
        }
    }
    Err(SendError::Auth {
        reason: "no digest challenge",
    })
}

fn invalid_url(url: &str, message: impl Into<String>) -> SendError {
    SendError::InvalidUrl {
        url: url.to_owned(),
        message: message.into(),
    }
}

fn parse_url(url: &str) -> Result<Url, SendError> {
    let parsed = Url::parse(url).map_err(|error| invalid_url(url, error.to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(invalid_url(
            url,
            format!("unsupported scheme '{}'", parsed.scheme()),
        ));
    }
    Ok(parsed)
}

fn excluded(host: Option<&str>, exclusions: &[String]) -> bool {
    let Some(host) = host else {
        return false;
    };
    let lowered = host.to_ascii_lowercase();
    exclusions.iter().any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        !entry.is_empty() && (lowered == entry || lowered.ends_with(&format!(".{entry}")))
    })
}

fn env_proxy(url: &Url) -> Option<Url> {
    let names: &[&str] = match url.scheme() {
        "https" => &["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"],
        _ => &["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"],
    };
    names
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .filter(|value| !value.trim().is_empty())
        .and_then(|value| Url::parse(&value).ok())
}

fn proxy_for(config: &ProxyConfig, url: &Url) -> Result<Option<Proxy>, SendError> {
    match config {
        ProxyConfig::System => Ok(env_proxy(url)
            .map(|target| Proxy::custom(move |_requested: &Url| Some(target.clone())))),
        ProxyConfig::All {
            url: proxy,
            exclude_hosts,
        }
        | ProxyConfig::Http {
            url: proxy,
            exclude_hosts,
        }
        | ProxyConfig::Https {
            url: proxy,
            exclude_hosts,
        } => {
            let allowed = match config {
                ProxyConfig::Http { .. } => url.scheme() == "http",
                ProxyConfig::Https { .. } => url.scheme() == "https",
                ProxyConfig::All { .. } => true,
                ProxyConfig::System => false,
            };
            if !allowed || excluded(url.host_str(), exclude_hosts) {
                return Ok(None);
            }
            let target = Url::parse(proxy).map_err(|error| SendError::Proxy {
                message: error.to_string(),
            })?;
            Ok(Some(Proxy::custom(move |_requested: &Url| {
                Some(target.clone())
            })))
        }
    }
}

fn headers_from(named: &[Header]) -> Result<HeaderMap, SendError> {
    let mut headers = HeaderMap::new();
    for header in named {
        let name = HeaderName::from_bytes(header.name.as_bytes()).map_err(|error| {
            SendError::InvalidHeader {
                name: header.name.clone(),
                message: error.to_string(),
            }
        })?;
        let value =
            HeaderValue::from_str(&header.value).map_err(|error| SendError::InvalidHeader {
                name: header.name.clone(),
                message: error.to_string(),
            })?;
        headers.append(name, value);
    }
    Ok(headers)
}

fn build_client(options: &SendOptions, proxy: Option<Proxy>) -> Result<Client, SendError> {
    let mut builder = Client::builder()
        .gzip(true)
        .brotli(true)
        .deflate(true)
        .danger_accept_invalid_certs(!options.reject_unauthorized);
    builder = if options.follow_redirects {
        builder.redirect(redirect::Policy::limited(options.max_redirects))
    } else {
        builder.redirect(redirect::Policy::none())
    };
    if !options.timeout.is_zero() {
        builder = builder.timeout(options.timeout);
    }
    if !options.connect_timeout.is_zero() {
        builder = builder.connect_timeout(options.connect_timeout);
    }
    if let Some(proxy) = proxy {
        builder = builder.proxy(proxy);
    }
    builder = builder.default_headers(headers_from(&options.default_headers)?);
    if let Some(user_agent) = options.user_agent.as_deref() {
        builder = builder.user_agent(user_agent);
    }
    builder.build().map_err(|error| SendError::Io {
        message: error.to_string(),
    })
}

fn classify_send_error(error: &reqwest::Error) -> SendError {
    let message = error.to_string();
    if error.is_timeout() {
        return SendError::Timeout {
            phase: "total",
            message,
        };
    }
    if error.is_connect() {
        let lowered = message.to_ascii_lowercase();
        let host = "target".to_owned();
        if lowered.contains("dns") || lowered.contains("name resolution") {
            return SendError::Dns { host, message };
        }
        return SendError::Connect { host, message };
    }
    if error.is_body() {
        return SendError::Io { message };
    }
    if error.is_builder() || error.is_request() {
        return SendError::InvalidHeader {
            name: "request".to_owned(),
            message,
        };
    }
    let lowered = message.to_ascii_lowercase();
    if lowered.contains("tls") || lowered.contains("certificate") || lowered.contains("rustls") {
        return SendError::Tls {
            host: "target".to_owned(),
            message,
        };
    }
    SendError::Io { message }
}

fn response_headers(headers: &HeaderMap) -> Vec<Header> {
    headers
        .iter()
        .map(|(name, value)| {
            Header::new(name.as_str(), value.to_str().unwrap_or_default().to_owned())
        })
        .collect()
}

async fn read_body(
    mut stream: impl Stream<Item = Result<Bytes, reqwest::Error>> + Unpin,
    limit: usize,
    cancel: &CancellationToken,
) -> Result<(Vec<u8>, bool), SendError> {
    let mut body = Vec::new();
    let mut truncated = false;
    loop {
        cancelled(cancel)?;
        let Some(chunk) = stream.next().await else {
            break;
        };
        let chunk = chunk.map_err(|error| classify_send_error(&error))?;
        if body.len().saturating_add(chunk.len()) > limit {
            let remaining = limit.saturating_sub(body.len());
            body.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, truncated))
}

#[async_trait]
impl Transport for ReqwestTransport {
    async fn send(
        &self,
        request: &PreparedRequest,
        options: &SendOptions,
        cancel: CancellationToken,
    ) -> Result<RawResponse, SendError> {
        cancelled(&cancel)?;
        install_tls_provider();
        let started = Instant::now();
        let url = parse_url(&request.url)?;
        if !options.reject_unauthorized {
            tracing::warn!(
                host = url.host_str().unwrap_or("unknown"),
                "TLS certificate verification disabled by explicit setting"
            );
        }
        let proxy = options
            .proxy
            .as_ref()
            .map(|config| proxy_for(config, &url))
            .transpose()?
            .flatten();
        let client = build_client(options, proxy)?;
        let method = Method::from_bytes(request.method.as_bytes()).map_err(|error| {
            SendError::InvalidHeader {
                name: "method".to_owned(),
                message: error.to_string(),
            }
        })?;
        let mut request_headers = headers_from(&request.headers)?;
        if options.use_cookies {
            let cookie_header = self
                .cookie_jar
                .lock()
                .ok()
                .and_then(|jar| jar.request_header(&request.url).ok().flatten());
            if let Some(cookies) = cookie_header {
                if let Ok(value) = HeaderValue::from_str(&cookies) {
                    request_headers.insert(reqwest::header::COOKIE, value);
                }
            }
        }
        let send_request = |headers: HeaderMap| {
            client
                .request(method.clone(), url.clone())
                .headers(headers)
                .body(request.body.clone())
        };

        let response = tokio::select! {
            () = cancel.cancelled() => return Err(SendError::Cancelled),
            result = send_request(request_headers.clone()).send() => {
                result.map_err(|error| classify_send_error(&error))?
            }
        };
        let ttfb = started.elapsed();
        if response.status() == StatusCode::UNAUTHORIZED {
            if let Some(credentials) = &request.digest_auth {
                let challenge = digest_challenge(&response)?;
                self.store_cookies(&response, options, &request.url);
                let value = digest::authorization(credentials, &challenge, &request.method, &url);
                let header = HeaderValue::from_str(&value).map_err(|_| SendError::Auth {
                    reason: "invalid digest header",
                })?;
                let mut retry_headers = request_headers;
                retry_headers.insert(AUTHORIZATION, header);
                let retry = tokio::select! {
                    () = cancel.cancelled() => return Err(SendError::Cancelled),
                    result = send_request(retry_headers).send() => {
                        result.map_err(|error| classify_send_error(&error))?
                    }
                };
                return self
                    .complete_response(retry, started, started.elapsed(), options, &cancel)
                    .await;
            }
        }
        self.complete_response(response, started, ttfb, options, &cancel)
            .await
    }
}
