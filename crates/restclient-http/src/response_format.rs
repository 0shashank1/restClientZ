//! Formatting responses for terminal output and `.httpresp` documents.
//!
//! All text emitted here is safe to store: sensitive headers are redacted and
//! binary bodies are summarized instead of being copied into a text document.
//! Formatting is pure; the caller decides where the bytes are displayed or
//! written.

use std::{fmt, str::FromStr, time::Duration};

use restclient_core::redact_header_value;
use serde_json::{json, Value};
use thiserror::Error;

use crate::RawResponse;

/// How a response should be presented to the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ResponseFormat {
    /// Status line, redacted headers and a readable body.
    #[default]
    Pretty,
    /// Body bytes only, with a textual summary for binary bodies.
    Raw,
    /// A structured JSON document with redacted headers.
    Json,
}

impl ResponseFormat {
    /// Returns the lowercase CLI spelling of this format.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pretty => "pretty",
            Self::Raw => "raw",
            Self::Json => "json",
        }
    }

    /// Parses a CLI value such as `pretty`, `raw` or `json`.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidResponseFormat`] for any other value.
    pub fn parse(value: &str) -> Result<Self, InvalidResponseFormat> {
        match value.trim().to_ascii_lowercase().as_str() {
            "pretty" => Ok(Self::Pretty),
            "raw" => Ok(Self::Raw),
            "json" => Ok(Self::Json),
            _ => Err(InvalidResponseFormat(value.to_owned())),
        }
    }
}

impl FromStr for ResponseFormat {
    type Err = InvalidResponseFormat;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

impl fmt::Display for ResponseFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// An unsupported `--format` value.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("unknown response format '{0}' (expected pretty, raw or json)")]
pub struct InvalidResponseFormat(
    /// The value supplied by the caller.
    pub String,
);

/// The safe text representation of a response body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectedBody<'a> {
    Text(&'a str),
    Binary { mime: &'static str, len: usize },
}

/// Formats a response using the default request name placeholder.
#[must_use]
pub fn format_response(response: &RawResponse, format: ResponseFormat) -> Vec<u8> {
    format_response_with_name(response, format, None)
}

/// Formats a response, including a request name in human-readable formats.
#[must_use]
pub fn format_response_with_name(
    response: &RawResponse,
    format: ResponseFormat,
    request_name: Option<&str>,
) -> Vec<u8> {
    match format {
        ResponseFormat::Pretty => format_pretty(response, request_name).into_bytes(),
        ResponseFormat::Raw => format_raw(response),
        ResponseFormat::Json => format_json(response),
    }
}

/// Serializes a response in the `.httpresp` layout from `prompt.md` §4.
#[must_use]
pub fn format_httpresp(response: &RawResponse, request_name: Option<&str>) -> String {
    format_pretty(response, request_name)
}

/// Returns a short summary for a binary body, or `None` for text bodies.
#[must_use]
pub fn body_summary(response: &RawResponse) -> Option<String> {
    match detect_body(&response.body) {
        DetectedBody::Text(_) => None,
        DetectedBody::Binary { mime, len } => Some(binary_summary(mime, len, response.truncated)),
    }
}

/// Formats a byte count as `B`, `KB` or `MB` with one decimal place.
#[must_use]
pub fn human_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes}B")
    } else if bytes < 1024 * 1024 {
        decimal_size(bytes, 1024, "KB")
    } else {
        decimal_size(bytes, 1024 * 1024, "MB")
    }
}

fn decimal_size(bytes: usize, divisor: usize, unit: &str) -> String {
    let whole = bytes / divisor;
    let tenths = (bytes % divisor) * 10 / divisor;
    format!("{whole}.{tenths}{unit}")
}

fn format_pretty(response: &RawResponse, request_name: Option<&str>) -> String {
    let mut output = String::new();
    output.push_str(&response.version);
    output.push(' ');
    output.push_str(&response.status.to_string());
    output.push(' ');
    output.push_str(&response.status_text);
    output.push('\n');

    output.push_str("# duration: ");
    output.push_str(&format_duration(response.timing.total));
    output.push_str("  size: ");
    output.push_str(&human_size(response.body.len()));
    output.push_str("  request: ");
    output.push_str(request_name.unwrap_or("-"));
    output.push('\n');
    if response.truncated {
        output.push_str("# truncated: body exceeded the configured limit\n");
    }
    for header in &response.headers {
        let redacted = header.redacted();
        output.push_str(&redacted.name);
        output.push_str(": ");
        output.push_str(&redacted.value);
        output.push('\n');
    }
    output.push('\n');
    output.push_str(&pretty_body(response));
    if !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

fn format_raw(response: &RawResponse) -> Vec<u8> {
    match detect_body(&response.body) {
        DetectedBody::Text(text) => {
            let mut bytes = text.as_bytes().to_vec();
            if response.truncated {
                bytes.extend_from_slice(b"\n[body truncated]\n");
            }
            bytes
        }
        DetectedBody::Binary { mime, len } => {
            binary_summary(mime, len, response.truncated).into_bytes()
        }
    }
}

fn format_json(response: &RawResponse) -> Vec<u8> {
    let body = match detect_body(&response.body) {
        DetectedBody::Text(text) => {
            if is_json(response) {
                serde_json::from_str::<Value>(text)
                    .unwrap_or_else(|_| Value::String(text.to_owned()))
            } else {
                Value::String(text.to_owned())
            }
        }
        DetectedBody::Binary { mime, len } => json!({
            "mime_type": mime,
            "bytes": len,
            "summary": binary_summary(mime, len, response.truncated),
        }),
    };
    let headers: Vec<Value> = response
        .headers
        .iter()
        .map(|header| {
            let redacted = header.redacted();
            let value = redact_header_value(&redacted.name, &redacted.value);
            json!({ "name": redacted.name, "value": value })
        })
        .collect();
    let value = json!({
        "status": response.status,
        "status_text": response.status_text,
        "version": response.version,
        "url": response.url,
        "duration_ms": response.timing.total.as_millis(),
        "size_bytes": response.body.len(),
        "truncated": response.truncated,
        "headers": headers,
        "body": body,
    });
    serde_json::to_vec_pretty(&value).unwrap_or_else(|_| b"{}".to_vec())
}

fn pretty_body(response: &RawResponse) -> String {
    match detect_body(&response.body) {
        DetectedBody::Text(text) => {
            if is_json(response) {
                serde_json::from_str::<Value>(text)
                    .ok()
                    .and_then(|value| serde_json::to_string_pretty(&value).ok())
                    .unwrap_or_else(|| text.to_owned())
            } else {
                text.to_owned()
            }
        }
        DetectedBody::Binary { mime, len } => binary_summary(mime, len, response.truncated),
    }
}

fn detect_body(body: &[u8]) -> DetectedBody<'_> {
    if let Some(mime) = image_mime(body) {
        return DetectedBody::Binary {
            mime,
            len: body.len(),
        };
    }
    if body.is_empty() {
        return DetectedBody::Text("");
    }
    let control_count = body
        .iter()
        .filter(|byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0c))
        .count();
    let looks_binary = body.contains(&0) || control_count.saturating_mul(5) > body.len();
    if looks_binary {
        return DetectedBody::Binary {
            mime: "application/octet-stream",
            len: body.len(),
        };
    }
    match std::str::from_utf8(body) {
        Ok(text) => DetectedBody::Text(text),
        Err(_) => DetectedBody::Binary {
            mime: "application/octet-stream",
            len: body.len(),
        },
    }
}

fn image_mime(body: &[u8]) -> Option<&'static str> {
    if body.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some("image/png");
    }
    if body.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if body.starts_with(b"GIF87a") || body.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if body.len() >= 12 && body.starts_with(b"RIFF") && &body[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if body.starts_with(b"BM") {
        return Some("image/bmp");
    }
    None
}

fn binary_summary(mime: &str, len: usize, truncated: bool) -> String {
    let suffix = if truncated { "; truncated" } else { "" };
    format!(
        "[binary body: {mime}, {}; content not displayed{suffix}]",
        human_size(len)
    )
}

fn format_duration(duration: Duration) -> String {
    format!("{}ms", duration.as_millis())
}

fn is_json(response: &RawResponse) -> bool {
    response
        .content_type()
        .is_some_and(|value| value.to_ascii_lowercase().contains("json"))
}

#[cfg(test)]
mod tests {
    use super::{body_summary, human_size, ResponseFormat};

    #[test]
    fn response_format_parses_case_insensitively() {
        assert_eq!(
            ResponseFormat::parse(" PRETTY "),
            Ok(ResponseFormat::Pretty)
        );
        assert_eq!("raw".parse(), Ok(ResponseFormat::Raw));
        assert_eq!(ResponseFormat::Json.to_string(), "json");
        assert!(ResponseFormat::parse("yaml").is_err());
    }

    #[test]
    fn human_size_uses_rounded_units() {
        assert_eq!(human_size(0), "0B");
        assert_eq!(human_size(1023), "1023B");
        assert_eq!(human_size(1024), "1.0KB");
        assert_eq!(human_size(1024 * 1024), "1.0MB");
    }

    #[test]
    fn binary_detection_covers_images_and_control_bytes() {
        let response = crate::RawResponse::new(
            200,
            "OK",
            "HTTP/1.1",
            [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a].to_vec(),
        );
        assert_eq!(
            body_summary(&response).as_deref(),
            Some("[binary body: image/png, 8B; content not displayed]")
        );

        let response = crate::RawResponse::new(200, "OK", "HTTP/1.1", b"a\x00b".to_vec());
        assert!(
            body_summary(&response).is_some_and(|text| text.contains("application/octet-stream"))
        );

        let response = crate::RawResponse::new(200, "OK", "HTTP/1.1", b"hello".to_vec());
        assert_eq!(body_summary(&response), None);
    }
}
