#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! Workspace environment loading: settings win over env JSON and dotenv.

use std::path::PathBuf;

use restclient_lsp::{load_workspace_environment, settings_from_value, Settings};
use serde_json::json;

fn workspace(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("restclient-lsp-{name}-{}", std::process::id()));
    if path.exists() {
        std::fs::remove_dir_all(&path).expect("remove stale test workspace");
    }
    std::fs::create_dir_all(path.join(".zed")).expect("create test workspace");
    path
}

#[test]
fn workspace_files_merge_beneath_settings_and_feed_dotenv() {
    let root = workspace("env-merge");
    std::fs::write(
        root.join(".zed/restclient.env.json"),
        r#"{"dev":{"host":"http://from-file","only-file":"yes"},"$shared":{"version":"v2"}}"#,
    )
    .expect("write env json");
    std::fs::write(
        root.join(".env"),
        "FROM_DOTENV=dotenv-value\nTOKEN=\"secret-value\"\n",
    )
    .expect("write dotenv");

    let settings = settings_from_value(&json!({
        "environments": {
            "dev": {"host": "http://from-settings"},
            "$shared": {"version": "v1"}
        },
        "activeEnvironment": "dev"
    }))
    .expect("valid settings");

    let loaded = load_workspace_environment(Some(&root), &settings);
    assert_eq!(
        loaded.environments.lookup("host"),
        Some("http://from-settings")
    );
    assert_eq!(loaded.environments.lookup("only-file"), Some("yes"));
    assert_eq!(loaded.environments.shared().get("version"), Some("v1"));
    assert_eq!(loaded.dotenv["FROM_DOTENV"], "dotenv-value");
    assert_eq!(
        loaded.environments.shared().get("FROM_DOTENV"),
        Some("dotenv-value")
    );

    std::fs::remove_dir_all(&root).expect("clean test workspace");
}

#[test]
fn missing_workspace_files_yield_settings_only() {
    let root = workspace("empty");
    let settings = settings_from_value(&json!({
        "environments": {"dev": {"host": "localhost"}},
        "activeEnvironment": "dev"
    }))
    .expect("valid settings");

    let loaded = load_workspace_environment(Some(&root), &settings);
    assert_eq!(loaded.environments.lookup("host"), Some("localhost"));
    assert!(loaded.dotenv.is_empty());

    let defaults = load_workspace_environment(None, &Settings::default());
    assert!(defaults.dotenv.is_empty());
    assert_eq!(defaults.environments.active(), None);

    std::fs::remove_dir_all(&root).expect("clean test workspace");
}
