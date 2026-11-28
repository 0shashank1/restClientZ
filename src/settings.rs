//! Forward Zed settings to the native language server (D-070).
//!
//! Zed answers `workspace/configuration` by looking up the requested section
//! in the object returned from the extension hook. Our server requests the
//! `restclient` section, so bare `lsp.restclient-lsp.settings` objects are
//! wrapped under that key. Values are forwarded only — never logged or placed
//! in command arguments.

use zed_extension_api::{
    self as zed,
    serde_json::{Map, Value},
    settings::LspSettings,
};

use crate::resolve;

const SECTION: &str = "restclient";

/// Reads the raw settings JSON for our language server from Zed.
pub(crate) fn settings_value(worktree: &zed::Worktree) -> zed::Result<Option<Value>> {
    Ok(LspSettings::for_worktree(resolve::SERVER_NAME, worktree)?.settings)
}

fn unwrap_nested(value: &Value) -> &Value {
    value
        .get("lsp")
        .and_then(|lsp| lsp.get(resolve::SERVER_NAME))
        .and_then(|server| server.get("settings"))
        .unwrap_or(value)
}

/// Builds the object Zed uses to answer `workspace/configuration` requests.
///
/// Accepts a bare settings object, the nested `lsp.restclient-lsp.settings`
/// shape, an already wrapped `{ "restclient": ... }` object, or a one-element
/// array. Missing/invalid values produce an empty section, which the native
/// server interprets as defaults.
pub(crate) fn normalize_configuration(settings: Option<Value>) -> Value {
    let value = match settings {
        Some(Value::Array(items)) => items.first().cloned().unwrap_or(Value::Null),
        Some(value) => value,
        None => Value::Null,
    };
    let value = unwrap_nested(&value);
    if let Value::Object(map) = value {
        if map.contains_key(SECTION) {
            return value.clone();
        }
    }
    let mut root = Map::new();
    let section = match value {
        Value::Object(map) => Value::Object(map.clone()),
        _ => Value::Object(Map::new()),
    };
    root.insert(SECTION.into(), section);
    Value::Object(root)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn missing_settings_produce_an_empty_section() {
        assert_eq!(
            normalize_configuration(None),
            zed::serde_json::json!({ "restclient": {} })
        );
    }

    #[test]
    fn bare_settings_are_wrapped_under_restclient() {
        let settings = zed::serde_json::json!({ "timeoutMs": 5000, "presentation": "document" });
        assert_eq!(
            normalize_configuration(Some(settings)),
            zed::serde_json::json!({
                "restclient": { "timeoutMs": 5000, "presentation": "document" }
            })
        );
    }

    #[test]
    fn already_wrapped_settings_are_preserved() {
        let settings = zed::serde_json::json!({ "restclient": { "maxResponses": 3 } });
        assert_eq!(normalize_configuration(Some(settings.clone())), settings);
    }

    #[test]
    fn nested_settings_shape_is_unwrapped() {
        let settings = zed::serde_json::json!({
            "lsp": { "restclient-lsp": { "settings": { "historyEnabled": false } } }
        });
        assert_eq!(
            normalize_configuration(Some(settings)),
            zed::serde_json::json!({ "restclient": { "historyEnabled": false } })
        );
    }

    #[test]
    fn arrays_use_the_first_item_and_scalars_fall_back() {
        let settings = zed::serde_json::json!([{ "rememberCookies": true }, { "ignored": 1 }]);
        assert_eq!(
            normalize_configuration(Some(settings)),
            zed::serde_json::json!({ "restclient": { "rememberCookies": true } })
        );
        assert_eq!(
            normalize_configuration(Some(zed::serde_json::json!("secret-value"))),
            zed::serde_json::json!({ "restclient": {} })
        );
    }

    #[test]
    fn values_stay_in_the_settings_section_not_in_structure_keys() {
        let secret = "super-secret-token";
        let result = normalize_configuration(Some(zed::serde_json::json!({ "token": secret })));
        let root = result.as_object().expect("object");
        assert_eq!(root.keys().collect::<Vec<_>>(), vec![SECTION]);
        assert_eq!(root[SECTION]["token"], secret);
    }
}
