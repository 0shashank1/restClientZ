//! Property tests for M3-T7: variable interpolation must be total over
//! arbitrary documents and dependency graphs, cycles must terminate with a
//! typed error, and sensitive values must never appear unmasked.

use std::fmt::Write as _;

use proptest::{
    collection::vec,
    prelude::{any, prop_assert, prop_assert_eq, ProptestConfig, Strategy},
    proptest,
    sample::select,
    test_runner::TestCaseError,
};
use restclient_core::{
    Environment, EnvironmentSet, RequestSnapshot, ResolveError, ResolvedValue, Resolver,
    ResponseSnapshot, ResponseStore, UnresolvedPolicy, MASK,
};
use restclient_syntax::{parse_document_with_diagnostics, Item};

/// Builds short strings that exercise template and request-variable branches.
fn interpolation_text() -> impl Strategy<Value = String> {
    let atoms = vec![
        "a",
        "b",
        "c",
        " ",
        "\n",
        "{{a}}",
        "{{b}}",
        "{{c}}",
        "\\{{",
        "}}",
        "{{$guid}}",
        "{{$processEnv API_TOKEN}}",
        "{{r.response.body.$.a}}",
        "{{r.response.body.//item/@id}}",
        "{{missing}}",
        "https://example.com/",
        "Bearer ",
        "😀",
        "\u{0}",
    ];
    vec(select(atoms), 0..32).prop_map(|parts: Vec<&str>| parts.concat())
}

/// Builds documents whose file variables contain arbitrary interpolation text.
fn document_source() -> impl Strategy<Value = String> {
    vec(interpolation_text(), 0..8).prop_map(|values| {
        let mut source = String::new();
        for (index, value) in values.into_iter().enumerate() {
            let _ = writeln!(source, "@{index} = {value}");
        }
        source
    })
}

/// Builds a functional dependency graph; every path must reach a cycle.
fn cyclic_graph() -> impl Strategy<Value = String> {
    vec(select(vec![0usize, 1, 2, 3, 4]), 5).prop_map(|targets| {
        let names = ["a", "b", "c", "d", "e"];
        let mut source = String::new();
        for (index, target) in targets.iter().enumerate() {
            let _ = writeln!(
                source,
                "@{} = prefix-{{{{{}}}}}-suffix",
                names[index], names[*target]
            );
        }
        source
    })
}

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

fn check_value(value: &ResolvedValue) -> Result<(), TestCaseError> {
    let masked = value.masked();
    if value.sensitivity().is_secret() {
        prop_assert_eq!(masked.as_ref(), MASK);
    } else {
        prop_assert_eq!(masked.as_ref(), value.text());
    }
    Ok(())
}

fn check_result(result: Result<ResolvedValue, ResolveError>) -> Result<(), TestCaseError> {
    match result {
        Ok(value) => check_value(&value),
        Err(error) => {
            prop_assert!(!error.to_string().is_empty(), "empty resolve diagnostic");
            Ok(())
        }
    }
}

fn sensitive_name() -> impl Strategy<Value = String> {
    select(vec![
        "secret",
        "API_TOKEN",
        "password",
        "X-Api-Key",
        "authorization",
        "myKey",
    ])
    .prop_map(str::to_owned)
}

fn public_name() -> impl Strategy<Value = String> {
    select(vec!["host", "region", "base_url"]).prop_map(str::to_owned)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_documents_resolve_or_fail_typed(source in document_source()) {
        let parsed = parse_document_with_diagnostics(&source);
        let strict = Resolver::from_document(&parsed.document, EnvironmentSet::new())
            .with_responses(fixed_store());
        let warn = strict.clone().with_unresolved_policy(UnresolvedPolicy::Warn);

        for item in &parsed.document.items {
            if let Item::FileVariable(variable) = item {
                for resolver in [&strict, &warn] {
                    let interpolated = resolver.resolve_template(&variable.value);
                    if let Ok(value) = &interpolated {
                        prop_assert!(
                            !value.text().contains("{{") || source.contains("\\{{"),
                            "unresolved interpolation leaked"
                        );
                    }
                    check_result(interpolated)?;
                    check_result(resolver.resolve(&variable.name.value))?;
                }
            }
        }
    }

    #[test]
    fn cyclic_graphs_terminate_with_typed_errors(source in cyclic_graph()) {
        let parsed = parse_document_with_diagnostics(&source);
        let strict = Resolver::from_document(&parsed.document, EnvironmentSet::new())
            .with_responses(fixed_store());
        let warn = strict.clone().with_unresolved_policy(UnresolvedPolicy::Warn);

        for name in ["a", "b", "c", "d", "e"] {
            for resolver in [&strict, &warn] {
                match resolver.resolve(name) {
                    Err(ResolveError::Cycle { .. } | ResolveError::RecursionLimit { .. }) => {}
                    Ok(_) => prop_assert!(false, "cyclic graph resolved '{name}'"),
                    Err(other) => prop_assert!(false, "unexpected error for '{name}': {other}"),
                }
            }
        }
    }

    #[test]
    fn sensitive_environment_values_are_masked(name in sensitive_name(), value in any::<String>()) {
        let mut environment = Environment::new("prod");
        environment.insert(name.clone(), value.clone());
        let mut environments = EnvironmentSet::new();
        environments.insert(environment);
        prop_assert!(environments.activate("prod").is_ok());

        let empty = parse_document_with_diagnostics("");
        let resolver = Resolver::from_document(&empty.document, environments);
        match resolver.resolve(&name) {
            Ok(resolved) => {
                let masked = resolved.masked();
                prop_assert_eq!(resolved.text(), value.as_str());
                prop_assert_eq!(masked.as_ref(), MASK);
            }
            Err(error) => prop_assert!(false, "sensitive environment value failed: {error}"),
        }
    }

    #[test]
    fn public_environment_values_display_verbatim(name in public_name(), value in any::<String>()) {
        let mut environment = Environment::new("prod");
        environment.insert(name.clone(), value.clone());
        let mut environments = EnvironmentSet::new();
        environments.insert(environment);
        prop_assert!(environments.activate("prod").is_ok());

        let empty = parse_document_with_diagnostics("");
        let resolver = Resolver::from_document(&empty.document, environments);
        match resolver.resolve(&name) {
            Ok(resolved) => {
                let masked = resolved.masked();
                prop_assert_eq!(masked.as_ref(), value.as_str());
            }
            Err(error) => prop_assert!(false, "public environment value failed: {error}"),
        }
    }
}
