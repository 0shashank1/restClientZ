//! Resolved variable values.
//!
//! The resolver always produces text because templates are substituted into
//! request lines, headers and bodies. Sensitivity travels with the value so
//! masking stays a pure function of the value itself.

use std::borrow::Cow;

use crate::{mask, Sensitivity};

/// A resolved variable value ready for interpolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedValue {
    text: String,
    sensitivity: Sensitivity,
}

impl ResolvedValue {
    /// Creates a value with an explicit sensitivity.
    #[must_use]
    pub fn new(text: impl Into<String>, sensitivity: Sensitivity) -> Self {
        Self {
            text: text.into(),
            sensitivity,
        }
    }

    /// Creates a public value.
    #[must_use]
    pub fn public(text: impl Into<String>) -> Self {
        Self::new(text, Sensitivity::Public)
    }

    /// Creates a secret value that will be masked when displayed.
    #[must_use]
    pub fn secret(text: impl Into<String>) -> Self {
        Self::new(text, Sensitivity::Secret)
    }

    /// Returns the unmasked text. Never log this for a secret value.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the value's sensitivity.
    #[must_use]
    pub const fn sensitivity(&self) -> Sensitivity {
        self.sensitivity
    }

    /// Returns the text safe for display, masking secrets.
    #[must_use]
    pub fn masked(&self) -> Cow<'_, str> {
        mask(&self.text, self.sensitivity)
    }
}

#[cfg(test)]
mod tests {
    use super::ResolvedValue;
    use crate::MASK;

    #[test]
    fn public_values_expose_text() {
        let value = ResolvedValue::public("https://example.com");
        assert_eq!(value.text(), "https://example.com");
        assert_eq!(value.masked(), "https://example.com");
    }

    #[test]
    fn secret_values_keep_text_but_mask_display() {
        let value = ResolvedValue::secret("s3cr3t");
        assert_eq!(value.text(), "s3cr3t");
        assert_eq!(value.masked(), MASK);
    }

    #[test]
    fn explicit_constructor_preserves_sensitivity() {
        let value = ResolvedValue::new("value", crate::Sensitivity::Secret);
        assert!(value.sensitivity().is_secret());
        assert_eq!(value.masked(), MASK);
    }
}
