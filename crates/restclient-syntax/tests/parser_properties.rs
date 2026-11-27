//! Property tests for M2-T8b: arbitrary syntax-like input must not panic, and
//! every byte span emitted by the parser must stay inside the source on UTF-8
//! character boundaries.

use proptest::{
    prelude::{any, prop_assert, prop_assert_eq, Strategy},
    proptest,
    sample::select,
    test_runner::TestCaseError,
};
use restclient_syntax::{
    parse_document_with_diagnostics, split_blocks, Body, Diagnostic, Document, Field, FileVar,
    Header, Item, Part, RequestBlock, Span, Template, TemplatePart,
};

/// Builds short strings from characters that exercise the parser's branches.
fn syntax_text() -> impl Strategy<Value = String> {
    let atoms = vec![
        'G', 'E', 'T', 'P', 'O', 'S', '#', '@', '=', ':', '{', '}', '\\', '\n', '\r', ' ', '😀',
        '\u{0}', '/', '?', '&', '-', 'a',
    ];
    proptest::collection::vec(select(atoms), 0..160).prop_map(|chars| chars.into_iter().collect())
}

fn check_span(source: &str, span: Span) -> Result<(), TestCaseError> {
    prop_assert!(span.start <= span.end, "inverted span: {span:?}");
    prop_assert!(span.end <= source.len(), "span past source end: {span:?}");
    prop_assert!(
        source.is_char_boundary(span.start),
        "start is not a UTF-8 boundary: {span:?}"
    );
    prop_assert!(
        source.is_char_boundary(span.end),
        "end is not a UTF-8 boundary: {span:?}"
    );
    Ok(())
}

fn check_template(source: &str, template: &Template) -> Result<(), TestCaseError> {
    for part in &template.parts {
        if let TemplatePart::Variable(variable) = part {
            check_span(source, variable.span)?;
        }
    }
    Ok(())
}

fn check_header(source: &str, header: &Header) -> Result<(), TestCaseError> {
    check_span(source, header.span)?;
    check_span(source, header.name.span)?;
    check_span(source, header.value.span)?;
    check_template(source, &header.value.value)
}

fn check_field(source: &str, field: &Field) -> Result<(), TestCaseError> {
    check_span(source, field.span)?;
    check_span(source, field.name.span)?;
    check_template(source, &field.value)
}

fn check_part(source: &str, part: &Part) -> Result<(), TestCaseError> {
    check_span(source, part.span)?;
    for header in &part.headers {
        check_header(source, header)?;
    }
    check_span(source, part.body.span)?;
    check_body(source, &part.body.value)
}

fn check_body(source: &str, body: &Body) -> Result<(), TestCaseError> {
    match body {
        Body::Raw(template) => check_template(source, template)?,
        Body::File { path, .. } => check_template(source, path)?,
        Body::Form(fields) => {
            for field in fields {
                check_field(source, field)?;
            }
        }
        Body::Multipart { parts, .. } => {
            for part in parts {
                check_part(source, part)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_request(source: &str, request: &RequestBlock) -> Result<(), TestCaseError> {
    check_span(source, request.span)?;
    if let Some(name) = &request.name {
        check_span(source, name.span)?;
    }
    for directive in &request.directives {
        check_span(source, directive.span)?;
        if let Some(argument) = directive.argument_span {
            check_span(source, argument)?;
        }
    }
    check_span(source, request.method.span)?;
    check_span(source, request.target.span)?;
    check_template(source, &request.target.value)?;
    if let Some(version) = &request.version {
        check_span(source, version.span)?;
    }
    for header in &request.headers {
        check_header(source, header)?;
    }
    if let Some(body) = &request.body {
        check_span(source, body.span)?;
        check_body(source, &body.value)?;
    }
    Ok(())
}

fn check_file_variable(source: &str, variable: &FileVar) -> Result<(), TestCaseError> {
    check_span(source, variable.span)?;
    check_span(source, variable.name.span)?;
    check_template(source, &variable.value)
}

fn check_document(source: &str, document: &Document) -> Result<(), TestCaseError> {
    prop_assert_eq!(document.source_len, source.len());
    for item in &document.items {
        match item {
            Item::FileVariable(variable) => check_file_variable(source, variable)?,
            Item::Request(request) => check_request(source, request)?,
            _ => {}
        }
    }
    Ok(())
}

fn check_diagnostic(source: &str, diagnostic: &Diagnostic) -> Result<(), TestCaseError> {
    check_span(source, diagnostic.span)
}

fn check_source(source: &str) -> Result<(), TestCaseError> {
    let result = parse_document_with_diagnostics(source);
    check_document(source, &result.document)?;
    for diagnostic in &result.diagnostics {
        check_diagnostic(source, diagnostic)?;
    }
    for block in split_blocks(source) {
        check_span(source, block.span)?;
        for line in &block.lines {
            check_span(source, line.span)?;
            check_span(source, line.content)?;
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(256))]

    #[test]
    fn syntax_like_sources_keep_every_span_valid(source in syntax_text()) {
        check_source(&source)?;
    }

    #[test]
    fn arbitrary_strings_keep_every_span_valid(source in any::<String>()) {
        check_source(&source)?;
    }
}
