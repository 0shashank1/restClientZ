//! Pure environment model and precedence merge.
//!
//! Loading settings, `.zed/restclient.env.json` and `.env` is I/O and belongs
//! in the LSP (`prompt.md` §5.2). This module only stores the values it is
//! given and merges them in caller-declared priority order.

use std::collections::BTreeMap;

use crate::ResolveError;

/// One named environment: a flat map of variable names to raw values.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Environment {
    name: String,
    variables: BTreeMap<String, String>,
}

impl Environment {
    /// Creates an empty environment with the given name.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            variables: BTreeMap::new(),
        }
    }

    /// Returns the environment name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Inserts or replaces a variable, returning the previous value.
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.variables.insert(name.into(), value.into())
    }

    /// Looks up a raw value by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(String::as_str)
    }

    /// Returns the number of variables in this environment.
    #[must_use]
    pub fn len(&self) -> usize {
        self.variables.len()
    }

    /// Returns true when the environment has no variables.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.variables.is_empty()
    }

    /// Iterates over variables in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.variables
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}

/// Merges layers ordered from highest to lowest priority.
///
/// The first layer containing a name wins. The returned environment is named
/// `merged`; the original layers are not modified.
#[must_use]
pub fn merge_layers<'a>(layers: impl IntoIterator<Item = &'a Environment>) -> Environment {
    let mut merged = Environment::new("merged");
    for layer in layers {
        for (name, value) in &layer.variables {
            merged
                .variables
                .entry(name.clone())
                .or_insert_with(|| value.clone());
        }
    }
    merged
}

/// Named environments plus the `$shared` environment and an active selection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnvironmentSet {
    named: BTreeMap<String, Environment>,
    shared: Environment,
    active: Option<String>,
}

impl EnvironmentSet {
    /// Creates an empty set with no active environment.
    #[must_use]
    pub fn new() -> Self {
        Self {
            named: BTreeMap::new(),
            shared: Environment::new("$shared"),
            active: None,
        }
    }

    /// Adds or replaces a named environment.
    pub fn insert(&mut self, environment: Environment) {
        self.named.insert(environment.name.clone(), environment);
    }

    /// Replaces the `$shared` environment.
    pub fn set_shared(&mut self, shared: Environment) {
        self.shared = shared;
    }

    /// Returns the `$shared` environment.
    #[must_use]
    pub const fn shared(&self) -> &Environment {
        &self.shared
    }

    /// Selects the active environment by name.
    ///
    /// # Errors
    ///
    /// Returns [`ResolveError::UnknownEnvironment`] when no environment with
    /// that name has been inserted.
    pub fn activate(&mut self, name: impl Into<String>) -> Result<(), ResolveError> {
        let name = name.into();
        if self.named.contains_key(&name) {
            self.active = Some(name);
            Ok(())
        } else {
            Err(ResolveError::UnknownEnvironment { name })
        }
    }

    /// Clears the active selection.
    pub fn deactivate(&mut self) {
        self.active = None;
    }

    /// Returns the active environment, if one is selected.
    #[must_use]
    pub fn active(&self) -> Option<&Environment> {
        self.active.as_deref().and_then(|name| self.named.get(name))
    }

    /// Looks up a variable in the active environment, then in `$shared`.
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<&str> {
        self.active()
            .and_then(|environment| environment.get(name))
            .or_else(|| self.shared.get(name))
    }

    /// Iterates over named environments in name order.
    pub fn environments(&self) -> impl Iterator<Item = &Environment> {
        self.named.values()
    }
}

#[cfg(test)]
mod tests {
    use super::{merge_layers, Environment, EnvironmentSet};
    use crate::ResolveError;

    #[test]
    fn environment_stores_and_returns_values() {
        let mut environment = Environment::new("staging");
        assert!(environment.is_empty());
        assert_eq!(environment.insert("host", "https://staging"), None);
        assert_eq!(environment.get("host"), Some("https://staging"));
        assert_eq!(environment.len(), 1);
        assert_eq!(
            environment.insert("host", "https://other"),
            Some("https://staging".to_owned())
        );
        assert_eq!(environment.get("host"), Some("https://other"));
        assert_eq!(environment.iter().next(), Some(("host", "https://other")));
    }

    #[test]
    fn first_layer_wins_on_conflict() {
        let mut settings = Environment::new("settings");
        settings.insert("host", "from-settings");
        settings.insert("only-settings", "yes");
        let mut dotenv = Environment::new(".env");
        dotenv.insert("host", "from-dotenv");
        dotenv.insert("only-dotenv", "yes");

        let merged = merge_layers([&settings, &dotenv]);
        assert_eq!(merged.name(), "merged");
        assert_eq!(merged.get("host"), Some("from-settings"));
        assert_eq!(merged.get("only-settings"), Some("yes"));
        assert_eq!(merged.get("only-dotenv"), Some("yes"));
        assert_eq!(dotenv.get("host"), Some("from-dotenv"));
    }

    #[test]
    fn empty_merge_yields_empty_environment() {
        let merged = merge_layers(std::iter::empty::<&Environment>());
        assert!(merged.is_empty());
    }

    #[test]
    fn activation_requires_a_known_environment() {
        let mut set = EnvironmentSet::new();
        assert_eq!(
            set.activate("staging"),
            Err(ResolveError::UnknownEnvironment {
                name: "staging".to_owned()
            })
        );
        set.insert(Environment::new("staging"));
        assert_eq!(set.activate("staging"), Ok(()));
        assert_eq!(set.active().map(Environment::name), Some("staging"));
        set.deactivate();
        assert!(set.active().is_none());
    }

    #[test]
    fn lookup_prefers_active_then_shared() {
        let mut set = EnvironmentSet::new();
        let mut staging = Environment::new("staging");
        staging.insert("host", "staging-host");
        set.insert(staging);
        let mut shared = Environment::new("$shared");
        shared.insert("host", "shared-host");
        shared.insert("region", "shared-region");
        set.set_shared(shared);

        assert_eq!(set.lookup("host"), Some("shared-host"));
        assert_eq!(set.lookup("region"), Some("shared-region"));
        assert_eq!(set.activate("staging"), Ok(()));
        assert_eq!(set.lookup("host"), Some("staging-host"));
        assert_eq!(set.lookup("region"), Some("shared-region"));
        assert_eq!(set.lookup("missing"), None);
    }

    #[test]
    fn environments_are_iterated_in_name_order() {
        let mut set = EnvironmentSet::new();
        set.insert(Environment::new("zeta"));
        set.insert(Environment::new("alpha"));
        let names: Vec<&str> = set.environments().map(Environment::name).collect();
        assert_eq!(names, ["alpha", "zeta"]);
    }
}
