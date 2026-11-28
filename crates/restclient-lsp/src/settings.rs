//! Typed LSP settings and workspace context.
//!
//! Settings arrive through `workspace/configuration` (section `restclient`).
//! The request is issued in a background task so a slow client can never
//! block the LSP message loop. Environment values are secrets, so [`Settings`]
//! has a hand-written `Debug` implementation that masks every value.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use restclient_core::{Environment, EnvironmentSet, UnresolvedPolicy, MASK};
use restclient_http::{ProxyConfig, SendOptions};
use serde::{de::Error as _, Deserialize, Deserializer};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::RwLock;
use tower_lsp_server::{
    ls_types::{ConfigurationItem, InitializeParams, Uri},
    Client,
};

/// Name of the shared environment in `restclient-core`.
pub(crate) const SHARED: &str = "$shared";

/// Default number of `.httpresp` files retained per request (prompt.md §4).
pub const DEFAULT_RESPONSE_FILES: usize = 5;

/// How a completed request is presented to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Presentation {
    /// Pick the first available strategy; currently resolves to [`Self::Document`].
    #[default]
    Auto,
    /// Write a `.httpresp` document and reveal it.
    Document,
    /// Show a summary in `window/showMessage`.
    Message,
    /// Run the CLI from `tasks.json` (configured in Zed, not by the server).
    Terminal,
}

impl Presentation {
    /// Resolves `auto` to the preferred concrete strategy.
    #[must_use]
    pub const fn resolve(self) -> Self {
        match self {
            Self::Auto => Self::Document,
            other => other,
        }
    }
}

/// How unresolved variables are treated during execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[non_exhaustive]
pub enum UnresolvedVariables {
    /// Fail the request (the default, matching diagnostics).
    #[default]
    #[serde(rename = "block")]
    Block,
    /// Substitute an empty string and warn.
    #[serde(rename = "warn")]
    Warn,
}

impl UnresolvedVariables {
    /// Converts the setting into the core resolver policy.
    #[must_use]
    pub const fn policy(self) -> UnresolvedPolicy {
        match self {
            Self::Block => UnresolvedPolicy::Error,
            Self::Warn => UnresolvedPolicy::Warn,
        }
    }
}

/// Every `restclient` setting from `prompt.md` §5.4.
///
/// These booleans mirror independent JSON keys; they are not state flags.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[non_exhaustive]
pub struct Settings {
    /// Whether redirects are followed.
    pub follow_redirect: bool,
    /// Request timeout in milliseconds.
    pub timeout_ms: u64,
    /// Headers added to every request.
    #[serde(deserialize_with = "deserialize_string_map")]
    pub default_headers: BTreeMap<String, String>,
    /// Proxy URL, if any.
    pub proxy: Option<String>,
    /// Hosts that bypass the proxy.
    pub exclude_hosts_for_proxy: Vec<String>,
    /// Whether cookies are persisted between requests.
    pub remember_cookies: bool,
    /// Named environments and their variables.
    #[serde(deserialize_with = "deserialize_environments")]
    pub environments: BTreeMap<String, BTreeMap<String, String>>,
    /// Name of the active environment.
    pub active_environment: Option<String>,
    /// Where completed requests are shown.
    pub presentation: Presentation,
    /// Directory for `.httpresp` files, relative to the workspace root.
    pub response_dir: PathBuf,
    /// Number of response documents retained per request.
    pub max_responses: usize,
    /// Response body cap in bytes; `None` uses the executor default.
    pub max_body_bytes: Option<usize>,
    /// Whether invalid TLS certificates are rejected.
    pub reject_unauthorized: bool,
    /// Additional CA certificate paths.
    pub certificates: Vec<PathBuf>,
    /// Whether `# @dependency` requests run automatically.
    pub auto_run_dependencies: bool,
    /// Handling of unresolved variables.
    pub unresolved_variables: UnresolvedVariables,
    /// Whether sent requests are recorded in history.
    pub history_enabled: bool,
    /// Whether history may store raw response bodies and full request targets.
    pub allow_unredacted_history: bool,
    /// Values supplied for `# @prompt` variables.
    #[serde(deserialize_with = "deserialize_string_map")]
    pub prompts: BTreeMap<String, String>,
    /// Prompt variable names whose values are not secret.
    pub public_prompts: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            follow_redirect: true,
            timeout_ms: 30_000,
            default_headers: BTreeMap::new(),
            proxy: None,
            exclude_hosts_for_proxy: Vec::new(),
            remember_cookies: true,
            environments: BTreeMap::new(),
            active_environment: None,
            presentation: Presentation::Auto,
            response_dir: PathBuf::from(".restclient/responses"),
            max_responses: DEFAULT_RESPONSE_FILES,
            max_body_bytes: None,
            reject_unauthorized: true,
            certificates: Vec::new(),
            auto_run_dependencies: true,
            unresolved_variables: UnresolvedVariables::Block,
            history_enabled: true,
            allow_unredacted_history: false,
            prompts: BTreeMap::new(),
            public_prompts: Vec::new(),
        }
    }
}

impl fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("follow_redirect", &self.follow_redirect)
            .field("timeout_ms", &self.timeout_ms)
            .field("default_headers", &MaskedMap(&self.default_headers))
            .field("proxy", &self.proxy)
            .field("exclude_hosts_for_proxy", &self.exclude_hosts_for_proxy)
            .field("environments", &MaskedEnvironments(&self.environments))
            .field("active_environment", &self.active_environment)
            .field("presentation", &self.presentation)
            .field("response_dir", &self.response_dir)
            .field("max_responses", &self.max_responses)
            .field("max_body_bytes", &self.max_body_bytes)
            .field("reject_unauthorized", &self.reject_unauthorized)
            .field("certificates", &self.certificates)
            .field("auto_run_dependencies", &self.auto_run_dependencies)
            .field("unresolved_variables", &self.unresolved_variables)
            .field("history_enabled", &self.history_enabled)
            .field("allow_unredacted_history", &self.allow_unredacted_history)
            .field("prompts", &MaskedMap(&self.prompts))
            .field("public_prompts", &self.public_prompts)
            .finish_non_exhaustive()
    }
}

impl Settings {
    /// Returns variable names visible to interpolation in the active
    /// environment and `$shared`, without copying any secret values.
    ///
    /// Completion uses this so environment values can never reach a label,
    /// documentation string or LSP response payload.
    #[must_use]
    pub fn visible_variable_names(&self) -> Vec<String> {
        let mut names = BTreeSet::new();
        if let Some(name) = self.active_environment.as_deref() {
            if let Some(variables) = self.environments.get(name) {
                names.extend(variables.keys().cloned());
            }
        }
        if let Some(variables) = self.environments.get(SHARED) {
            names.extend(variables.keys().cloned());
        }
        names.into_iter().collect()
    }

    /// Returns configured, switchable environment names in sorted order.
    ///
    /// `$shared` is a value layer rather than a selectable environment, and
    /// no variable values are returned, so this is safe for code-action titles.
    #[must_use]
    pub fn environment_names(&self) -> Vec<String> {
        self.environments
            .keys()
            .filter(|name| name.as_str() != SHARED)
            .cloned()
            .collect()
    }

    /// Builds the pure environment set described by these settings.
    #[must_use]
    pub fn environment_set(&self) -> EnvironmentSet {
        let mut set = EnvironmentSet::new();
        for (name, variables) in &self.environments {
            if name != SHARED {
                set.insert(environment(name, variables));
            }
        }
        if let Some(shared) = self.environments.get(SHARED) {
            set.set_shared(environment(SHARED, shared));
        }
        if let Some(active) = &self.active_environment {
            if set.activate(active.clone()).is_err() {
                tracing::warn!("configured active environment is unknown; ignoring it");
            }
        }
        set
    }

    /// Maps settings into the executor's send options.
    #[must_use]
    pub fn send_options(&self) -> SendOptions {
        let mut options = SendOptions::default()
            .with_follow_redirects(self.follow_redirect)
            .with_timeout(Duration::from_millis(self.timeout_ms))
            .with_cookies(self.remember_cookies)
            .with_reject_unauthorized(self.reject_unauthorized);
        if let Some(limit) = self.max_body_bytes {
            options = options.with_max_body_bytes(limit);
        }
        for (name, value) in &self.default_headers {
            options = options.with_default_header(name.clone(), value.clone());
        }
        if let Some(url) = &self.proxy {
            options = options.with_proxy(Some(ProxyConfig::All {
                url: url.clone(),
                exclude_hosts: self.exclude_hosts_for_proxy.clone(),
            }));
        }
        options
    }
}

fn environment(name: &str, variables: &BTreeMap<String, String>) -> Environment {
    let mut environment = Environment::new(name.to_owned());
    for (key, value) in variables {
        environment.insert(key.clone(), value.clone());
    }
    environment
}

struct MaskedMap<'a>(&'a BTreeMap<String, String>);

impl fmt::Debug for MaskedMap<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = formatter.debug_map();
        for key in self.0.keys() {
            map.entry(key, &MASK);
        }
        map.finish()
    }
}

struct MaskedEnvironments<'a>(&'a BTreeMap<String, BTreeMap<String, String>>);

impl fmt::Debug for MaskedEnvironments<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = formatter.debug_map();
        for (name, variables) in self.0 {
            map.entry(name, &MaskedMap(variables));
        }
        map.finish()
    }
}

fn deserialize_string_map<'de, D>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = BTreeMap::<String, Value>::deserialize(deserializer).map_err(D::Error::custom)?;
    Ok(raw
        .into_iter()
        .map(|(key, value)| (key, scalar_string(value)))
        .collect())
}

fn deserialize_environments<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = BTreeMap::<String, BTreeMap<String, Value>>::deserialize(deserializer)
        .map_err(D::Error::custom)?;
    Ok(raw
        .into_iter()
        .map(|(name, variables)| {
            (
                name,
                variables
                    .into_iter()
                    .map(|(key, value)| (key, scalar_string(value)))
                    .collect(),
            )
        })
        .collect())
}

pub(crate) fn scalar_string(value: Value) -> String {
    match value {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A failure while obtaining or interpreting client settings.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SettingsError {
    /// `workspace/configuration` did not complete.
    #[error("workspace/configuration failed: {0}")]
    Request(String),
    /// The returned value was not a valid settings object.
    #[error("invalid restclient settings: {0}")]
    Parse(String),
}

/// Parses the value returned for the `restclient` configuration section.
///
/// Accepts a bare settings object, Zed's nested `lsp.restclient-lsp.settings`
/// shape, or a one-element configuration array. Missing values use defaults.
///
/// # Errors
///
/// Returns [`SettingsError::Parse`] when a present setting has the wrong type.
pub fn settings_from_value(value: &Value) -> Result<Settings, SettingsError> {
    let Some(section) = select_section(value) else {
        return Ok(Settings::default());
    };
    serde_json::from_value(section.clone()).map_err(|error| SettingsError::Parse(error.to_string()))
}

/// Whether a value contains a recognisable `restclient` settings section.
#[must_use]
pub fn has_settings(value: &Value) -> bool {
    select_section(value).is_some()
}

fn select_section(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(items) => items.first().and_then(select_section),
        Value::Object(map) => {
            if let Some(section) = map.get("restclient") {
                return Some(section);
            }
            if let Some(section) = map
                .get("lsp")
                .and_then(|lsp| lsp.get("restclient-lsp"))
                .and_then(|server| server.get("settings"))
            {
                return Some(section);
            }
            if map.keys().any(|key| KNOWN_KEYS.contains(&key.as_str())) {
                return Some(value);
            }
            None
        }
        _ => None,
    }
}

const KNOWN_KEYS: &[&str] = &[
    "followRedirect",
    "timeoutMs",
    "defaultHeaders",
    "proxy",
    "excludeHostsForProxy",
    "rememberCookies",
    "environments",
    "activeEnvironment",
    "presentation",
    "responseDir",
    "maxResponses",
    "maxBodyBytes",
    "rejectUnauthorized",
    "certificates",
    "autoRunDependencies",
    "unresolvedVariables",
    "historyEnabled",
    "allowUnredactedHistory",
    "prompts",
    "publicPrompts",
];

/// Requests settings from the client. Call this outside the message loop.
///
/// # Errors
///
/// Returns [`SettingsError`] when the client rejects the request or returns
/// an invalid value.
pub async fn fetch_settings(client: &Client) -> Result<Settings, SettingsError> {
    let items = vec![ConfigurationItem {
        scope_uri: None,
        section: Some("restclient".to_owned()),
    }];
    let values = client
        .configuration(items)
        .await
        .map_err(|error| SettingsError::Request(error.to_string()))?;
    settings_from_value(values.first().unwrap_or(&Value::Null))
}

/// Spawns a settings fetch without blocking the caller.
///
/// Failures keep the previous settings and log a value-free warning.
pub fn spawn_refresh(client: Client, store: SettingsStore) {
    tokio::spawn(async move {
        match fetch_settings(&client).await {
            Ok(settings) => store.replace(settings).await,
            Err(error) => tracing::warn!(
                "could not refresh restclient settings; keeping previous values: {error}"
            ),
        }
    });
}

/// Shared, asynchronously readable settings and derived environment set.
#[derive(Clone, Debug)]
pub struct SettingsStore {
    inner: Arc<RwLock<State>>,
}

#[derive(Debug, Default)]
struct State {
    settings: Settings,
    environments: EnvironmentSet,
    workspace_root: Option<PathBuf>,
    configuration_supported: bool,
}

impl Default for SettingsStore {
    fn default() -> Self {
        Self {
            inner: Arc::new(RwLock::new(State::default())),
        }
    }
}

impl SettingsStore {
    /// Creates a store filled with defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of the current settings.
    pub async fn settings(&self) -> Settings {
        self.inner.read().await.settings.clone()
    }

    /// Returns a snapshot of the derived environment set.
    pub async fn environment_set(&self) -> EnvironmentSet {
        self.inner.read().await.environments.clone()
    }

    /// Returns secret-free variable names for interpolation completion.
    pub async fn visible_variable_names(&self) -> Vec<String> {
        self.inner.read().await.settings.visible_variable_names()
    }

    /// Returns configured switchable environment names without values.
    pub async fn environment_names(&self) -> Vec<String> {
        self.inner.read().await.settings.environment_names()
    }

    /// Returns the workspace root captured at initialization, if any.
    pub async fn workspace_root(&self) -> Option<PathBuf> {
        self.inner.read().await.workspace_root.clone()
    }

    /// Records the workspace root without touching settings.
    pub async fn set_workspace_root(&self, root: Option<PathBuf>) {
        self.inner.write().await.workspace_root = root;
    }

    /// Whether the client advertised `workspace/configuration` support.
    pub async fn supports_configuration(&self) -> bool {
        self.inner.read().await.configuration_supported
    }

    /// Records the client's `workspace/configuration` capability.
    pub async fn set_configuration_supported(&self, supported: bool) {
        self.inner.write().await.configuration_supported = supported;
    }

    /// Replaces the settings and rebuilds environments off the read path.
    pub async fn replace(&self, settings: Settings) {
        let environments = settings.environment_set();
        let mut state = self.inner.write().await;
        state.settings = settings;
        state.environments = environments;
    }

    /// Activates a configured environment without replacing other settings.
    ///
    /// Returns `false` for unknown names and for `$shared`, which is a value
    /// layer rather than a selectable environment. Both `Settings` and the
    /// derived `EnvironmentSet` are updated under one write lock so later
    /// reads cannot observe a half-applied switch.
    pub async fn switch_environment(&self, name: &str) -> bool {
        let mut state = self.inner.write().await;
        if name == SHARED || !state.settings.environments.contains_key(name) {
            return false;
        }
        state.settings.active_environment = Some(name.to_owned());
        state.environments = state.settings.environment_set();
        true
    }
}

/// Extracts the workspace root from `initialize` parameters.
#[must_use]
#[allow(deprecated)] // root_uri/root_path are still sent by some clients
pub fn workspace_root(params: &InitializeParams) -> Option<PathBuf> {
    params
        .root_uri
        .as_ref()
        .and_then(uri_path)
        .or_else(|| params.root_path.as_deref().map(PathBuf::from))
        .or_else(|| {
            params
                .workspace_folders
                .as_ref()
                .and_then(|folders| folders.first())
                .and_then(|folder| uri_path(&folder.uri))
        })
}

fn uri_path(uri: &Uri) -> Option<PathBuf> {
    uri.to_file_path().map(std::borrow::Cow::into_owned)
}

/// Whether the client advertises `workspace/configuration` support.
#[must_use]
pub fn supports_configuration(params: &InitializeParams) -> bool {
    params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|workspace| workspace.configuration)
        .unwrap_or(false)
}

/// Whether the client advertised `window/workDoneProgress` support.
#[must_use]
pub fn supports_work_done_progress(params: &InitializeParams) -> bool {
    params
        .capabilities
        .window
        .as_ref()
        .and_then(|window| window.work_done_progress)
        .unwrap_or(false)
}
