//! Pure importer for pasted cURL commands.
//!
//! The result is canonical `.http` request text suitable for editor insertion.
//! No shell is invoked, no files are read, and diagnostics never echo argument
//! values, so a pasted credential cannot leak through an error message.

use std::{
    error::Error,
    fmt::{self, Display, Formatter},
};

const MULTIPART_BOUNDARY: &str = "restclient-import-boundary";

/// Category of a cURL import failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CurlImportErrorKind {
    /// The command contained no tokens.
    EmptyCommand,
    /// No HTTP(S) URL was found.
    MissingUrl,
    /// More than one URL was found.
    MultipleUrls,
    /// The URL was not an HTTP(S) URL.
    InvalidUrl,
    /// An option was unknown or intentionally unsupported.
    UnsupportedOption,
    /// A header argument was not `Name: value`.
    InvalidHeader,
    /// A cookie argument was a cookie jar file instead of a cookie value.
    UnsupportedCookieFile,
    /// A form field argument was malformed.
    InvalidFormField,
    /// A quoted argument ended without a closing quote.
    InvalidEscape,
    /// Both URL-encoded data and multipart fields were supplied.
    ConflictingBody,
}

/// A failure while converting a cURL command to `.http` text.
///
/// The display text is always fixed; it never includes any part of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurlImportError {
    kind: CurlImportErrorKind,
}

impl CurlImportError {
    /// Returns the stable category of this failure.
    #[must_use]
    pub const fn kind(&self) -> CurlImportErrorKind {
        self.kind
    }

    const fn new(kind: CurlImportErrorKind) -> Self {
        Self { kind }
    }
}

impl Display for CurlImportError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            CurlImportErrorKind::EmptyCommand => "cURL command is empty",
            CurlImportErrorKind::MissingUrl => "cURL command has no URL",
            CurlImportErrorKind::MultipleUrls => "cURL command has more than one URL",
            CurlImportErrorKind::InvalidUrl => "cURL URL must use http or https",
            CurlImportErrorKind::UnsupportedOption => "unsupported cURL option",
            CurlImportErrorKind::InvalidHeader => "cURL header must be Name: value",
            CurlImportErrorKind::UnsupportedCookieFile => "cURL cookie jar files are not supported",
            CurlImportErrorKind::InvalidFormField => "cURL form field must be name=value",
            CurlImportErrorKind::InvalidEscape => "cURL argument has an invalid escape",
            CurlImportErrorKind::ConflictingBody => {
                "cURL command mixes --data and --form arguments"
            }
        };
        formatter.write_str(message)
    }
}

impl Error for CurlImportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataKind {
    Raw,
    UrlEncoded,
}

#[derive(Debug, Default)]
struct ImportState {
    method: Option<String>,
    head: bool,
    url: Option<String>,
    headers: Vec<(String, String)>,
    cookies: Vec<String>,
    data: Vec<(DataKind, String)>,
    forms: Vec<(String, String)>,
    user: Option<String>,
}

/// Converts a pasted cURL command into canonical `.http` request text.
///
/// Supported arguments are the request line, `-X/--request`, `-H/--header`,
/// `-b/--cookie`, `-u/--user`, `-d/--data*`, `-F/--form`, `-A/--user-agent`,
/// `-e/--referer`, `-I/--head` and common no-op transport flags. An explicit
/// `Content-Type` is preserved; otherwise `-d` supplies a form content type and
/// `-F` supplies a multipart content type. Basic credentials are emitted as an
/// `Authorization: Basic user:password` header for the request preparer to
/// encode.
///
/// # Errors
///
/// Returns a fixed, value-free [`CurlImportError`] for malformed or unsupported
/// commands. Argument text is never included in the error.
#[must_use = "curl_to_http returns the imported request text"]
pub fn curl_to_http(input: &str) -> Result<String, CurlImportError> {
    let tokens = tokenize(input)?;
    let state = parse_tokens(&tokens)?;
    Ok(render(&state))
}

fn tokenize(input: &str) -> Result<Vec<String>, CurlImportError> {
    let normalized = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut chars = normalized.chars().peekable();
    let mut tokens = Vec::new();

    while chars.peek().is_some() {
        match chars.peek().copied() {
            Some(character) if character.is_whitespace() => {
                chars.next();
            }
            Some('#') => {
                while chars.peek().is_some_and(|character| *character != '\n') {
                    chars.next();
                }
            }
            Some(_) => {
                let mut token = String::new();
                while let Some(character) = chars.peek().copied() {
                    if character.is_whitespace() {
                        break;
                    }
                    match character {
                        '\'' => {
                            chars.next();
                            read_quote(&mut chars, '\'', false, &mut token)?;
                        }
                        '"' => {
                            chars.next();
                            read_quote(&mut chars, '"', true, &mut token)?;
                        }
                        '$' => {
                            chars.next();
                            if chars.peek() == Some(&'\'') {
                                chars.next();
                                read_ansi_quote(&mut chars, &mut token)?;
                            } else {
                                token.push('$');
                            }
                        }
                        '\\' => {
                            chars.next();
                            let Some(escaped) = chars.next() else {
                                return Err(CurlImportError::new(
                                    CurlImportErrorKind::InvalidEscape,
                                ));
                            };
                            token.push(escaped);
                        }
                        _ => {
                            chars.next();
                            token.push(character);
                        }
                    }
                }
                tokens.push(token);
            }
            None => break,
        }
    }

    if tokens.is_empty() {
        Err(CurlImportError::new(CurlImportErrorKind::EmptyCommand))
    } else {
        Ok(tokens)
    }
}

fn read_quote(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    end: char,
    double: bool,
    token: &mut String,
) -> Result<(), CurlImportError> {
    while let Some(character) = chars.next() {
        if character == end {
            return Ok(());
        }
        if double && character == '\\' {
            let Some(escaped) = chars.next() else {
                return Err(CurlImportError::new(CurlImportErrorKind::InvalidEscape));
            };
            match escaped {
                '\n' => {}
                '"' | '\\' | '$' | '`' => token.push(escaped),
                other => {
                    token.push('\\');
                    token.push(other);
                }
            }
        } else {
            token.push(character);
        }
    }
    Err(CurlImportError::new(CurlImportErrorKind::InvalidEscape))
}

fn read_ansi_quote(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    token: &mut String,
) -> Result<(), CurlImportError> {
    while let Some(character) = chars.next() {
        if character == '\'' {
            return Ok(());
        }
        if character != '\\' {
            token.push(character);
            continue;
        }
        let Some(escaped) = chars.next() else {
            return Err(CurlImportError::new(CurlImportErrorKind::InvalidEscape));
        };
        match escaped {
            'n' => token.push('\n'),
            'r' => token.push('\r'),
            't' => token.push('\t'),
            'a' => token.push('\u{7}'),
            'b' => token.push('\u{8}'),
            'f' => token.push('\u{c}'),
            'v' => token.push('\u{b}'),
            '\n' => {}
            'x' => {
                let high = chars
                    .next()
                    .and_then(|value| value.to_digit(16))
                    .ok_or_else(invalid_escape)?;
                let low = chars
                    .next()
                    .and_then(|value| value.to_digit(16))
                    .ok_or_else(invalid_escape)?;
                let byte = u8::try_from(high * 16 + low).map_err(|_| invalid_escape())?;
                token.push(char::from(byte));
            }
            other => token.push(other),
        }
    }
    Err(CurlImportError::new(CurlImportErrorKind::InvalidEscape))
}

fn invalid_escape() -> CurlImportError {
    CurlImportError::new(CurlImportErrorKind::InvalidEscape)
}

fn parse_tokens(tokens: &[String]) -> Result<ImportState, CurlImportError> {
    let mut state = ImportState::default();
    let mut index = usize::from(tokens.first().is_some_and(|token| token == "curl"));

    while index < tokens.len() {
        let token = tokens[index].as_str();
        if token == "--" {
            index += 1;
            let Some(url) = tokens.get(index) else {
                return Err(CurlImportError::new(CurlImportErrorKind::MissingUrl));
            };
            set_url(url, &mut state)?;
        } else if let Some(long) = token.strip_prefix("--") {
            let (name, attached) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            parse_long(name, attached, tokens, &mut index, &mut state)?;
        } else if token.starts_with('-') && token.len() > 1 {
            parse_short(token, tokens, &mut index, &mut state)?;
        } else if looks_like_url(token) {
            set_url(token, &mut state)?;
        } else {
            return Err(CurlImportError::new(CurlImportErrorKind::UnsupportedOption));
        }
        index += 1;
    }

    if state.url.is_none() {
        return Err(CurlImportError::new(CurlImportErrorKind::MissingUrl));
    }
    if !state.data.is_empty() && !state.forms.is_empty() {
        return Err(CurlImportError::new(CurlImportErrorKind::ConflictingBody));
    }
    Ok(state)
}

fn looks_like_url(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn set_url(value: &str, state: &mut ImportState) -> Result<(), CurlImportError> {
    if !looks_like_url(value) {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidUrl));
    }
    if state.url.replace(value.to_owned()).is_some() {
        return Err(CurlImportError::new(CurlImportErrorKind::MultipleUrls));
    }
    Ok(())
}

fn take_value(
    attached: Option<&str>,
    tokens: &[String],
    index: &mut usize,
) -> Result<String, CurlImportError> {
    if let Some(value) = attached {
        return Ok(value.to_owned());
    }
    *index += 1;
    tokens
        .get(*index)
        .cloned()
        .ok_or_else(|| CurlImportError::new(CurlImportErrorKind::UnsupportedOption))
}

fn parse_long(
    name: &str,
    attached: Option<&str>,
    tokens: &[String],
    index: &mut usize,
    state: &mut ImportState,
) -> Result<(), CurlImportError> {
    match name {
        "url" => set_url(&take_value(attached, tokens, index)?, state),
        "request" => {
            let value = take_value(attached, tokens, index)?;
            state.method = Some(value.to_ascii_uppercase());
            Ok(())
        }
        "header" => add_header(&take_value(attached, tokens, index)?, state),
        "cookie" => add_cookie(&take_value(attached, tokens, index)?, state),
        "user" => {
            state.user = Some(take_value(attached, tokens, index)?);
            Ok(())
        }
        "user-agent" => {
            add_literal_header("User-Agent", &take_value(attached, tokens, index)?, state)
        }
        "referer" => add_literal_header("Referer", &take_value(attached, tokens, index)?, state),
        "data" | "data-ascii" | "data-raw" | "data-binary" => {
            let value = take_value(attached, tokens, index)?;
            state.data.push((DataKind::Raw, value));
            Ok(())
        }
        "data-urlencode" => {
            let value = take_value(attached, tokens, index)?;
            let Some((name, encoded)) = value.split_once('=') else {
                return Err(CurlImportError::new(CurlImportErrorKind::InvalidFormField));
            };
            state.data.push((
                DataKind::UrlEncoded,
                format!("{}={}", percent_encode(name), percent_encode(encoded)),
            ));
            Ok(())
        }
        "form" => {
            let value = take_value(attached, tokens, index)?;
            add_form(&value, state)
        }
        "head" => {
            state.head = true;
            Ok(())
        }
        "compressed" | "location" | "silent" | "show-error" | "verbose" | "insecure"
        | "include" | "fail" | "fail-with-body" | "remote-name" => Ok(()),
        "output" | "cookie-jar" | "max-time" | "connect-timeout" | "retry" | "retry-delay" => {
            let _ = take_value(attached, tokens, index)?;
            Ok(())
        }
        _ => Err(CurlImportError::new(CurlImportErrorKind::UnsupportedOption)),
    }
}

fn parse_short(
    token: &str,
    tokens: &[String],
    index: &mut usize,
    state: &mut ImportState,
) -> Result<(), CurlImportError> {
    let characters: Vec<char> = token.chars().skip(1).collect();
    let mut position = 0;
    while position < characters.len() {
        let option = characters[position];
        let attached = if position + 1 < characters.len() {
            Some(characters[position + 1..].iter().collect::<String>())
        } else {
            None
        };
        match option {
            'X' => {
                let value = take_value(attached.as_deref(), tokens, index)?;
                state.method = Some(value.to_ascii_uppercase());
                return Ok(());
            }
            'H' => {
                add_header(&take_value(attached.as_deref(), tokens, index)?, state)?;
                return Ok(());
            }
            'b' => {
                add_cookie(&take_value(attached.as_deref(), tokens, index)?, state)?;
                return Ok(());
            }
            'u' => {
                state.user = Some(take_value(attached.as_deref(), tokens, index)?);
                return Ok(());
            }
            'A' => {
                let value = take_value(attached.as_deref(), tokens, index)?;
                add_literal_header("User-Agent", &value, state)?;
                return Ok(());
            }
            'e' => {
                let value = take_value(attached.as_deref(), tokens, index)?;
                add_literal_header("Referer", &value, state)?;
                return Ok(());
            }
            'd' => {
                let value = take_value(attached.as_deref(), tokens, index)?;
                state.data.push((DataKind::Raw, value));
                return Ok(());
            }
            'F' => {
                let value = take_value(attached.as_deref(), tokens, index)?;
                add_form(&value, state)?;
                return Ok(());
            }
            'o' | 'm' | 't' => {
                let _ = take_value(attached.as_deref(), tokens, index)?;
                return Ok(());
            }
            'I' => state.head = true,
            'L' | 's' | 'S' | 'v' | 'k' | 'i' | 'f' | 'O' => {}
            _ => return Err(CurlImportError::new(CurlImportErrorKind::UnsupportedOption)),
        }
        position += 1;
    }
    Ok(())
}

fn add_header(value: &str, state: &mut ImportState) -> Result<(), CurlImportError> {
    let Some((name, value)) = value.split_once(':') else {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidHeader));
    };
    let name = name.trim();
    let value = value.trim();
    if name.is_empty()
        || value.is_empty()
        || name.contains(['\r', '\n'])
        || value.contains(['\r', '\n'])
    {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidHeader));
    }
    state.headers.push((name.to_owned(), value.to_owned()));
    Ok(())
}

fn add_literal_header(
    name: &str,
    value: &str,
    state: &mut ImportState,
) -> Result<(), CurlImportError> {
    if value.is_empty() || value.contains(['\r', '\n']) {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidHeader));
    }
    state.headers.push((name.to_owned(), value.to_owned()));
    Ok(())
}

fn add_cookie(value: &str, state: &mut ImportState) -> Result<(), CurlImportError> {
    if value.starts_with('@') {
        return Err(CurlImportError::new(
            CurlImportErrorKind::UnsupportedCookieFile,
        ));
    }
    if value.is_empty() || value.contains(['\r', '\n']) {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidHeader));
    }
    state.cookies.push(value.to_owned());
    Ok(())
}

fn add_form(value: &str, state: &mut ImportState) -> Result<(), CurlImportError> {
    let Some((name, field)) = value.split_once('=') else {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidFormField));
    };
    if name.is_empty() || field.contains(['\r', '\n']) {
        return Err(CurlImportError::new(CurlImportErrorKind::InvalidFormField));
    }
    state.forms.push((name.to_owned(), field.to_owned()));
    Ok(())
}

fn percent_encode(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut output = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(char::from(*byte));
        } else {
            output.push('%');
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    output
}

fn has_header(state: &ImportState, name: &str) -> bool {
    state
        .headers
        .iter()
        .any(|(header, _)| header.eq_ignore_ascii_case(name))
}

fn render(state: &ImportState) -> String {
    let url = state.url.as_deref().unwrap_or_default();
    let has_body = !state.data.is_empty() || !state.forms.is_empty();
    let method = state.method.clone().unwrap_or_else(|| {
        if state.head {
            "HEAD"
        } else if has_body {
            "POST"
        } else {
            "GET"
        }
        .to_owned()
    });

    let mut lines = vec![format!("{method} {url}")];
    for (name, value) in &state.headers {
        lines.push(format!("{name}: {value}"));
    }
    if !state.cookies.is_empty() && !has_header(state, "cookie") {
        lines.push(format!("Cookie: {}", state.cookies.join("; ")));
    }
    if let Some(user) = &state.user {
        if !has_header(state, "authorization") {
            lines.push(format!("Authorization: Basic {user}"));
        }
    }
    if !has_header(state, "content-type") {
        if !state.forms.is_empty() {
            lines.push(format!(
                "Content-Type: multipart/form-data; boundary={MULTIPART_BOUNDARY}"
            ));
        } else if !state.data.is_empty() {
            lines.push("Content-Type: application/x-www-form-urlencoded".to_owned());
        }
    }

    let body = if state.forms.is_empty() {
        state
            .data
            .iter()
            .map(|(_, value)| value.as_str())
            .collect::<Vec<_>>()
            .join("&")
    } else {
        render_multipart(&state.forms)
    };
    if !body.is_empty() {
        lines.push(String::new());
        lines.push(body);
    }
    format!("{}\n", lines.join("\n"))
}

fn render_multipart(forms: &[(String, String)]) -> String {
    let mut lines = Vec::new();
    for (name, value) in forms {
        lines.push(format!("--{MULTIPART_BOUNDARY}"));
        lines.push(format!(
            "Content-Disposition: form-data; name=\"{}\"",
            escape_quotes(name)
        ));
        lines.push(String::new());
        lines.push(value.clone());
    }
    lines.push(format!("--{MULTIPART_BOUNDARY}--"));
    lines.join("\n")
}

fn escape_quotes(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::{curl_to_http, CurlImportErrorKind};

    #[test]
    fn imports_get_request() {
        assert_eq!(
            curl_to_http("curl https://example.com/a").expect("import"),
            "GET https://example.com/a\n"
        );
    }

    #[test]
    fn imports_headers_cookie_and_basic_user() {
        let imported = curl_to_http(
            "curl -X PUT -H 'X-Test: yes' -b 'session=abc' -u 'user:secret' https://example.com/a",
        )
        .expect("import");
        assert_eq!(
            imported,
            "PUT https://example.com/a\nX-Test: yes\nCookie: session=abc\nAuthorization: Basic user:secret\n"
        );
    }

    #[test]
    fn preserves_explicit_content_type_and_body() {
        let imported = curl_to_http(
            "curl --request POST \\\n  --header 'Content-Type: application/json' \\\n  --data-binary '{\"token\":\"secret-value\"}' \\\n  https://example.com/graphql",
        )
        .expect("import");
        assert!(imported.starts_with("POST https://example.com/graphql\n"));
        assert!(imported.contains("Content-Type: application/json\n"));
        assert!(imported.contains("{\"token\":\"secret-value\"}\n"));
        assert!(!imported.contains("Content-Type: application/x-www-form-urlencoded"));
    }

    #[test]
    fn imports_multipart_form() {
        let imported =
            curl_to_http("curl -F name=value -F city=Pune https://example.com").expect("import");
        assert!(imported
            .contains("Content-Type: multipart/form-data; boundary=restclient-import-boundary\n"));
        assert!(imported.contains("--restclient-import-boundary\nContent-Disposition: form-data; name=\"name\"\n\nvalue\n"));
        assert!(imported.ends_with("--restclient-import-boundary--\n"));
    }

    #[test]
    fn imports_data_urlencode() {
        let imported =
            curl_to_http("curl --data-urlencode 'name=a b&c' https://example.com").expect("import");
        assert!(imported.contains("Content-Type: application/x-www-form-urlencoded\n"));
        assert!(imported.ends_with("name=a%20b%26c\n"));
    }

    #[test]
    fn decodes_ansi_c_quotes() {
        let imported =
            curl_to_http("curl -X PATCH -d $'line\\nnext' https://example.com").expect("import");
        assert!(imported.ends_with("line\nnext\n"));
    }

    #[test]
    fn errors_are_fixed_and_never_echo_values() {
        let command = "curl --unknown-option super-secret https://example.com";
        let error = curl_to_http(command).expect_err("unsupported option");
        assert_eq!(error.kind(), CurlImportErrorKind::UnsupportedOption);
        assert!(!error.to_string().contains("super-secret"));
        assert!(!error.to_string().contains("unknown-option"));

        let error =
            curl_to_http("curl -H not-a-header https://example.com").expect_err("malformed header");
        assert_eq!(error.kind(), CurlImportErrorKind::InvalidHeader);
        assert!(!error.to_string().contains("not-a-header"));

        let error = curl_to_http("curl").expect_err("missing URL");
        assert_eq!(error.kind(), CurlImportErrorKind::MissingUrl);
    }

    #[test]
    fn rejects_conflicting_bodies() {
        let error =
            curl_to_http("curl -d a=b -F c=d https://example.com").expect_err("conflicting bodies");
        assert_eq!(error.kind(), CurlImportErrorKind::ConflictingBody);
    }
}
