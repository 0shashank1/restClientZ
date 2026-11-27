//! Loading environments from Zed settings, env JSON and `.env`.
//!
//! Precedence follows `prompt.md` §5.2: Zed settings win, then
//! `.zed/restclient.env.json`, then workspace `.env`. Parsing is pure so the
//! merge rules can be unit tested without touching the filesystem.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use restclient_core::{Environment, EnvironmentSet, ResolveError};
use serde_json::Value;
use thiserror::Error;

/// Name of the JSON environment file inside `.zed`.
pub(crate) const ENV_JSON_NAME: &str = ".zed/restclient.env.json";
/// Name of the dotenv file at the workspace root.
pub(crate) const DOTENV_NAME: &str = ".env";
/// Name of Zed's settings file inside `.zed`.
pub(crate) const SETTINGS_NAME: &str = ".zed/settings.json";
/// Name used by core for variables available in every environment.
pub(crate) const SHARED: &str = "$shared";

/// A failure while reading or interpreting configuration files.
#[derive(Debug, Error)]
#[non_exhaustive]
pub(crate) enum SettingsError {
    /// A configuration file could not be read.
    #[error("could not read '{path}': {message}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O message.
        message: String,
    },

    /// A configuration file is not valid JSON.
    #[error("invalid JSON in '{path}': {message}")]
    Json {
        /// Path that failed.
        path: PathBuf,
        /// Underlying parser message.
        message: String,
    },

    /// A setting has the wrong JSON type.
    #[error("'{key}' must be {expected}")]
    Type {
        /// Setting name.
        key: String,
        /// Expected JSON shape.
        expected: &'static str,
    },
}

/// REST Client-related settings extracted from Zed's `settings.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) struct CliSettings {
    /// Named environments, each mapping variable names to values.
    pub environments: BTreeMap<String, BTreeMap<String, String>>,
    /// Environment selected by `activeEnvironment`.
    pub active_environment: Option<String>,
    /// `block` or `warn` handling of unresolved variables.
    pub unresolved_variables: Option<String>,
    /// Headers added to every request.
    pub default_headers: BTreeMap<String, String>,
    /// Maximum response body size in bytes.
    pub max_body_bytes: Option<usize>,
}

/// Everything the CLI loaded for one workspace.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub(crate) struct LoadedSettings {
    /// Parsed Zed settings.
    pub settings: CliSettings,
    /// Environments merged across all sources.
    pub environments: EnvironmentSet,
    /// Values from workspace `.env`, available as `$dotenv` variables.
    pub dotenv: BTreeMap<String, String>,
}

/// Finds a workspace root by walking up from `path` looking for `.zed`.
#[must_use]
pub(crate) fn find_workspace_root(path: &Path) -> PathBuf {
    let start = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    for ancestor in start.ancestors() {
        if ancestor.join(".zed").is_dir() {
            return ancestor.to_path_buf();
        }
    }
    start.to_path_buf()
}

/// Parses the REST Client portion of a Zed `settings.json`.
///
/// Both the full Zed shape (`{"lsp":{"restclient-lsp":{"settings":{...}}}}`)
/// and a bare settings object are accepted.
///
/// # Errors
///
/// Returns [`SettingsError::Json`] for malformed JSON and
/// [`SettingsError::Type`] for settings with unexpected types.
pub(crate) fn parse_settings_json(text: &str) -> Result<CliSettings, SettingsError> {
    let root: Value = serde_json::from_str(text).map_err(|error| SettingsError::Json {
        path: PathBuf::from("settings.json"),
        message: error.to_string(),
    })?;
    let settings = root
        .get("lsp")
        .and_then(|value| value.get("restclient-lsp"))
        .and_then(|value| value.get("settings"))
        .or_else(|| root.get("settings"))
        .unwrap_or(&root);

    let mut parsed = CliSettings {
        environments: parse_environment_object(settings.get("environments"))?,
        ..CliSettings::default()
    };
    if let Some(value) = settings.get("activeEnvironment") {
        parsed.active_environment = string_value(value, "activeEnvironment")?;
    }
    if let Some(value) = settings.get("unresolvedVariables") {
        parsed.unresolved_variables = string_value(value, "unresolvedVariables")?;
    }
    if let Some(value) = settings.get("defaultHeaders") {
        parsed.default_headers = string_map(value, "defaultHeaders")?;
    }
    if let Some(value) = settings.get("maxBodyBytes") {
        let number = value.as_u64().ok_or_else(|| SettingsError::Type {
            key: "maxBodyBytes".to_owned(),
            expected: "a non-negative integer",
        })?;
        parsed.max_body_bytes = usize::try_from(number).ok();
    }
    Ok(parsed)
}

/// Parses `.zed/restclient.env.json`.
///
/// The file may be a bare `{ "dev": { ... } }` object or wrap it in an
/// `environments` key.
///
/// # Errors
///
/// Returns [`SettingsError::Json`] for malformed JSON and
/// [`SettingsError::Type`] for unexpected shapes.
pub(crate) fn parse_env_json(
    text: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, SettingsError> {
    let root: Value = serde_json::from_str(text).map_err(|error| SettingsError::Json {
        path: PathBuf::from(ENV_JSON_NAME),
        message: error.to_string(),
    })?;
    let environments = root.get("environments").unwrap_or(&root);
    parse_environment_object(Some(environments))
}

/// Parses workspace `.env` lines into a name→value map.
///
/// Blank lines and `#` comments are ignored, an optional `export` prefix is
/// removed, and matching surrounding quotes are stripped. Later definitions
/// win. Malformed lines are skipped so one bad line cannot disable the file.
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

/// Merges settings, env JSON and dotenv into a single environment set.
#[must_use]
pub(crate) fn merge_environments(
    settings: &CliSettings,
    file_environments: &BTreeMap<String, BTreeMap<String, String>>,
    dotenv: &BTreeMap<String, String>,
) -> EnvironmentSet {
    let mut names = settings.environments.keys().cloned().collect::<Vec<_>>();
    names.extend(file_environments.keys().cloned());
    names.sort_unstable();
    names.dedup();

    let mut set = EnvironmentSet::new();
    for name in names {
        if name != SHARED {
            set.insert(merged_environment(
                &name,
                settings,
                file_environments,
                dotenv,
                false,
            ));
        }
    }
    set.set_shared(merged_environment(
        SHARED,
        settings,
        file_environments,
        dotenv,
        true,
    ));
    set
}

/// Builds one environment with settings first, then env JSON, then dotenv.
///
/// The first layer containing a name wins, matching core's `merge_layers`.
fn merged_environment(
    name: &str,
    settings: &CliSettings,
    file_environments: &BTreeMap<String, BTreeMap<String, String>>,
    dotenv: &BTreeMap<String, String>,
    include_dotenv: bool,
) -> Environment {
    let mut environment = Environment::new(name);
    if let Some(variables) = settings.environments.get(name) {
        insert_missing(&mut environment, variables);
    }
    if let Some(variables) = file_environments.get(name) {
        insert_missing(&mut environment, variables);
    }
    if include_dotenv {
        insert_missing(&mut environment, dotenv);
    }
    environment
}

fn insert_missing(environment: &mut Environment, variables: &BTreeMap<String, String>) {
    for (key, value) in variables {
        if environment.get(key).is_none() {
            environment.insert(key, value);
        }
    }
}

/// Loads settings, environment files and dotenv from `workspace_root`.
///
/// # Errors
///
/// Returns [`SettingsError::Io`] when a discovered file cannot be read and
/// [`SettingsError::Json`] or [`SettingsError::Type`] for invalid content.
pub(crate) fn load(
    workspace_root: &Path,
    explicit_settings: Option<&Path>,
) -> Result<LoadedSettings, SettingsError> {
    let settings_path =
        explicit_settings.map_or_else(|| workspace_root.join(SETTINGS_NAME), Path::to_path_buf);
    let settings = if settings_path.is_file() {
        parse_settings_json(&read_text(&settings_path)?)?
    } else {
        CliSettings::default()
    };

    let env_path = workspace_root.join(ENV_JSON_NAME);
    let file_environments = if env_path.is_file() {
        parse_env_json(&read_text(&env_path)?)?
    } else {
        BTreeMap::new()
    };

    let dotenv_path = workspace_root.join(DOTENV_NAME);
    let dotenv = if dotenv_path.is_file() {
        parse_dotenv(&read_text(&dotenv_path)?)
    } else {
        BTreeMap::new()
    };

    Ok(LoadedSettings {
        environments: merge_environments(&settings, &file_environments, &dotenv),
        settings,
        dotenv,
    })
}

/// Activates an explicit `--env`, the configured `activeEnvironment`, or none.
///
/// # Errors
///
/// Returns [`ResolveError::UnknownEnvironment`] when the name is not defined.
pub(crate) fn activate(
    set: &mut EnvironmentSet,
    settings: &CliSettings,
    explicit: Option<&str>,
) -> Result<(), ResolveError> {
    if let Some(name) = explicit.or(settings.active_environment.as_deref()) {
        set.activate(name)
    } else {
        set.deactivate();
        Ok(())
    }
}

fn read_text(path: &Path) -> Result<String, SettingsError> {
    fs::read_to_string(path).map_err(|error| SettingsError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn parse_environment_object(
    value: Option<&Value>,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, SettingsError> {
    let Some(Value::Object(object)) = value else {
        return if value.is_none_or(Value::is_null) {
            Ok(BTreeMap::new())
        } else {
            Err(SettingsError::Type {
                key: "environments".to_owned(),
                expected: "a JSON object of named objects",
            })
        };
    };
    object
        .iter()
        .map(|(name, variables)| {
            let parsed = string_map(variables, &format!("environments.{name}"))?;
            Ok((name.clone(), parsed))
        })
        .collect()
}

fn string_map(value: &Value, key: &str) -> Result<BTreeMap<String, String>, SettingsError> {
    let Value::Object(object) = value else {
        return Err(SettingsError::Type {
            key: key.to_owned(),
            expected: "a JSON object of strings",
        });
    };
    object
        .iter()
        .map(|(name, value)| {
            let text = string_value(value, &format!("{key}.{name}"))?;
            Ok((name.clone(), text.unwrap_or_default()))
        })
        .collect()
}

fn string_value(value: &Value, key: &str) -> Result<Option<String>, SettingsError> {
    match value {
        Value::String(text) => Ok(Some(text.clone())),
        Value::Null => Ok(None),
        _ => Err(SettingsError::Type {
            key: key.to_owned(),
            expected: "a string",
        }),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)] // fixed fixtures must fail loudly
mod tests {
    use super::{
        activate, merge_environments, parse_dotenv, parse_env_json, parse_settings_json, BTreeMap,
        CliSettings, SHARED,
    };

    #[test]
    fn parses_full_zed_settings_shape() {
        let json = r#"{
            "lsp": { "restclient-lsp": { "settings": {
                "activeEnvironment": "dev",
                "unresolvedVariables": "warn",
                "defaultHeaders": { "X-Client": "zed" },
                "maxBodyBytes": 1024,
                "environments": {
                    "$shared": { "version": "v1" },
                    "dev": { "host": "http://localhost", "token": "dev" }
                }
            } } }
        }"#;
        let settings = parse_settings_json(json).expect("settings");
        assert_eq!(settings.active_environment.as_deref(), Some("dev"));
        assert_eq!(settings.unresolved_variables.as_deref(), Some("warn"));
        assert_eq!(settings.max_body_bytes, Some(1024));
        assert_eq!(
            settings.default_headers.get("X-Client").map(String::as_str),
            Some("zed")
        );
        assert_eq!(settings.environments["dev"]["host"], "http://localhost");
    }

    #[test]
    fn parses_bare_settings_and_rejects_wrong_types() {
        let settings =
            parse_settings_json(r#"{"environments": {"dev": {"a": "b"}}}"#).expect("settings");
        assert_eq!(settings.environments["dev"]["a"], "b");
        assert!(parse_settings_json(r#"{"environments": []}"#).is_err());
        assert!(parse_settings_json(r#"{"maxBodyBytes": "big"}"#).is_err());
    }

    #[test]
    fn parses_env_json_shapes() {
        let bare =
            parse_env_json(r#"{"dev": {"host": "one"}, "$shared": {"v": "1"}}"#).expect("bare");
        assert_eq!(bare["dev"]["host"], "one");
        let wrapped =
            parse_env_json(r#"{"environments": {"dev": {"host": "two"}}}"#).expect("wrapped");
        assert_eq!(wrapped["dev"]["host"], "two");
    }

    #[test]
    fn parses_dotenv_lines() {
        let values =
            parse_dotenv("# comment\n\nFOO=bar\nexport QUOTED=\"hello world\"\nBROKEN\nLAST='x'\n");
        assert_eq!(values["FOO"], "bar");
        assert_eq!(values["QUOTED"], "hello world");
        assert_eq!(values["LAST"], "x");
        assert_eq!(values.len(), 3);
    }

    #[test]
    fn merge_precedence_is_settings_then_json_then_dotenv() {
        let mut settings = CliSettings::default();
        settings.environments.insert(
            "dev".to_owned(),
            BTreeMap::from([("host".to_owned(), "from-settings".to_owned())]),
        );
        settings.environments.insert(
            SHARED.to_owned(),
            BTreeMap::from([("version".to_owned(), "v1".to_owned())]),
        );
        let file = BTreeMap::from([(
            "dev".to_owned(),
            BTreeMap::from([
                ("host".to_owned(), "from-json".to_owned()),
                ("token".to_owned(), "json-token".to_owned()),
            ]),
        )]);
        let dotenv = BTreeMap::from([("token".to_owned(), "dotenv-token".to_owned())]);
        let mut set = merge_environments(&settings, &file, &dotenv);
        activate(&mut set, &settings, Some("dev")).expect("activate");
        assert_eq!(set.lookup("host"), Some("from-settings"));
        assert_eq!(set.lookup("token"), Some("json-token"));
        assert_eq!(set.lookup("version"), Some("v1"));
    }

    #[test]
    fn dotenv_and_shared_apply_when_no_environment_is_active() {
        let settings = CliSettings::default();
        let file = BTreeMap::new();
        let dotenv = BTreeMap::from([("token".to_owned(), "dotenv-token".to_owned())]);
        let mut set = merge_environments(&settings, &file, &dotenv);
        assert_eq!(set.lookup("token"), Some("dotenv-token"));
        assert!(activate(&mut set, &settings, Some("missing")).is_err());
    }
}
