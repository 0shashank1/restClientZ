//! Fuzz target for M3-T7: arbitrary bytes become template text or a
//! request-variable selector. Interpolation must neither panic nor produce an
//! empty diagnostic, and template variable spans must stay in bounds on UTF-8
//! character boundaries. Invalid UTF-8 input is rejected before parsing.

#![no_main]

use libfuzzer_sys::fuzz_target;
use restclient_core::{
    parse_request_variable, resolve_request_variable, RequestSnapshot, ResolveError, ResolvedValue,
    ResponseSnapshot, ResponseStore, Resolver, UnresolvedPolicy, MASK,
};
use restclient_syntax::{parse_template, Span, Template, TemplatePart};

fn fixed_store() -> ResponseStore {
    let mut store = ResponseStore::new(0);
    let json = ResponseSnapshot::new(200, "OK").with_body("{\"a\":[1,2],\"token\":\"s3cr3t\"}");
    store.insert(
        "r",
        RequestSnapshot::new("r", "GET", "https://example.com/json"),
        json,
    );
    let xml =
        ResponseSnapshot::new(200, "OK").with_body("<items><item id=\"1\">one</item></items>");
    store.insert(
        "xml",
        RequestSnapshot::new("xml", "GET", "https://example.com/xml"),
        xml,
    );
    store
}

fn check_template(source: &str, template: &Template) {
    for part in &template.parts {
        if let TemplatePart::Variable(variable) = part {
            let span = variable.span;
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
    }
}

fn check_result(result: Result<ResolvedValue, ResolveError>) {
    match result {
        Ok(value) => {
            let masked = value.masked();
            if value.sensitivity().is_secret() {
                assert_eq!(masked.as_ref(), MASK, "secret was not masked");
            } else {
                assert_eq!(masked.as_ref(), value.text());
            }
        }
        Err(error) => assert!(!error.to_string().is_empty(), "empty resolve diagnostic"),
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let store = fixed_store();

    match mode % 3 {
        0 => {
            let template = parse_template(text, Span::new(0, text.len()));
            check_template(text, &template);
            for resolver in [
                Resolver::new().with_responses(store.clone()),
                Resolver::new()
                    .with_responses(store.clone())
                    .with_unresolved_policy(UnresolvedPolicy::Warn),
            ] {
                check_result(resolver.resolve_template(&template));
                for part in &template.parts {
                    if let TemplatePart::Variable(variable) = part {
                        check_result(resolver.resolve(&variable.expression));
                    }
                }
            }
        }
        1 => {
            let expression = format!("r.response.body.{text}");
            match parse_request_variable(&expression) {
                Ok(variable) => check_result(resolve_request_variable(&variable, &store)),
                Err(error) => check_result(Err(error)),
            }
        }
        _ => {
            let expression = format!("xml.response.body.{text}");
            match parse_request_variable(&expression) {
                Ok(variable) => check_result(resolve_request_variable(&variable, &store)),
                Err(error) => check_result(Err(error)),
            }
        }
    }
});
