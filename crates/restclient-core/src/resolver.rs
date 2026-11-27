//! On-demand resolution of all variable kinds.
//!
//! File variables are kept as parsed [`Template`]s, so a definition may refer
//! to a variable declared later in the file. Resolution happens only when a
//! value is requested, which makes forward references natural and lets a
//! visited-name stack detect cycles without mutating shared state.
//!
//! Lookup order is request-scoped prompt values, request-variable expressions,
//! file variables, the active environment, `$shared`, then system variables.
//! Request variables read from an injected [`ResponseStore`] and system
//! variables use an injected [`SystemProvider`], keeping this crate pure.

use std::{collections::BTreeMap, fmt, sync::Arc};

use restclient_syntax::{Document, Item, Template, TemplatePart};

use crate::request_var::is_request_variable;
use crate::{
    is_system_expression, parse_request_variable, resolve_request_variable, resolve_system,
    EnvironmentSet, ResolveError, ResolvedValue, ResponseStore, Sensitivity, SystemProvider,
};

/// Guard against stack exhaustion from an extremely deep reference chain.
const MAX_DEPTH: usize = 64;

/// How a missing variable is handled during interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum UnresolvedPolicy {
    /// Fail with [`ResolveError::Unresolved`] (the `block` setting).
    #[default]
    Error,
    /// Substitute an empty string (the `warn` setting).
    ///
    /// Diagnostics still use [`Resolver::resolve`], which remains strict, so
    /// the LSP can warn without blocking a send.
    Warn,
}

/// Resolves templates using prompt values, file variables, environments,
/// request variables and system variables.
#[derive(Clone, Default)]
pub struct Resolver {
    prompts: BTreeMap<String, ResolvedValue>,
    variables: BTreeMap<String, Template>,
    environments: EnvironmentSet,
    responses: ResponseStore,
    system: Option<Arc<dyn SystemProvider + Send + Sync>>,
    unresolved_policy: UnresolvedPolicy,
}

impl fmt::Debug for Resolver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Resolver")
            .field("prompts", &self.prompts)
            .field("variables", &self.variables)
            .field("environments", &self.environments)
            .field("responses", &self.responses)
            .field("unresolved_policy", &self.unresolved_policy)
            .finish_non_exhaustive()
    }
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

    /// Adds or replaces a request-scoped prompt value, returning the old one.
    ///
    /// Prompt variables are P1 in the spec; the LSP/CLI supplies the value so
    /// core never opens an editor prompt or reads stdin.
    pub fn insert_prompt(
        &mut self,
        name: impl Into<String>,
        value: ResolvedValue,
    ) -> Option<ResolvedValue> {
        self.prompts.insert(name.into(), value)
    }

    /// Builder form of [`Self::insert_prompt`].
    #[must_use]
    pub fn with_prompt(mut self, name: impl Into<String>, value: ResolvedValue) -> Self {
        self.insert_prompt(name, value);
        self
    }

    /// Replaces the response store used by request variables.
    pub fn set_responses(&mut self, responses: ResponseStore) {
        self.responses = responses;
    }

    /// Builder form of [`Self::set_responses`].
    #[must_use]
    pub fn with_responses(mut self, responses: ResponseStore) -> Self {
        self.set_responses(responses);
        self
    }

    /// Returns the response store used by request variables.
    #[must_use]
    pub const fn responses(&self) -> &ResponseStore {
        &self.responses
    }

    /// Installs the provider used by system variables.
    ///
    /// The provider is shared behind an `Arc` so an LSP can keep one resolver
    /// while the provider supplies clock, RNG and environment values.
    #[must_use]
    pub fn with_system_provider(
        mut self,
        provider: impl SystemProvider + Send + Sync + 'static,
    ) -> Self {
        self.system = Some(Arc::new(provider));
        self
    }

    /// Sets how missing variables are handled during interpolation.
    #[must_use]
    pub const fn with_unresolved_policy(mut self, policy: UnresolvedPolicy) -> Self {
        self.unresolved_policy = policy;
        self
    }

    /// Returns the configured unresolved-variable policy.
    #[must_use]
    pub const fn unresolved_policy(&self) -> UnresolvedPolicy {
        self.unresolved_policy
    }

    /// Returns the environments used by this resolver.
    #[must_use]
    pub const fn environments(&self) -> &EnvironmentSet {
        &self.environments
    }

    /// Resolves a name using the full precedence chain.
    ///
    /// This method is always strict: even with [`UnresolvedPolicy::Warn`] it
    /// returns [`ResolveError::Unresolved`] so the LSP can emit diagnostics.
    /// Interpolation uses [`Self::resolve_template`], which applies the policy.
    ///
    /// # Errors
    ///
    /// Returns [`ResolveError::Cycle`] for a reference cycle,
    /// [`ResolveError::RecursionLimit`] for an over-deep chain,
    /// [`ResolveError::InvalidExpression`] or [`ResolveError::InvalidPath`] for
    /// malformed request variables and [`ResolveError::Unresolved`] when no
    /// definition exists.
    pub fn resolve(&self, name: &str) -> Result<ResolvedValue, ResolveError> {
        self.resolve_name(name.trim(), &mut Vec::new(), false)
    }

    /// Resolves every variable reference in a parsed template.
    ///
    /// # Errors
    ///
    /// Propagates the same errors as [`Self::resolve`].
    pub fn resolve_template(&self, template: &Template) -> Result<ResolvedValue, ResolveError> {
        let lossy = matches!(self.unresolved_policy, UnresolvedPolicy::Warn);
        self.resolve_parts(template, &mut Vec::new(), lossy)
    }

    fn resolve_name(
        &self,
        name: &str,
        stack: &mut Vec<String>,
        lossy: bool,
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

        // Prompt values are supplied by the caller for the current request.
        if let Some(value) = self.prompts.get(name) {
            return Ok(value.clone());
        }

        // Request-variable syntax is distinctive, so a saved exchange wins
        // over a same-named file variable. A prompt value can still override it.
        if is_request_variable(name) {
            let variable = parse_request_variable(name)?;
            return resolve_request_variable(&variable, &self.responses);
        }

        if let Some(template) = self.variables.get(name) {
            stack.push(name.to_owned());
            let result = self.resolve_parts(template, stack, lossy);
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

        if is_system_expression(name) {
            if let Some(provider) = &self.system {
                return resolve_system(name, provider.as_ref());
            }
        }

        if lossy {
            return Ok(ResolvedValue::new(
                String::new(),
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
        lossy: bool,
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
                    let value = self.resolve_name(variable.expression.trim(), stack, lossy)?;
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
#[allow(clippy::expect_used)] // fixtures below are fixed and must parse
mod tests {
    use restclient_syntax::{parse_document_with_diagnostics, Item};

    use super::{Resolver, UnresolvedPolicy, MAX_DEPTH};
    use crate::{
        Environment, EnvironmentSet, RequestSnapshot, ResolveError, ResolvedValue,
        ResponseSnapshot, ResponseStore, Sensitivity, SystemProvider, MASK,
    };

    #[derive(Debug)]
    struct FixedProvider;

    impl SystemProvider for FixedProvider {
        fn unix_timestamp(&self) -> i64 {
            0
        }

        fn local_offset_seconds(&self) -> i32 {
            0
        }

        fn random_u64(&self) -> u64 {
            0
        }

        fn process_env(&self, name: &str) -> Option<String> {
            (name == "API_TOKEN").then(|| "env-secret".to_owned())
        }

        fn dotenv(&self, name: &str) -> Option<String> {
            (name == "REGION").then(|| "eu-west".to_owned())
        }
    }

    fn store_with_token() -> ResponseStore {
        let request = RequestSnapshot::new("login", "POST", "https://example.com/login");
        let response = ResponseSnapshot::new(200, "OK").with_body("{\"token\":\"abc123\"}");
        let mut store = ResponseStore::new(0);
        store.insert("login", request, response);
        store
    }

    fn file_template(source: &str) -> restclient_syntax::Template {
        let result = parse_document_with_diagnostics(source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        match &result.document.items[0] {
            Item::FileVariable(variable) => variable.value.clone(),
            _ => unreachable!("fixture declares a file variable"),
        }
    }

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

    #[test]
    fn prompt_values_override_file_variables_and_request_variables() {
        let source = "@host = file-host\n";
        let result = parse_document_with_diagnostics(source);
        let mut production = Environment::new("prod");
        production.insert("host", "env-host");
        let mut environments = EnvironmentSet::new();
        environments.insert(production);
        assert_eq!(environments.activate("prod"), Ok(()));

        let resolver = Resolver::from_document(&result.document, environments)
            .with_prompt("host", ResolvedValue::public("prompt-host"))
            .with_prompt(
                "login.response.body.$.token",
                ResolvedValue::secret("prompt-token"),
            );
        assert_eq!(
            resolver
                .resolve("host")
                .map(|value| value.text().to_owned()),
            Ok("prompt-host".to_owned())
        );
        assert_eq!(
            resolver
                .resolve("login.response.body.$.token")
                .map(|value| value.text().to_owned()),
            Ok("prompt-token".to_owned())
        );
    }

    #[test]
    fn file_variable_beats_environment_and_environment_beats_shared() {
        let mut production = Environment::new("prod");
        production.insert("host", "env-host");
        let mut environments = EnvironmentSet::new();
        environments.insert(production);
        let mut shared = Environment::new("$shared");
        shared.insert("host", "shared-host");
        environments.set_shared(shared);
        assert_eq!(environments.activate("prod"), Ok(()));

        let empty = parse_document_with_diagnostics("");
        let without_file = Resolver::from_document(&empty.document, environments.clone());
        assert_eq!(
            without_file
                .resolve("host")
                .map(|value| value.text().to_owned()),
            Ok("env-host".to_owned())
        );

        let source = "@host = file-host\n";
        let result = parse_document_with_diagnostics(source);
        let with_file = Resolver::from_document(&result.document, environments);
        assert_eq!(
            with_file
                .resolve("host")
                .map(|value| value.text().to_owned()),
            Ok("file-host".to_owned())
        );
    }

    #[test]
    fn system_variables_are_last_and_environment_values_are_secret() {
        let mut production = Environment::new("prod");
        production.insert("$guid", "from-env");
        let mut environments = EnvironmentSet::new();
        environments.insert(production);
        assert_eq!(environments.activate("prod"), Ok(()));

        let empty = parse_document_with_diagnostics("");
        let resolver = Resolver::from_document(&empty.document, environments)
            .with_system_provider(FixedProvider);
        assert_eq!(
            resolver
                .resolve("$guid")
                .map(|value| value.text().to_owned()),
            Ok("from-env".to_owned())
        );

        let token = resolver
            .resolve("$processEnv API_TOKEN")
            .expect("process env variable");
        assert_eq!(token.text(), "env-secret");
        assert_eq!(token.masked(), MASK);
        assert_eq!(
            resolver
                .resolve("$dotenv REGION")
                .map(|value| value.text().to_owned()),
            Ok("eu-west".to_owned())
        );
    }

    #[test]
    fn request_variables_resolve_lazily_and_mask_nested_templates() {
        let resolver = Resolver::new().with_responses(store_with_token());
        let value = resolver
            .resolve("login.response.body.$.token")
            .expect("request variable");
        assert_eq!(value.text(), "abc123");
        assert_eq!(value.masked(), MASK);
        assert!(matches!(
            resolver.resolve("other.response.status"),
            Err(ResolveError::NotYetExecuted { .. })
        ));

        let template = file_template("@auth = Bearer {{login.response.body.$.token}}\n");
        let nested = Resolver::new()
            .with_responses(store_with_token())
            .resolve_template(&template)
            .expect("nested template");
        assert_eq!(nested.text(), "Bearer abc123");
        assert_eq!(nested.masked(), MASK);
    }

    #[test]
    fn unresolved_policy_only_softens_missing_variables() {
        let template = file_template("@url = https://{{host}}/{{missing}}\n");
        let strict = Resolver::new();
        assert_eq!(
            strict.resolve("missing"),
            Err(ResolveError::Unresolved {
                name: "missing".to_owned()
            })
        );

        let warn = Resolver::new().with_unresolved_policy(UnresolvedPolicy::Warn);
        assert_eq!(warn.unresolved_policy(), UnresolvedPolicy::Warn);
        // Diagnostics stay strict even in warn mode.
        assert_eq!(
            warn.resolve("missing"),
            Err(ResolveError::Unresolved {
                name: "missing".to_owned()
            })
        );
        assert_eq!(
            warn.resolve_template(&template)
                .map(|value| value.text().to_owned()),
            Ok("https:///".to_owned())
        );

        let cyclic = parse_document_with_diagnostics("@url = {{a}}\n@a = {{b}}\n@b = {{a}}\n");
        let cyclic_resolver = Resolver::from_document(&cyclic.document, EnvironmentSet::new())
            .with_unresolved_policy(UnresolvedPolicy::Warn);
        assert!(matches!(
            cyclic_resolver.resolve_template(&file_template("@url = {{a}}\n")),
            Err(ResolveError::Cycle { .. })
        ));

        let self_cycle = parse_document_with_diagnostics("@url = {{a}}\n@a = {{a}}\n");
        let self_resolver = Resolver::from_document(&self_cycle.document, EnvironmentSet::new())
            .with_unresolved_policy(UnresolvedPolicy::Warn);
        assert!(matches!(
            self_resolver.resolve_template(&file_template("@url = {{a}}\n")),
            Err(ResolveError::Cycle { .. })
        ));
    }

    #[test]
    fn prompt_sensitivity_propagates_through_templates() {
        let template = file_template("@auth = Bearer {{session}}\n");
        let value = Resolver::new()
            .with_prompt("session", ResolvedValue::secret("s3cr3t"))
            .resolve_template(&template)
            .expect("prompt template");
        assert_eq!(value.text(), "Bearer s3cr3t");
        assert_eq!(value.masked(), MASK);
    }
}
