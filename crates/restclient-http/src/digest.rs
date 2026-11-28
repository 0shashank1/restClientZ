//! Pure HTTP Digest authentication primitives (RFC 2617/7616 MD5).
//!
//! Credentials are kept out of the `Authorization` header on a prepared
//! request. This module parses the user-facing `Digest user:pass` /
//! `Digest user pass` shorthand into opaque credentials, parses a
//! `WWW-Authenticate` challenge, and builds the retry header. All errors are
//! fixed strings so neither challenges nor credentials reach logs.

use std::{
    collections::BTreeMap,
    fmt, process,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use md5::{Digest as _, Md5};
use thiserror::Error;
use url::Url;

/// Stable, value-free digest failures.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) enum DigestError {
    /// The `Digest` authorization value did not contain a user/password pair.
    #[error("invalid Digest credentials")]
    InvalidCredentials,
    /// The challenge had no realm.
    #[error("Digest challenge is missing realm")]
    MissingRealm,
    /// The challenge had no nonce.
    #[error("Digest challenge is missing nonce")]
    MissingNonce,
    /// The challenge parameters could not be parsed.
    #[error("Digest challenge is malformed")]
    MalformedChallenge,
    /// The challenge requested an algorithm other than MD5/MD5-sess.
    #[error("Digest algorithm is not supported")]
    UnsupportedAlgorithm,
    /// The challenge requested a quality of protection other than `auth`.
    #[error("Digest qop is not supported")]
    UnsupportedQop,
}

/// Credentials parsed from `Digest user:pass` or `Digest user pass`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct DigestCredentials {
    username: String,
    password: String,
}

impl fmt::Debug for DigestCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DigestCredentials(***)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Algorithm {
    Md5,
    Md5Session,
}

impl Algorithm {
    const fn label(self) -> &'static str {
        match self {
            Self::Md5 => "MD5",
            Self::Md5Session => "MD5-sess",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QualityOfProtection {
    Auth,
}

impl QualityOfProtection {
    const fn label(self) -> &'static str {
        match self {
            Self::Auth => "auth",
        }
    }
}

/// A supported `WWW-Authenticate: Digest` challenge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DigestChallenge {
    realm: String,
    nonce: String,
    algorithm: Algorithm,
    qop: Option<QualityOfProtection>,
    opaque: Option<String>,
}

/// Parses the user-facing digest authorization shorthand.
///
/// `Ok(None)` means the value belongs to another scheme and should follow the
/// ordinary header path. Any error is value-free.
pub(crate) fn parse_credentials(value: &str) -> Result<Option<DigestCredentials>, DigestError> {
    let trimmed = value.trim();
    let Some((scheme, credentials)) = trimmed.split_once(char::is_whitespace) else {
        if trimmed.eq_ignore_ascii_case("digest") {
            return Err(DigestError::InvalidCredentials);
        }
        return Ok(None);
    };
    if !scheme.eq_ignore_ascii_case("digest") {
        return Ok(None);
    }
    let credentials = credentials.trim();
    let pair = if let Some((username, password)) = credentials.split_once(':') {
        (username, password)
    } else if let Some((username, password)) = credentials.split_once(char::is_whitespace) {
        (username, password.trim())
    } else {
        return Err(DigestError::InvalidCredentials);
    };
    if pair.0.is_empty() {
        return Err(DigestError::InvalidCredentials);
    }
    Ok(Some(DigestCredentials {
        username: pair.0.to_owned(),
        password: pair.1.to_owned(),
    }))
}

/// Parses one `WWW-Authenticate` value.
///
/// `Ok(None)` means the value is not a `Digest` challenge.
pub(crate) fn parse_challenge(value: &str) -> Result<Option<DigestChallenge>, DigestError> {
    let trimmed = value.trim();
    let Some((scheme, parameters)) = trimmed.split_once(char::is_whitespace) else {
        return Ok(None);
    };
    if !scheme.eq_ignore_ascii_case("digest") {
        return Ok(None);
    }
    let parameters = parse_parameters(parameters)?;
    let realm = parameters
        .get("realm")
        .ok_or(DigestError::MissingRealm)?
        .clone();
    let nonce = parameters
        .get("nonce")
        .ok_or(DigestError::MissingNonce)?
        .clone();
    let algorithm = match parameters.get("algorithm").map(String::as_str) {
        None => Algorithm::Md5,
        Some(value) if value.eq_ignore_ascii_case("MD5") => Algorithm::Md5,
        Some(value) if value.eq_ignore_ascii_case("MD5-sess") => Algorithm::Md5Session,
        Some(_) => return Err(DigestError::UnsupportedAlgorithm),
    };
    let qop = match parameters.get("qop") {
        None => None,
        Some(value)
            if value
                .split(',')
                .any(|candidate| candidate.trim().eq_ignore_ascii_case("auth")) =>
        {
            Some(QualityOfProtection::Auth)
        }
        Some(_) => return Err(DigestError::UnsupportedQop),
    };
    Ok(Some(DigestChallenge {
        realm,
        nonce,
        algorithm,
        qop,
        opaque: parameters.get("opaque").cloned(),
    }))
}

/// Builds one `Authorization` value for a challenge and request.
pub(crate) fn authorization(
    credentials: &DigestCredentials,
    challenge: &DigestChallenge,
    method: &str,
    url: &Url,
) -> String {
    let uri = request_uri(url);
    let cnonce = generate_cnonce();
    let response = response_digest(credentials, challenge, method, &uri, &cnonce);
    let mut parts = vec![
        format!("username={}", quote(&credentials.username)),
        format!("realm={}", quote(&challenge.realm)),
        format!("nonce={}", quote(&challenge.nonce)),
        format!("uri={}", quote(&uri)),
        format!("response={}", quote(&response)),
        format!("algorithm={}", challenge.algorithm.label()),
    ];
    if let Some(opaque) = &challenge.opaque {
        parts.push(format!("opaque={}", quote(opaque)));
    }
    if let Some(qop) = challenge.qop {
        parts.push(format!("qop={}", qop.label()));
        parts.push("nc=00000001".to_owned());
        parts.push(format!("cnonce={}", quote(&cnonce)));
    }
    format!("Digest {}", parts.join(", "))
}

fn response_digest(
    credentials: &DigestCredentials,
    challenge: &DigestChallenge,
    method: &str,
    uri: &str,
    cnonce: &str,
) -> String {
    let mut ha1 = md5_hex(format!(
        "{}:{}:{}",
        credentials.username, challenge.realm, credentials.password
    ));
    if challenge.algorithm == Algorithm::Md5Session {
        ha1 = md5_hex(format!("{ha1}:{}:{cnonce}", challenge.nonce));
    }
    let ha2 = md5_hex(format!("{method}:{uri}"));
    let response = match challenge.qop {
        Some(qop) => md5_hex(format!(
            "{ha1}:{}:00000001:{cnonce}:{}:{ha2}",
            challenge.nonce,
            qop.label()
        )),
        None => md5_hex(format!("{ha1}:{}:{ha2}", challenge.nonce)),
    };
    response
}

fn request_uri(url: &Url) -> String {
    let mut uri = url.path().to_owned();
    if uri.is_empty() {
        uri.push('/');
    }
    if let Some(query) = url.query() {
        uri.push('?');
        uri.push_str(query);
    }
    uri
}

fn parse_parameters(input: &str) -> Result<BTreeMap<String, String>, DigestError> {
    let characters: Vec<char> = input.chars().collect();
    let mut index = 0;
    let mut parameters = BTreeMap::new();
    while index < characters.len() {
        skip_whitespace(&characters, &mut index);
        if index == characters.len() {
            break;
        }
        if characters[index] == ',' {
            index += 1;
            continue;
        }
        let key_start = index;
        while index < characters.len()
            && !characters[index].is_whitespace()
            && !matches!(characters[index], '=' | ',')
        {
            index += 1;
        }
        if index == key_start {
            return Err(DigestError::MalformedChallenge);
        }
        let key = characters[key_start..index].iter().collect::<String>();
        skip_whitespace(&characters, &mut index);
        if index == characters.len() || characters[index] != '=' {
            return Err(DigestError::MalformedChallenge);
        }
        index += 1;
        skip_whitespace(&characters, &mut index);
        let value = if index < characters.len() && characters[index] == '"' {
            index += 1;
            let mut value = String::new();
            let mut closed = false;
            while index < characters.len() {
                let character = characters[index];
                index += 1;
                if character == '\\' {
                    if index == characters.len() {
                        return Err(DigestError::MalformedChallenge);
                    }
                    value.push(characters[index]);
                    index += 1;
                } else if character == '"' {
                    closed = true;
                    break;
                } else {
                    value.push(character);
                }
            }
            if !closed {
                return Err(DigestError::MalformedChallenge);
            }
            value
        } else {
            let value_start = index;
            while index < characters.len()
                && !characters[index].is_whitespace()
                && characters[index] != ','
            {
                index += 1;
            }
            if index == value_start {
                return Err(DigestError::MalformedChallenge);
            }
            characters[value_start..index].iter().collect::<String>()
        };
        parameters.insert(key.to_ascii_lowercase(), value);
        skip_whitespace(&characters, &mut index);
        if index == characters.len() {
            break;
        }
        if characters[index] != ',' {
            return Err(DigestError::MalformedChallenge);
        }
        index += 1;
    }
    Ok(parameters)
}

fn skip_whitespace(characters: &[char], index: &mut usize) {
    while *index < characters.len() && characters[*index].is_whitespace() {
        *index += 1;
    }
}

fn md5_hex(data: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    let mut hasher = Md5::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut result = String::with_capacity(32);
    for byte in &digest {
        let _ = write!(result, "{byte:02x}");
    }
    result
}

fn generate_cnonce() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let seed = format!(
        "{nanos}:{}:{}",
        process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    md5_hex(seed.as_bytes())
}

fn quote(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        if matches!(character, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::{
        parse_challenge, parse_credentials, response_digest, Algorithm, DigestChallenge,
        DigestCredentials, DigestError, QualityOfProtection,
    };

    fn credentials() -> DigestCredentials {
        DigestCredentials {
            username: "Mufasa".to_owned(),
            password: "Circle Of Life".to_owned(),
        }
    }

    fn challenge() -> DigestChallenge {
        DigestChallenge {
            realm: "testrealm@host.com".to_owned(),
            nonce: "dcd98b7102dd2f0e8b11d0f600bfb0c093".to_owned(),
            algorithm: Algorithm::Md5,
            qop: Some(QualityOfProtection::Auth),
            opaque: None,
        }
    }

    #[test]
    fn rfc_2617_response_vector() {
        assert_eq!(
            response_digest(
                &credentials(),
                &challenge(),
                "GET",
                "/dir/index.html",
                "0a4f113b"
            ),
            "6629fae49393a05397450978507c4ef1"
        );
    }

    #[test]
    fn md5_session_response_vector() {
        let mut session = challenge();
        session.algorithm = Algorithm::Md5Session;
        assert_eq!(
            response_digest(
                &credentials(),
                &session,
                "GET",
                "/dir/index.html",
                "0a4f113b"
            ),
            "8e3825c57e897f5a0dec6c2d4e5059d0"
        );
    }

    #[test]
    fn parses_credentials_without_echoing_them() {
        assert_eq!(
            parse_credentials("Digest user:pass").expect("colon pair"),
            Some(DigestCredentials {
                username: "user".to_owned(),
                password: "pass".to_owned()
            })
        );
        assert_eq!(
            parse_credentials("Digest user pass").expect("space pair"),
            Some(DigestCredentials {
                username: "user".to_owned(),
                password: "pass".to_owned()
            })
        );
        assert_eq!(
            parse_credentials("Bearer token").expect("other scheme"),
            None
        );
        assert_eq!(
            parse_credentials("Digest user").expect_err("missing password"),
            DigestError::InvalidCredentials
        );
        assert!(!format!("{:?}", credentials()).contains("Circle Of Life"));
    }

    #[test]
    fn parses_challenges_and_rejects_unsupported_options() {
        let parsed = parse_challenge(
            "Digest realm=\"test@host\", nonce=\"abc\", algorithm=MD5-sess, qop=\"auth,auth-int\", opaque=\"op\"",
        )
        .expect("valid challenge")
        .expect("digest challenge");
        assert_eq!(parsed.algorithm, Algorithm::Md5Session);
        assert_eq!(parsed.qop, Some(QualityOfProtection::Auth));
        assert_eq!(parsed.opaque.as_deref(), Some("op"));

        assert!(parse_challenge("Basic realm=\"x\"")
            .expect("other scheme")
            .is_none());
        assert_eq!(
            parse_challenge("Digest realm=\"x\"").expect_err("missing nonce"),
            DigestError::MissingNonce
        );
        assert_eq!(
            parse_challenge("Digest realm=\"x\", nonce=\"n\", algorithm=SHA-256")
                .expect_err("unsupported algorithm"),
            DigestError::UnsupportedAlgorithm
        );
        assert_eq!(
            parse_challenge("Digest realm=\"x\", nonce=\"n\", qop=auth-int")
                .expect_err("unsupported qop"),
            DigestError::UnsupportedQop
        );
        assert_eq!(
            parse_challenge("Digest realm=\"x, nonce=\"n\"").expect_err("unterminated quote"),
            DigestError::MalformedChallenge
        );
    }
}
