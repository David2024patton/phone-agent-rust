//! The settings search depth `Core` JNI export (0.36.96,
//! KG40): one thin wire that hands the Java settings
//! search the named 01-config values it runs on, as JSON.
//!
//! The behavior lives on the Java side in
//! `SettingsSearchIndex` and `SettingsAnchorLand`, beside
//! the settings surfaces they serve; this file only maps
//! the settings, the way `crate::download_jni` maps the
//! feed URL. No user content crosses this wire in either
//! direction: the reply carries four numbers and one
//! switch, never a query, a title, or a value from the
//! settings file.

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;

use crate::json_help::string_to_jstring;
use crate::state;

/// The settings search config as one JSON object, built
/// from the named settings so the Java side never carries
/// a literal for a value the settings file can change.
pub(crate) fn settings_search_config_json(settings: &Settings) -> String {
    serde_json::json!({
        "enabled": settings.settings_search_enabled,
        "highlight_ms": settings.settings_search_highlight_ms,
        "scroll_margin_dp": settings.settings_search_scroll_margin_dp,
        "highlight_alpha_percent": settings.settings_search_highlight_alpha_percent,
        "settle_attempts": settings.settings_search_settle_attempts,
    })
    .to_string()
}

/// `nativeSettingsSearchConfigJson()`: the settings
/// search config (the KG40 deep index switch and the
/// landing's highlight duration, scroll margin, tint
/// strength, and settle attempts), from the current
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSettingsSearchConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &settings_search_config_json(&settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_json_carries_the_named_settings() {
        let settings = Settings::default();
        let parsed: serde_json::Value =
            serde_json::from_str(&settings_search_config_json(&settings))
                .expect("config json parses");
        assert_eq!(parsed["enabled"], serde_json::Value::Bool(true));
        assert_eq!(parsed["highlight_ms"], 2600);
        assert_eq!(parsed["scroll_margin_dp"], 72);
        assert_eq!(parsed["highlight_alpha_percent"], 55);
        assert_eq!(parsed["settle_attempts"], 8);
    }

    #[test]
    fn config_json_follows_the_settings_file() {
        let mut settings = Settings::default();
        settings.settings_search_enabled = false;
        settings.settings_search_highlight_ms = 1200;
        let parsed: serde_json::Value =
            serde_json::from_str(&settings_search_config_json(&settings))
                .expect("config json parses");
        assert_eq!(parsed["enabled"], serde_json::Value::Bool(false));
        assert_eq!(parsed["highlight_ms"], 1200);
    }
}
