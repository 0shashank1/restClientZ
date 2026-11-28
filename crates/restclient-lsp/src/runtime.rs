//! I/O-backed inputs for the LSP resolver.
//!
//! `restclient-core` stays pure: this module supplies the clock, RNG and
//! process/filesystem values behind `SystemProvider`, and merges the optional
//! `.zed/restclient.env.json` and `.env` files with Zed settings. Settings
//! always win. No value is ever logged.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use restclient_core::{Environment, EnvironmentSet, ResolvedValue, Resolver, SystemProvider};
use restclient_syntax::Document;
use serde_json::Value;

use crate::settings::{scalar_string, Settings, SHARED};

const ENV_JSON_NAME: &str = ".zed/restclient.env.json";
const DOTENV_NAME: &str = ".env";

/// Supplies system variables from the LSP process and workspace dotenv file.
pub struct NativeSystemProvider {
    dotenv: BTreeMap<String, String>,
    state: AtomicU64,
}

impl fmt::Debug for NativeSystemProvider {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NativeSystemProvider")
            .field("dotenv_entries", &self.dotenv.len())
            .finish_non_exhaustive()
    }
}

impl NativeSystemProvider {
    /// Creates a provider whose `$dotenv` lookups use the given values.
    #[must_use]
    pub fn new(dotenv: BTreeMap<String, String>) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let seed =
            u64::try_from(nanos).unwrap_or(0x9e37_79b9_7f4a_7c15) ^ u64::from(std::process::id());
        Self {
            dotenv,
            state: AtomicU64::new(seed),
        }
    }
}

impl SystemProvider for NativeSystemProvider {
    fn unix_timestamp(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|duration| i64::try_from(duration.as_secs()).ok())
            .unwrap_or(0)
    }

    fn local_offset_seconds(&self) -> i32 {
        // UTC is used for local datetimes; no timezone dependency is needed.
        0
    }

    fn random_u64(&self) -> u64 {
        let mut value = self
            .state
            .fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        value
    }

    fn process_env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn dotenv(&self, name: &str) -> Option<String> {
        self.dotenv.get(name).cloned()
    }
}

/// Environments and dotenv values loaded for one workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkspaceEnvironment {
    /// Named environments after merging workspace files into settings.
    pub environments: EnvironmentSet,
    /// Values available as `$dotenv` variables.
    pub dotenv: BTreeMap<String, String>,
}

/// Loads workspace environment files and merges them beneath Zed settings.
#[must_use]
pub fn load_workspace_environment(
    root: Option<&Path>,
    settings: &Settings,
) -> WorkspaceEnvironment {
    let mut variables = settings.environments.clone();
    let mut dotenv = BTreeMap::new();

    if let Some(root) = root {
        let env_path = root.join(ENV_JSON_NAME);
        if env_path.is_file() {
            match std::fs::read_to_string(&env_path) {
                Ok(text) => {
                    if let Some(from_file) = parse_env_json(&text) {
                        for (name, values) in from_file {
                            let target = variables.entry(name).or_default();
                            for (key, value) in values {
                                target.entry(key).or_insert(value);
                            }
                        }
                    }
                }
                Err(error) => tracing::warn!("could not read {ENV_JSON_NAME}: {}", error.kind()),
            }
        }
        let dotenv_path = root.join(DOTENV_NAME);
        if dotenv_path.is_file() {
            match std::fs::read_to_string(&dotenv_path) {
                Ok(text) => dotenv = parse_dotenv(&text),
                Err(error) => tracing::warn!("could not read {DOTENV_NAME}: {}", error.kind()),
            }
        }
    }

    let mut environments = EnvironmentSet::new();
    for (name, values) in &variables {
        if name != SHARED {
            environments.insert(environment(name, values));
        }
    }
    let mut shared = variables.get(SHARED).cloned().unwrap_or_default();
    for (key, value) in &dotenv {
        shared.entry(key.clone()).or_insert_with(|| value.clone());
    }
    environments.set_shared(environment(SHARED, &shared));
    if let Some(active) = &settings.active_environment {
        if environments.activate(active.clone()).is_err() {
            tracing::warn!("configured active environment is unknown; ignoring it");
        }
    }

    WorkspaceEnvironment {
        environments,
        dotenv,
    }
}

fn environment(name: &str, variables: &BTreeMap<String, String>) -> Environment {
    let mut environment = Environment::new(name.to_owned());
    for (key, value) in variables {
        environment.insert(key.clone(), value.clone());
    }
    environment
}

fn parse_env_json(text: &str) -> Option<BTreeMap<String, BTreeMap<String, String>>> {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!("invalid {ENV_JSON_NAME}: {error}");
            return None;
        }
    };
    let section = value.get("environments").unwrap_or(&value);
    let object = section.as_object()?;
    Some(
        object
            .iter()
            .filter_map(|(name, values)| {
                values.as_object().map(|values| {
                    (
                        name.clone(),
                        values
                            .iter()
                            .map(|(key, value)| (key.clone(), scalar_string(value.clone())))
                            .collect(),
                    )
                })
            })
            .collect(),
    )
}

/// Parses dotenv lines, skipping malformed entries and `#` comments.
#[must_use]
pub(crate) fn parse_dotenv(text: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        let Some((name, value)) = body.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let value = value.trim();
        let unquoted = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            &value[1..value.len() - 1]
        } else {
            value
        };
        values.insert(name.to_owned(), unquoted.to_owned());
    }
    values
}

/// Builds a resolver for one parsed document using workspace settings.
#[must_use]
pub fn resolver_for(document: &Document, settings: &Settings, root: Option<&Path>) -> Resolver {
    let loaded = load_workspace_environment(root, settings);
    let mut resolver = Resolver::from_document(document, loaded.environments)
        .with_system_provider(NativeSystemProvider::new(loaded.dotenv))
        .with_unresolved_policy(settings.unresolved_variables.policy());
    for (name, value) in prompt_values(settings) {
        resolver.insert_prompt(name, value);
    }
    resolver
}

fn prompt_values(settings: &Settings) -> BTreeMap<String, ResolvedValue> {
    let public: BTreeSet<&str> = settings.public_prompts.iter().map(String::as_str).collect();
    let mut values = BTreeMap::new();
    for (name, value) in &settings.prompts {
        let value = if public.contains(name.as_str()) {
            ResolvedValue::public(value.clone())
        } else {
            ResolvedValue::secret(value.clone())
        };
        values.insert(name.clone(), value);
    }

    // `RESTCLIENT_PROMPT_<NAME>` gives non-interactive clients a way to pass
    // prompt values without editing settings. Only the lower-cased name is
    // derived; the value is never logged or exposed in a command title.
    for (key, value) in std::env::vars() {
        let Some(suffix) = key.strip_prefix("RESTCLIENT_PROMPT_") else {
            continue;
        };
        if suffix.is_empty() {
            continue;
        }
        let name = suffix.to_ascii_lowercase();
        values.entry(name.clone()).or_insert_with(|| {
            if public.contains(name.as_str()) {
                ResolvedValue::public(value)
            } else {
                ResolvedValue::secret(value)
            }
        });
    }
    values
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{parse_dotenv, parse_env_json, resolver_for, NativeSystemProvider};
    use restclient_core::SystemProvider;
    use restclient_syntax::parse_document;
    use serde_json::json;

    #[test]
    fn dotenv_skips_comments_and_strips_quotes() {
        let values = parse_dotenv(
            "# comment\nTOKEN=\"secret\"\nexport HOST = 'localhost'\nmalformed\n=empty\n",
        );
        assert_eq!(values["TOKEN"], "secret");
        assert_eq!(values["HOST"], "localhost");
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn env_json_accepts_bare_and_wrapped_shapes() {
        let bare = parse_env_json(r#"{"dev":{"token":"abc"},"$shared":{"v":1}}"#).unwrap();
        assert_eq!(bare["dev"]["token"], "abc");
        assert_eq!(bare["$shared"]["v"], "1");

        let wrapped = parse_env_json(r#"{"environments":{"dev":{"ok":true}}}"#).unwrap();
        assert_eq!(wrapped["dev"]["ok"], "true");
        assert!(parse_env_json("not json").is_none());
    }

    #[test]
    fn provider_reads_process_env_and_dotenv() {
        let provider = NativeSystemProvider::new([("KEY".to_owned(), "value".to_owned())].into());
        assert_eq!(provider.dotenv("KEY").as_deref(), Some("value"));
        assert_eq!(provider.dotenv("MISSING"), None);
        assert_ne!(provider.random_u64(), provider.random_u64());
        assert!(provider.unix_timestamp() > 0);
        assert!(!format!("{provider:?}").contains("value"));
    }

    #[test]
    fn resolver_uses_loaded_environments_and_dotenv_provider() {
        let root =
            std::env::temp_dir().join(format!("restclient-lsp-resolver-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).unwrap();
        }
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(".env"), "SUFFIX=health\n").unwrap();
        let settings = crate::settings_from_value(&json!({
            "environments": {"dev": {"host": "http://settings.test"}},
            "activeEnvironment": "dev"
        }))
        .unwrap();

        let document = parse_document("@target = {{host}}/{{$dotenv SUFFIX}}\n");
        let resolver = resolver_for(&document, &settings, Some(&root));
        let value = resolver.resolve("target").unwrap();
        assert_eq!(value.text(), "http://settings.test/health");

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn resolver_uses_prompt_settings_with_masked_by_default() {
        let settings = crate::settings_from_value(&json!({
            "prompts": {"token": "s3cr3t", "host": "https://example.com"},
            "publicPrompts": ["host"]
        }))
        .unwrap();
        let document = parse_document("demo\n");
        let resolver = resolver_for(&document, &settings, None);

        let token = resolver.resolve("token").unwrap();
        assert_eq!(token.text(), "s3cr3t");
        assert_eq!(token.masked(), "***");
        let host = resolver.resolve("host").unwrap();
        assert_eq!(host.text(), "https://example.com");
        assert_eq!(host.masked(), "https://example.com");
    }
}
