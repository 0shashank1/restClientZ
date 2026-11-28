#![allow(clippy::expect_used, clippy::panic)]

//! Unit tests for typed LSP settings, environment derivation and root capture.

use std::time::Duration;

use restclient_core::UnresolvedPolicy;
use restclient_http::ProxyConfig;
use restclient_lsp::{
    settings_from_value, supports_configuration, supports_work_done_progress, workspace_root,
    Presentation, Settings, SettingsStore, UnresolvedVariables,
};
use serde_json::{json, Value};
use tower_lsp_server::ls_types::InitializeParams;

#[test]
fn defaults_cover_every_documented_key() {
    let settings = Settings::default();
    assert!(settings.follow_redirect);
    assert_eq!(settings.timeout_ms, 30_000);
    assert!(settings.default_headers.is_empty());
    assert_eq!(settings.proxy, None);
    assert_eq!(settings.exclude_hosts_for_proxy, Vec::<String>::new());
    assert!(settings.remember_cookies);
    assert!(settings.environments.is_empty());
    assert_eq!(settings.active_environment, None);
    assert_eq!(settings.presentation, Presentation::Auto);
    assert_eq!(settings.presentation.resolve(), Presentation::Document);
    assert_eq!(
        settings.response_dir.to_string_lossy(),
        ".restclient/responses"
    );
    assert_eq!(settings.max_responses, 5);
    assert_eq!(settings.max_body_bytes, None);
    assert!(settings.reject_unauthorized);
    assert_eq!(settings.certificates, Vec::<std::path::PathBuf>::new());
    assert!(settings.auto_run_dependencies);
    assert_eq!(settings.unresolved_variables, UnresolvedVariables::Block);
    assert!(settings.history_enabled);
    assert!(!settings.allow_unredacted_history);
    assert_eq!(settings.prompts, std::collections::BTreeMap::new());
    assert_eq!(settings.public_prompts, Vec::<String>::new());
}

#[test]
fn parses_full_settings_object_with_scalar_coercion() {
    let value = json!({
        "followRedirect": false,
        "timeoutMs": 5000,
        "defaultHeaders": {"X-Key": "abc", "X-Count": 7},
        "proxy": "http://proxy.test:8080",
        "excludeHostsForProxy": ["localhost"],
        "rememberCookies": false,
        "environments": {
            "$shared": {"version": "v1", "retries": 3},
            "dev": {"token": "dev-secret", "secure": true}
        },
        "activeEnvironment": "dev",
        "presentation": "message",
        "responseDir": "responses",
        "maxResponses": 3,
        "maxBodyBytes": 1024,
        "rejectUnauthorized": false,
        "certificates": ["ca.pem"],
        "autoRunDependencies": false,
        "unresolvedVariables": "warn",
        "historyEnabled": false,
        "allowUnredactedHistory": true,
        "prompts": {"token": "s3cr3t", "host": "https://example.com"},
        "publicPrompts": ["host"]
    });
    let settings = settings_from_value(&value).expect("valid settings");

    assert!(!settings.follow_redirect);
    assert_eq!(settings.timeout_ms, 5000);
    assert_eq!(settings.default_headers["X-Count"], "7");
    assert_eq!(settings.environments["dev"]["token"], "dev-secret");
    assert_eq!(settings.environments["$shared"]["retries"], "3");
    assert_eq!(settings.environments["dev"]["secure"], "true");
    assert_eq!(settings.presentation, Presentation::Message);
    assert_eq!(settings.response_dir.to_string_lossy(), "responses");
    assert_eq!(settings.max_responses, 3);
    assert_eq!(settings.max_body_bytes, Some(1024));
    assert!(!settings.reject_unauthorized);
    assert_eq!(settings.certificates[0].to_string_lossy(), "ca.pem");
    assert!(!settings.auto_run_dependencies);
    assert_eq!(
        settings.unresolved_variables.policy(),
        UnresolvedPolicy::Warn
    );
    assert!(!settings.history_enabled);
    assert!(settings.allow_unredacted_history);
    assert_eq!(settings.prompts["token"], "s3cr3t");
    assert_eq!(settings.public_prompts, ["host"]);
    let debug = format!("{settings:?}");
    assert!(!debug.contains("s3cr3t"), "debug: {debug}");
}

#[test]
fn accepts_zed_shape_and_configuration_array() {
    let nested = json!({
        "lsp": {"restclient-lsp": {"settings": {"timeoutMs": 9000}}}
    });
    let settings = settings_from_value(&nested).expect("nested settings");
    assert_eq!(settings.timeout_ms, 9000);
    assert!(settings.follow_redirect);

    let array = json!([{"presentation": "message"}]);
    let settings = settings_from_value(&array).expect("array settings");
    assert_eq!(settings.presentation, Presentation::Message);

    let wrapped = json!({"restclient": {"presentation": "terminal"}});
    let settings = settings_from_value(&wrapped).expect("wrapped settings");
    assert_eq!(settings.presentation, Presentation::Terminal);

    let auto = json!({"presentation": "auto"});
    let settings = settings_from_value(&auto).expect("auto settings");
    assert_eq!(settings.presentation, Presentation::Auto);
    assert_eq!(settings.presentation.resolve(), Presentation::Document);
}

#[test]
fn missing_and_unknown_shapes_use_defaults() {
    let settings = settings_from_value(&Value::Null).expect("null settings");
    assert_eq!(settings, Settings::default());

    let settings = settings_from_value(&json!([null])).expect("empty configuration result");
    assert_eq!(settings, Settings::default());

    let settings = settings_from_value(&json!({"unrelated": true})).expect("unknown shape");
    assert_eq!(settings, Settings::default());
}

#[test]
fn send_options_map_all_executor_settings() {
    let value = json!({
        "followRedirect": false,
        "timeoutMs": 2500,
        "defaultHeaders": {"X-Key": "abc"},
        "proxy": "http://proxy.test:8080",
        "excludeHostsForProxy": ["localhost", "127.0.0.1"],
        "rememberCookies": false,
        "maxBodyBytes": 1024,
        "rejectUnauthorized": false
    });
    let settings = settings_from_value(&value).expect("valid settings");
    let options = settings.send_options();

    assert!(!options.follow_redirects);
    assert_eq!(options.timeout, Duration::from_millis(2500));
    assert!(!options.use_cookies);
    assert_eq!(options.max_body_bytes, 1024);
    assert!(!options.reject_unauthorized);
    assert_eq!(options.default_headers.len(), 1);
    assert_eq!(options.default_headers[0].name, "X-Key");
    match options.proxy {
        Some(ProxyConfig::All { url, exclude_hosts }) => {
            assert_eq!(url, "http://proxy.test:8080");
            assert_eq!(exclude_hosts, ["localhost", "127.0.0.1"]);
        }
        other => panic!("unexpected proxy: {other:?}"),
    }

    let defaults = Settings::default().send_options();
    assert!(defaults.follow_redirects);
    assert_eq!(defaults.timeout, Duration::from_secs(30));
    assert!(defaults.use_cookies);
    assert!(defaults.reject_unauthorized);
    assert_eq!(defaults.proxy, None);
}

#[test]
fn has_settings_distinguishes_payloads_from_unknown_values() {
    assert!(restclient_lsp::has_settings(&json!({"timeoutMs": 10})));
    assert!(restclient_lsp::has_settings(&json!({
        "lsp": {"restclient-lsp": {"settings": {"timeoutMs": 10}}}
    })));
    assert!(!restclient_lsp::has_settings(&json!({})));
    assert!(!restclient_lsp::has_settings(&Value::Null));
}

#[test]
fn wrong_setting_type_is_an_error() {
    let result = settings_from_value(&json!({"timeoutMs": "soon"}));
    assert!(result.is_err());
}

#[test]
fn environment_set_resolves_shared_and_active_variables() {
    let value = json!({
        "environments": {
            "$shared": {"version": "v1"},
            "dev": {"host": "http://localhost", "version": "override"}
        },
        "activeEnvironment": "dev"
    });
    let settings = settings_from_value(&value).expect("valid settings");
    let environments = settings.environment_set();

    assert_eq!(environments.lookup("host"), Some("http://localhost"));
    assert_eq!(environments.lookup("version"), Some("override"));
    assert_eq!(environments.shared().get("version"), Some("v1"));
}

#[test]
fn visible_variable_names_exclude_values_and_inactive_environments() {
    let value = json!({
        "environments": {
            "$shared": {"region": "eu-west-1"},
            "dev": {"token": "dev-secret", "host": "http://dev.test"},
            "prod": {"token": "prod-secret"}
        },
        "activeEnvironment": "dev"
    });
    let settings = settings_from_value(&value).expect("valid settings");

    assert_eq!(
        settings.visible_variable_names(),
        vec!["host", "region", "token"]
    );
    assert!(!format!("{:?}", settings.visible_variable_names()).contains("secret"));
}

#[test]
fn environment_names_are_sorted_and_value_free() {
    let value = json!({
        "environments": {
            "prod": {"token": "prod-secret"},
            "$shared": {"region": "shared-secret"},
            "dev": {"token": "dev-secret"}
        }
    });
    let settings = settings_from_value(&value).expect("valid settings");

    assert_eq!(settings.environment_names(), vec!["dev", "prod"]);
    assert!(!format!("{:?}", settings.environment_names()).contains("secret"));
}

#[test]
fn debug_output_never_contains_setting_values() {
    let value = json!({
        "defaultHeaders": {"Authorization": "Bearer top-secret"},
        "environments": {"dev": {"token": "dev-secret"}}
    });
    let settings = settings_from_value(&value).expect("valid settings");
    let debug = format!("{settings:?}");

    assert!(!debug.contains("top-secret"));
    assert!(!debug.contains("dev-secret"));
    assert!(debug.contains("***"));
}

#[tokio::test]
async fn store_replaces_settings_and_rebuilds_environments() {
    let store = SettingsStore::new();
    assert_eq!(store.settings().await, Settings::default());
    assert!(!store.supports_configuration().await);
    store
        .set_workspace_root(Some(std::path::PathBuf::from("/workspace")))
        .await;
    store.set_configuration_supported(true).await;

    let value = json!({
        "environments": {"dev": {"host": "localhost"}},
        "activeEnvironment": "dev"
    });
    store
        .replace(settings_from_value(&value).expect("valid settings"))
        .await;

    assert_eq!(
        store.workspace_root().await,
        Some(std::path::PathBuf::from("/workspace"))
    );
    assert!(store.supports_configuration().await);
    assert_eq!(
        store.environment_set().await.lookup("host"),
        Some("localhost")
    );
    assert_eq!(
        store.settings().await.environments["dev"]["host"],
        "localhost"
    );
}

#[tokio::test]
async fn store_switches_environment_without_replacing_settings() {
    let store = SettingsStore::new();
    let value = json!({
        "environments": {
            "$shared": {"region": "shared-secret"},
            "dev": {"token": "dev-secret", "host": "http://dev.test"},
            "prod": {"token": "prod-secret"}
        },
        "activeEnvironment": "dev",
        "maxBodyBytes": 4096
    });
    store
        .replace(settings_from_value(&value).expect("valid settings"))
        .await;

    assert!(store.switch_environment("prod").await);
    assert_eq!(
        store.settings().await.active_environment.as_deref(),
        Some("prod")
    );
    assert_eq!(store.settings().await.max_body_bytes, Some(4096));
    assert_eq!(
        store.environment_set().await.lookup("token"),
        Some("prod-secret")
    );
    assert_eq!(
        store.visible_variable_names().await,
        vec!["region", "token"]
    );

    assert!(!store.switch_environment("missing").await);
    assert!(!store.switch_environment("$shared").await);
    assert_eq!(
        store.settings().await.active_environment.as_deref(),
        Some("prod")
    );
}

fn init_params(value: Value) -> InitializeParams {
    serde_json::from_value(value).expect("valid initialize params")
}

#[test]
fn workspace_root_prefers_root_uri_then_path_then_folder() {
    let params = init_params(json!({
        "capabilities": {},
        "rootUri": "file:///from-uri",
        "rootPath": "/from-path",
        "workspaceFolders": [{"uri": "file:///from-folder", "name": "folder"}]
    }));
    assert_eq!(
        workspace_root(&params),
        Some(std::path::PathBuf::from("/from-uri"))
    );

    let params = init_params(json!({"capabilities": {}, "rootPath": "/from-path"}));
    assert_eq!(
        workspace_root(&params),
        Some(std::path::PathBuf::from("/from-path"))
    );

    let params = init_params(json!({
        "capabilities": {},
        "workspaceFolders": [{"uri": "file:///from-folder", "name": "folder"}]
    }));
    assert_eq!(
        workspace_root(&params),
        Some(std::path::PathBuf::from("/from-folder"))
    );

    let params = init_params(json!({"capabilities": {}}));
    assert_eq!(workspace_root(&params), None);
}

#[test]
fn configuration_support_is_only_assumed_when_advertised() {
    let params = init_params(json!({"capabilities": {}}));
    assert!(!supports_configuration(&params));

    let params = init_params(json!({
        "capabilities": {"workspace": {"configuration": true}}
    }));
    assert!(supports_configuration(&params));

    let params = init_params(json!({
        "capabilities": {"workspace": {"configuration": false}}
    }));
    assert!(!supports_configuration(&params));
}

#[test]
fn progress_support_is_only_assumed_when_advertised() {
    let params = init_params(json!({"capabilities": {}}));
    assert!(!supports_work_done_progress(&params));

    let params = init_params(json!({
        "capabilities": {"window": {"workDoneProgress": true}}
    }));
    assert!(supports_work_done_progress(&params));

    let params = init_params(json!({
        "capabilities": {"window": {"workDoneProgress": false}}
    }));
    assert!(!supports_work_done_progress(&params));
}
