//! Deterministic cURL commands for copy-as-cURL actions.
//!
//! The output is a single pasteable command with explicit line continuations.
//! Sensitive headers, URL credentials and secret-looking query/JSON/form
//! fields are masked before quoting so copied commands never carry secrets.

use restclient_core::{redact_header_value, Sensitivity, MASK};
use serde_json::Value;
use url::Url;

use crate::PreparedRequest;

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Renders a request as a deterministic cURL command.
///
/// Headers keep their source order, method and URL are always explicit, and
/// bodies use `--data-binary` so bytes are not rewritten by cURL.
#[must_use]
pub fn to_curl(request: &PreparedRequest) -> String {
    let mut lines = vec![format!(
        "curl -X {} {}",
        request.method,
        quote(&redact_url(&request.url))
    )];
    for header in &request.headers {
        let value = redact_header_value(&header.name, &header.value);
        lines.push(format!(
            "  -H {}",
            quote(&format!("{}: {}", header.name, value))
        ));
    }
    if !request.body.is_empty() {
        lines.push(format!(
            "  --data-binary {}",
            quote_body(&redact_body(request))
        ));
    }
    lines.join(" \\\n")
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn quote_body(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let has_controls = text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\t'));
        if !has_controls {
            return quote(text);
        }
    }

    let mut output = String::from("$'");
    for byte in bytes {
        match byte {
            b'\\' => output.push_str("\\\\"),
            b'\'' => output.push_str("\\'"),
            b'\n' => output.push_str("\\n"),
            b'\r' => output.push_str("\\r"),
            b'\t' => output.push_str("\\t"),
            0x20..=0x7e => output.push(char::from(*byte)),
            other => {
                output.push_str("\\x");
                output.push(char::from(HEX[usize::from(other >> 4)]));
                output.push(char::from(HEX[usize::from(other & 0x0f)]));
            }
        }
    }
    output.push('\'');
    output
}

fn redact_url(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_owned();
    };
    let mut changed = false;
    if parsed.password().is_some() {
        let _ = parsed.set_password(Some(MASK));
        changed = true;
    }
    let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
    if pairs
        .iter()
        .any(|(name, _)| Sensitivity::from_name(name).is_secret())
    {
        {
            let mut query = parsed.query_pairs_mut();
            query.clear();
            for (name, value) in &pairs {
                if Sensitivity::from_name(name).is_secret() {
                    query.append_pair(name, MASK);
                } else {
                    query.append_pair(name, value);
                }
            }
        }
        changed = true;
    }
    if changed {
        parsed.to_string()
    } else {
        url.to_owned()
    }
}

fn redact_body(request: &PreparedRequest) -> Vec<u8> {
    let content_type = request
        .content_type()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if content_type.contains("json") {
        if let Ok(text) = std::str::from_utf8(&request.body) {
            if let Ok(mut value) = serde_json::from_str::<Value>(text) {
                redact_json(&mut value);
                return serde_json::to_vec(&value).unwrap_or_else(|_| request.body.clone());
            }
        }
    }
    if content_type.contains("x-www-form-urlencoded") {
        if let Ok(text) = std::str::from_utf8(&request.body) {
            return redact_form(text).into_bytes();
        }
    }
    request.body.clone()
}

fn redact_json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (name, child) in map.iter_mut() {
                if Sensitivity::from_name(name).is_secret() {
                    *child = Value::String(MASK.to_owned());
                } else {
                    redact_json(child);
                }
            }
        }
        Value::Array(values) => {
            for child in values {
                redact_json(child);
            }
        }
        _ => {}
    }
}

fn redact_form(text: &str) -> String {
    text.split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, _)) if Sensitivity::from_name(name).is_secret() => {
                format!("{name}={MASK}")
            }
            _ => pair.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn shell_quotes_single_quotes() {
        assert_eq!(quote("a'b"), "'a'\\''b'");
    }
}
