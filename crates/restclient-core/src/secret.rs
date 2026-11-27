//! Sensitivity classification and masking for variable values and headers.
//!
//! This module is pure: it inspects names and strings but never reads the
//! environment, files or the network. Callers decide where values come from.

use std::borrow::Cow;

/// The replacement shown in place of a secret.
pub const MASK: &str = "***";

/// Whether a value may be displayed verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Sensitivity {
    /// Safe to display, log and store.
    #[default]
    Public,
    /// Must be masked in hovers, history and logs.
    Secret,
}

impl Sensitivity {
    /// Returns true when this value must be masked.
    #[must_use]
    pub const fn is_secret(self) -> bool {
        matches!(self, Self::Secret)
    }

    /// Classifies a variable name using the sensitive-name patterns from
    /// `prompt.md` §5.2: `secret`, `token`, `password`, `key` and
    /// `authorization`, case-insensitively.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        let lowered = name.to_ascii_lowercase();
        let sensitive = ["secret", "token", "password", "key", "authorization"]
            .iter()
            .any(|pattern| lowered.contains(pattern));
        if sensitive {
            Self::Secret
        } else {
            Self::Public
        }
    }
}

/// Replaces a secret with [`MASK`], leaving public values unchanged.
#[must_use]
pub fn mask(value: &str, sensitivity: Sensitivity) -> Cow<'_, str> {
    if sensitivity.is_secret() {
        Cow::Borrowed(MASK)
    } else {
        Cow::Borrowed(value)
    }
}

/// Redacts sensitive header values (`Authorization`, `Proxy-Authorization`,
/// `Cookie`, `Set-Cookie` and `X-Api-Key`) for display and history.
#[must_use]
pub fn redact_header_value<'a>(name: &str, value: &'a str) -> Cow<'a, str> {
    let lowered = name.to_ascii_lowercase();
    let sensitive = [
        "authorization",
        "proxy-authorization",
        "cookie",
        "set-cookie",
        "x-api-key",
    ]
    .iter()
    .any(|pattern| lowered == *pattern);
    if sensitive {
        Cow::Borrowed(MASK)
    } else {
        Cow::Borrowed(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{mask, redact_header_value, Sensitivity, MASK};

    #[test]
    fn sensitivity_detects_sensitive_names_case_insensitively() {
        for name in [
            "token",
            "ACCESS_TOKEN",
            "clientSecret",
            "PASSWORD",
            "api_key",
            "Authorization",
        ] {
            assert_eq!(Sensitivity::from_name(name), Sensitivity::Secret, "{name}");
        }
        assert_eq!(Sensitivity::from_name("host"), Sensitivity::Public);
        assert_eq!(Sensitivity::default(), Sensitivity::Public);
    }

    #[test]
    fn secrets_are_masked_and_public_values_are_not() {
        assert_eq!(mask("hunter2", Sensitivity::Secret), MASK);
        assert_eq!(mask("plain", Sensitivity::Public), "plain");
    }

    #[test]
    fn sensitive_headers_are_redacted_by_exact_name() {
        for name in [
            "Authorization",
            "proxy-authorization",
            "COOKIE",
            "Set-Cookie",
            "x-api-key",
        ] {
            assert_eq!(redact_header_value(name, "value"), MASK, "{name}");
        }
        assert_eq!(
            redact_header_value("Content-Type", "application/json"),
            "application/json"
        );
        assert_eq!(redact_header_value("X-Token-ish", "value"), "value");
    }

    #[test]
    fn sensitivity_is_non_exhaustive_but_usable() {
        assert!(Sensitivity::Secret.is_secret());
        assert!(!Sensitivity::Public.is_secret());
    }
}
