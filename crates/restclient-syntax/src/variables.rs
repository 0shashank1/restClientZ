//! File-scoped variable declarations (M2-T6).
//!
//! A declaration is `@name = value` on a single line. Values are templates,
//! so nested and forward references are preserved as `VarRef` parts for
//! `restclient-core` to resolve later. This module performs no resolution and
//! no I/O.

use crate::{line_text, parse_template, FileVar, Line, LineKind, Span, Spanned};

/// Parses one `@name = value` line.
///
/// Returns `None` for ordinary text, comments and malformed declarations;
/// M2-T7 will turn those cases into diagnostics where they are expected.
#[must_use = "parse_file_variable returns the parsed declaration"]
pub fn parse_file_variable(source: &str, line: &Line) -> Option<FileVar> {
    if line.kind != LineKind::FileVariable {
        return None;
    }
    let text = line_text(source, line);
    let trimmed = text.trim_start();
    let base = line.content.start + (text.len() - trimmed.len());
    let after_at = trimmed.strip_prefix('@')?;
    let name_end = after_at
        .find(|character: char| character.is_whitespace() || character == '=')
        .unwrap_or(after_at.len());
    let name = &after_at[..name_end];
    if !is_valid_name(name) {
        return None;
    }
    let equals = trimmed.find('=')?;
    let equals_in_after = equals.checked_sub(1)?;
    if equals_in_after < name_end || !after_at[name_end..equals_in_after].trim().is_empty() {
        return None;
    }

    let value_text = trimmed[equals + 1..].trim_start();
    let value_leading = trimmed[equals + 1..].len() - value_text.len();
    let value_start = base + equals + 1 + value_leading;
    Some(FileVar {
        span: Span::new(line.content.start, line.content.end),
        name: Spanned::new(name.to_owned(), Span::new(base + 1, base + 1 + name.len())),
        value: parse_template(source, Span::new(value_start, line.content.end)),
    })
}

/// Variable names are case-sensitive ASCII tokens without whitespace.
fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::parse_file_variable;
    use crate::{split_blocks, LineKind, TemplatePart};

    fn declaration(source: &str) -> crate::FileVar {
        let block = split_blocks(source).remove(0);
        let line = block
            .lines
            .iter()
            .find(|line| line.kind == LineKind::FileVariable)
            .unwrap();
        parse_file_variable(source, line).unwrap()
    }

    #[test]
    fn parses_simple_and_spaced_declarations() {
        let variable = declaration("@host = https://example.com\n");
        assert_eq!(variable.name.value, "host");
        assert_eq!(
            variable.name.span.text("@host = https://example.com\n"),
            "host"
        );
        assert_eq!(variable.value.parts.len(), 1);
        assert!(
            matches!(&variable.value.parts[0], TemplatePart::Text(text) if text == "https://example.com")
        );

        let variable = declaration("  @token=abc123  \n");
        assert_eq!(variable.name.value, "token");
        assert_eq!(variable.name.span.text("  @token=abc123  \n"), "token");
    }

    #[test]
    fn nested_references_remain_unresolved() {
        let source = "@base = {{host}}/api/{{version}}\n";
        let variable = declaration(source);
        assert_eq!(variable.value.parts.len(), 3);
        assert!(
            matches!(&variable.value.parts[0], TemplatePart::Variable(var) if var.expression == "host")
        );
        assert!(
            matches!(&variable.value.parts[2], TemplatePart::Variable(var) if var.expression == "version")
        );
    }

    #[test]
    fn escaping_applies_to_variable_values() {
        let source = "@literal = \\{{not_a_var}}\n";
        let variable = declaration(source);
        assert_eq!(variable.value.parts.len(), 1);
        assert!(
            matches!(&variable.value.parts[0], TemplatePart::Text(text) if text == "{{not_a_var}}")
        );
    }

    #[test]
    fn malformed_declarations_are_ignored() {
        let source = "@ = value\n@bad name = x\n# @name not_a_variable\n";
        let block = split_blocks(source).remove(0);
        let parsed: Vec<_> = block
            .lines
            .iter()
            .filter_map(|line| parse_file_variable(source, line))
            .collect();
        assert_eq!(parsed.len(), 0);
    }
}
