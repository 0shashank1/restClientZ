//! Splitting source text into literal parts and `{{variable}}` references.
//!
//! The full variable grammar and `\{{` escaping arrive in M2-T6; this pass
//! establishes the byte-accurate split used by request lines, headers and
//! bodies. Unmatched braces remain literal text — diagnostics are added in
//! M2-T7.

use crate::{Span, Template, TemplatePart, VarRef};

/// Parses the text covered by `span` into a [`Template`].
///
/// Every byte of the span is represented: gaps between references become
/// `Text` parts, and each `{{...}}` becomes a `Variable` part with its own
/// span. A `{{` without a later `}}` is kept as literal text.
#[must_use = "parse_template returns the parsed template"]
pub fn parse_template(source: &str, span: Span) -> Template {
    let text = span.text(source);
    let mut parts = Vec::new();
    let mut literal_start = 0usize;
    let mut cursor = 0usize;

    while let Some(relative) = text[cursor..].find("{{") {
        let open = cursor + relative;
        let Some(close_relative) = text[open + 2..].find("}}") else {
            break;
        };
        let close = open + 2 + close_relative;
        if open > literal_start {
            parts.push(TemplatePart::Text(text[literal_start..open].to_owned()));
        }
        parts.push(TemplatePart::Variable(VarRef {
            span: Span::new(span.start + open, span.start + close + 2),
            expression: text[open + 2..close].trim().to_owned(),
        }));
        literal_start = close + 2;
        cursor = literal_start;
    }

    if literal_start < text.len() {
        parts.push(TemplatePart::Text(text[literal_start..].to_owned()));
    }
    Template { parts }
}

#[cfg(test)]
mod tests {
    use super::parse_template;
    use crate::{Span, TemplatePart};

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
    fn accounts_for_multibyte_characters_before_a_variable() {
        let source = "😀/{{host}}";
        let template = parse_template(source, Span::new(0, source.len()));
        assert!(matches!(
            &template.parts[1],
            TemplatePart::Variable(var) if var.span.text(source) == "{{host}}"
        ));
    }
}
