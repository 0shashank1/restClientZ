//! Splitting source text into literal parts and `{{variable}}` references.
//!
//! A single backslash immediately before `{{` escapes the opening braces and
//! contributes a literal `{{` to the text part. Byte spans always refer to the
//! original source, including the backslash and braces. Unmatched braces stay
//! literal; diagnostics for them arrive in M2-T7.

use crate::{Span, Template, TemplatePart, VarRef};

/// Parses the text covered by `span` into a [`Template`].
///
/// Every byte of the span is represented: gaps between references become
/// `Text` parts, and each unescaped `{{...}}` becomes a `Variable` part with
/// its own span. An escaped `\{{` is literal text, not a variable.
#[must_use = "parse_template returns the parsed template"]
pub fn parse_template(source: &str, span: Span) -> Template {
    let text = span.text(source);
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut cursor = 0usize;

    while cursor < text.len() {
        if text[cursor..].starts_with("\\{{") {
            literal.push_str("{{");
            cursor += 3;
            continue;
        }
        if text[cursor..].starts_with("{{") {
            if let Some(close_relative) = text[cursor + 2..].find("}}") {
                let close = cursor + 2 + close_relative;
                push_literal(&mut parts, &mut literal);
                parts.push(TemplatePart::Variable(VarRef {
                    span: Span::new(span.start + cursor, span.start + close + 2),
                    expression: text[cursor + 2..close].trim().to_owned(),
                }));
                cursor = close + 2;
                continue;
            }
        }
        let width = utf8_width(text.as_bytes()[cursor]);
        literal.push_str(&text[cursor..cursor + width]);
        cursor += width;
    }
    push_literal(&mut parts, &mut literal);
    Template { parts }
}

/// Flushes accumulated literal text into its own template part.
fn push_literal(parts: &mut Vec<TemplatePart>, literal: &mut String) {
    if !literal.is_empty() {
        parts.push(TemplatePart::Text(std::mem::take(literal)));
    }
}

/// Width in bytes of a UTF-8 character from its leading byte.
///
/// `span.text(source)` is always valid UTF-8 and `cursor` always lands on a
/// character boundary, so this cannot index past the end of the string.
pub(crate) fn utf8_width(leading: u8) -> usize {
    match leading {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_template;
    use crate::{Span, TemplatePart};

    fn literal_text(template: &crate::Template) -> String {
        template
            .parts
            .iter()
            .filter_map(|part| match part {
                TemplatePart::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn splits_literals_and_variables_with_byte_spans() {
        let source = "GET {{host}}/api?q={{ version }}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert_eq!(template.parts.len(), 4);
        assert!(matches!(&template.parts[0], TemplatePart::Text(text) if text == "GET "));
        assert!(matches!(&template.parts[1], TemplatePart::Variable(_)));
        if let TemplatePart::Variable(var) = &template.parts[1] {
            assert_eq!(var.expression, "host");
            assert_eq!(var.span.text(source), "{{host}}");
        }
        assert!(matches!(&template.parts[2], TemplatePart::Text(text) if text == "/api?q="));
        assert!(
            matches!(&template.parts[3], TemplatePart::Variable(var) if var.expression == "version")
        );
    }

    #[test]
    fn unmatched_braces_stay_literal() {
        let source = "abc {{unfinished";
        let template = parse_template(source, Span::new(0, source.len()));
        assert_eq!(template.parts.len(), 1);
        assert!(matches!(&template.parts[0], TemplatePart::Text(text) if text == source));
    }

    #[test]
    fn escaped_opening_braces_are_literal() {
        let source = "value \\{{host}}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert_eq!(template.parts.len(), 1);
        assert_eq!(literal_text(&template), "value {{host}}");
    }

    #[test]
    fn an_escape_does_not_hide_a_later_variable() {
        let source = "\\{{host}} {{version}}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert_eq!(template.parts.len(), 2);
        assert_eq!(literal_text(&template), "{{host}} ");
        assert!(matches!(
            &template.parts[1],
            TemplatePart::Variable(var)
                if var.span.text(source) == "{{version}}" && var.expression == "version"
        ));
    }

    #[test]
    fn paired_backslashes_leave_the_first_literal() {
        let source = "\\\\{{host}}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert_eq!(template.parts.len(), 1);
        assert_eq!(literal_text(&template), "\\{{host}}");
    }

    #[test]
    fn accounts_for_multibyte_characters_before_a_variable() {
        let source = "😀/{{host}}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert!(matches!(
            &template.parts[1],
            TemplatePart::Variable(var) if var.span.text(source) == "{{host}}"
        ));

        let escaped = "😀\\{{host}}/{{version}}";
        let template = parse_template(escaped, Span::new(0, escaped.len()));
        assert!(matches!(
            &template.parts[1],
            TemplatePart::Variable(var) if var.span.text(escaped) == "{{version}}"
        ));
    }
}
