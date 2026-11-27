//! Fuzz target for M2-T8c: feeding arbitrary bytes to the parser must never
//! panic and every emitted byte span must stay inside the source on a UTF-8
//! character boundary. Invalid UTF-8 is rejected before parsing because the
//! parser operates on `&str`.

#![no_main]

use libfuzzer_sys::fuzz_target;
use restclient_syntax::{
    parse_document_with_diagnostics, split_blocks, Body, Document, Field, Header, Part, Span,
    Template,
};

fn check_span(source: &str, span: Span) {
    assert!(span.start <= span.end, "inverted span: {span:?}");
    assert!(span.end <= source.len(), "span past end: {span:?}");
    assert!(
        source.is_char_boundary(span.start),
        "start splits a UTF-8 character: {span:?}"
    );
    assert!(
        source.is_char_boundary(span.end),
        "end splits a UTF-8 character: {span:?}"
    );
}

fn check_template(source: &str, template: &Template) {
    for part in &template.parts {
        if let restclient_syntax::TemplatePart::Variable(variable) = part {
            check_span(source, variable.span);
        }
    }
}

fn check_header(source: &str, header: &Header) {
    check_span(source, header.span);
    check_span(source, header.name.span);
    check_span(source, header.value.span);
    check_template(source, &header.value.value);
}

fn check_field(source: &str, field: &Field) {
    check_span(source, field.span);
    check_span(source, field.name.span);
    check_template(source, &field.value);
}

fn check_part(source: &str, part: &Part) {
    check_span(source, part.span);
    for header in &part.headers {
        check_header(source, header);
    }
    check_span(source, part.body.span);
    check_body(source, &part.body.value);
}

fn check_body(source: &str, body: &Body) {
    match body {
        Body::Raw(template) | Body::File { path: template, .. } => check_template(source, template),
        Body::Form(fields) => {
            for field in fields {
                check_field(source, field);
            }
        }
        Body::Multipart { parts, .. } => {
            for part in parts {
                check_part(source, part);
            }
        }
        _ => {}
    }
}

fn check_document(source: &str, document: &Document) {
    assert_eq!(document.source_len, source.len());
    for item in &document.items {
        match item {
            restclient_syntax::Item::FileVariable(variable) => {
                check_span(source, variable.span);
                check_span(source, variable.name.span);
                check_template(source, &variable.value);
            }
            restclient_syntax::Item::Request(request) => {
                check_span(source, request.span);
                if let Some(name) = &request.name {
                    check_span(source, name.span);
                }
                for directive in &request.directives {
                    check_span(source, directive.span);
                    if let Some(argument) = directive.argument_span {
                        check_span(source, argument);
                    }
                }
                check_span(source, request.method.span);
                check_span(source, request.target.span);
                check_template(source, &request.target.value);
                if let Some(version) = &request.version {
                    check_span(source, version.span);
                }
                for header in &request.headers {
                    check_header(source, header);
                }
                if let Some(body) = &request.body {
                    check_span(source, body.span);
                    check_body(source, &body.value);
                }
            }
            _ => {}
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let result = parse_document_with_diagnostics(source);
    check_document(source, &result.document);
    for diagnostic in &result.diagnostics {
        check_span(source, diagnostic.span);
    }
    for block in split_blocks(source) {
        check_span(source, block.span);
        for line in &block.lines {
            check_span(source, line.span);
            check_span(source, line.content);
        }
    }
});
