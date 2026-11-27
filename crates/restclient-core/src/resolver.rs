//! On-demand resolution of file variables and environments.
//!
//! File variables are kept as parsed [`Template`]s, so a definition may refer
//! to a variable declared later in the file. Resolution happens only when a
//! value is requested, which makes forward references natural and lets a
//! visited-name stack detect cycles without mutating shared state.

use std::collections::BTreeMap;

use restclient_syntax::{Document, Item, Template, TemplatePart};

use crate::{EnvironmentSet, ResolveError, ResolvedValue, Sensitivity};

/// Guard against stack exhaustion from an extremely deep reference chain.
const MAX_DEPTH: usize = 64;

/// Resolves templates using file variables and the active environment.
#[derive(Debug, Clone, Default)]
pub struct Resolver {
    variables: BTreeMap<String, Template>,
    environments: EnvironmentSet,
}

impl Resolver {
    /// Creates a resolver with no variables or environment.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a resolver from a parsed document's file-variable declarations.
    #[must_use]
    pub fn from_document(document: &Document, environments: EnvironmentSet) -> Self {
        let mut resolver = Self {
            environments,
            ..Self::default()
        };
        for item in &document.items {
            if let Item::FileVariable(variable) = item {
                resolver.insert_file_variable(variable.name.value.clone(), variable.value.clone());
            }
        }
        resolver
    }

    /// Adds or replaces a file variable, returning its previous template.
    pub fn insert_file_variable(
        &mut self,
        name: impl Into<String>,
        value: Template,
    ) -> Option<Template> {
        self.variables.insert(name.into(), value)
    }

    /// Returns the environments used by this resolver.
    #[must_use]
    pub const fn environments(&self) -> &EnvironmentSet {
        &self.environments
    }

    /// Resolves a variable name through file variables, then environments.
    ///
    /// # Errors
    ///
    /// Returns [`ResolveError::Cycle`] for a reference cycle,
    /// [`ResolveError::RecursionLimit`] for an over-deep chain and
    /// [`ResolveError::Unresolved`] when no definition exists.
    pub fn resolve(&self, name: &str) -> Result<ResolvedValue, ResolveError> {
        self.resolve_name(name.trim(), &mut Vec::new())
    }

    /// Resolves every variable reference in a parsed template.
    ///
    /// # Errors
    ///
    /// Propagates the same errors as [`Self::resolve`].
    pub fn resolve_template(&self, template: &Template) -> Result<ResolvedValue, ResolveError> {
        self.resolve_parts(template, &mut Vec::new())
    }

    fn resolve_name(
        &self,
        name: &str,
        stack: &mut Vec<String>,
    ) -> Result<ResolvedValue, ResolveError> {
        if stack.iter().any(|visited| visited == name) {
            let mut cycle = stack.clone();
            cycle.push(name.to_owned());
            return Err(ResolveError::Cycle {
                cycle: cycle.join(" -> "),
            });
        }
        if stack.len() >= MAX_DEPTH {
            return Err(ResolveError::RecursionLimit { limit: MAX_DEPTH });
        }

        if let Some(template) = self.variables.get(name) {
            stack.push(name.to_owned());
            let result = self.resolve_parts(template, stack);
            stack.pop();
            let value = result?;
            let sensitivity = if Sensitivity::from_name(name).is_secret() {
                Sensitivity::Secret
            } else {
                value.sensitivity()
            };
            return Ok(ResolvedValue::new(value.text().to_owned(), sensitivity));
        }

        if let Some(value) = self.environments.lookup(name) {
            return Ok(ResolvedValue::new(
                value.to_owned(),
                Sensitivity::from_name(name),
            ));
        }

        Err(ResolveError::Unresolved {
            name: name.to_owned(),
        })
    }

    fn resolve_parts(
        &self,
        template: &Template,
        stack: &mut Vec<String>,
    ) -> Result<ResolvedValue, ResolveError> {
        let mut text = String::new();
        let mut sensitivity = Sensitivity::Public;
        for part in &template.parts {
            match part {
                TemplatePart::Text(fragment) => text.push_str(fragment),
                TemplatePart::Variable(variable) => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(ResolveError::RecursionLimit { limit: MAX_DEPTH });
                    }
                    let value = self.resolve_name(variable.expression.trim(), stack)?;
                    text.push_str(value.text());
                    if value.sensitivity().is_secret() {
                        sensitivity = Sensitivity::Secret;
                    }
                }
                _ => {}
            }
        }
        Ok(ResolvedValue::new(text, sensitivity))
    }
}

#[cfg(test)]
mod tests {
    use restclient_syntax::parse_document_with_diagnostics;

    use super::{Resolver, MAX_DEPTH};
    use crate::{Environment, EnvironmentSet, ResolveError, Sensitivity};

    fn resolver_for(source: &str) -> Resolver {
        let result = parse_document_with_diagnostics(source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        Resolver::from_document(&result.document, EnvironmentSet::new())
    }

    #[test]
    fn resolves_a_simple_file_variable() {
        let resolver = resolver_for("@host = https://example.com\n");
        assert_eq!(
            resolver.resolve("host").map(|v| v.text().to_owned()),
            Ok("https://example.com".to_owned())
        );
    }

    #[test]
    fn resolves_nested_variables() {
        let resolver =
            resolver_for("@host = example.com\n@base = https://{{host}}/v1\n@url = {{base}}/api\n");
        assert_eq!(
            resolver.resolve("url").map(|value| value.text().to_owned()),
            Ok("https://example.com/v1/api".to_owned())
        );
    }

    #[test]
    fn forward_references_work_regardless_of_declaration_order() {
        let resolver = resolver_for("@first = {{second}}/x\n@second = late\n");
        assert_eq!(
            resolver
                .resolve("first")
                .map(|value| value.text().to_owned()),
            Ok("late/x".to_owned())
        );
    }

    #[test]
    fn cycles_are_reported_with_the_chain() {
        let resolver = resolver_for("@a = {{b}}\n@b = {{a}}\n");
        let cycle = match resolver.resolve("a") {
            Err(ResolveError::Cycle { cycle }) => cycle,
            other => format!("unexpected result: {other:?}"),
        };
        assert_eq!(cycle, "a -> b -> a");
    }

    #[test]
    fn self_cycles_are_reported() {
        let resolver = resolver_for("@a = {{a}}\n");
        assert!(matches!(
            resolver.resolve("a"),
            Err(ResolveError::Cycle { .. })
        ));
    }

    #[test]
    fn environments_are_fallbacks_and_sensitive_names_are_masked() {
        let mut environment = Environment::new("prod");
        environment.insert("API_TOKEN", "abc123");
        environment.insert("region", "eu-west");
        let mut environments = EnvironmentSet::new();
        environments.insert(environment);
        assert_eq!(environments.activate("prod"), Ok(()));

        let result = parse_document_with_diagnostics("@host = {{region}}.example.com\n");
        let resolver = Resolver::from_document(&result.document, environments);
        assert_eq!(
            resolver
                .resolve("host")
                .map(|value| value.text().to_owned()),
            Ok("eu-west.example.com".to_owned())
        );
        let token = resolver
            .resolve("API_TOKEN")
            .unwrap_or_else(|_| crate::ResolvedValue::public(""));
        assert_eq!(token.text(), "abc123");
        assert_eq!(token.masked(), crate::MASK);
    }

    #[test]
    fn file_variable_sensitivity_propagates_through_nesting() {
        let resolver = resolver_for("@value = abc\n@auth = Bearer {{value}}\n");
        let value = resolver
            .resolve("auth")
            .unwrap_or_else(|_| crate::ResolvedValue::public(""));
        assert_eq!(value.text(), "Bearer abc");
        assert_eq!(value.sensitivity(), Sensitivity::Public);

        let secret_resolver = resolver_for("@API_TOKEN = abc\n@auth = Bearer {{API_TOKEN}}\n");
        let secret = secret_resolver
            .resolve("auth")
            .unwrap_or_else(|_| crate::ResolvedValue::public(""));
        assert_eq!(secret.text(), "Bearer abc");
        assert_eq!(secret.sensitivity(), Sensitivity::Secret);
    }

    #[test]
    fn unresolved_variables_are_typed_errors() {
        let resolver = resolver_for("@host = {{missing}}\n");
        assert_eq!(
            resolver.resolve("host"),
            Err(ResolveError::Unresolved {
                name: "missing".to_owned()
            })
        );
    }

    #[test]
    fn deep_chains_stop_at_the_recursion_limit() {
        let mut resolver = Resolver::new();
        for depth in 0..=MAX_DEPTH {
            let expression = if depth == MAX_DEPTH {
                "leaf".to_owned()
            } else {
                format!("{{{{v{}}}}}", depth + 1)
            };
            let result = parse_document_with_diagnostics(&format!("@v{depth} = {expression}\n"));
            let template = match &result.document.items[0] {
                restclient_syntax::Item::FileVariable(variable) => variable.value.clone(),
                _ => unreachable!(),
            };
            resolver.insert_file_variable(format!("v{depth}"), template);
        }
        assert!(matches!(
            resolver.resolve("v0"),
            Err(ResolveError::RecursionLimit { .. })
        ));
    }
}
