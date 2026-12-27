//! The transfer tools `Core` JNI exports and the per-run
//! registry for the file transfer tools family (KG23):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::settings_jni`: gather the arguments, call
//! pa-tools-transfer (module 30-tools-transfer, which
//! owns the behavior), and hand the result back as JSON.
//! The logic that lives here is only what this crate owns
//! by design: the mapping from 01-config settings into
//! the crate's `TransferConfig`, and the per-run tool
//! registry the agent loop installs. The registry rides
//! the workspace road: its root is the workspace root.
//!
//! Secret handling, stated once for the whole file: no
//! credential, host, path, or argument value ever reaches
//! a diagnostic line, a pulse, or any string built for
//! logging. Diagnostics here carry only a tool name, a
//! status word, or a plain-words sentence with no values
//! from a call in it. The settings JSON export omits the
//! share password and the sync profile entirely.

use std::collections::HashMap;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;

use crate::json_help::string_to_jstring;
use crate::state;

/// The settings toggle for one transfer tool, by tool name.
fn tool_toggle(settings: &Settings, name: &str) -> bool {
    match name {
        "transfer_sync_preview" => settings.tool_transfer_sync_preview_enabled,
        "transfer_sync_apply" => settings.tool_transfer_sync_apply_enabled,
        "transfer_share_start" => settings.tool_transfer_share_start_enabled,
        "transfer_share_status" => settings.tool_transfer_share_status_enabled,
        "transfer_share_stop" => settings.tool_transfer_share_stop_enabled,
        "remote_stat" => settings.tool_remote_stat_enabled,
        "remote_list" => settings.tool_remote_list_enabled,
        "remote_read" => settings.tool_remote_read_enabled,
        "remote_write" => settings.tool_remote_write_enabled,
        _ => false,
    }
}

/// Map the current settings into the transfer crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn transfer_config(settings: &Settings) -> pa_tools_transfer::TransferConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_transfer::TOOL_SPECS {
        enabled.insert(spec.name.to_owned(), tool_toggle(settings, spec.name));
    }
    pa_tools_transfer::TransferConfig {
        master_enabled: settings.tools_transfer_enabled,
        enabled,
        root: crate::workspace_jni::workspace_root(),
        max_file_bytes: settings.transfer_max_file_bytes,
        max_total_bytes: settings.transfer_max_total_bytes,
        max_entries: settings.transfer_max_entries as usize,
        max_depth: settings.transfer_max_depth as usize,
        share_port: settings.transfer_share_port as u16,
        share_username: settings.transfer_share_username.clone(),
        share_password: settings.transfer_share_password.clone(),
        share_read_only: settings.transfer_share_read_only,
        share_lan: settings.transfer_share_lan,
        share_max_clients: settings.transfer_share_max_clients as usize,
        connect_timeout_ms: settings.transfer_connect_timeout_ms,
        remote_read_max_bytes: settings.transfer_remote_read_max_bytes,
        sync_profile_json: settings.transfer_sync_profile_json.clone(),
        sftp_backend_ready: settings.transfer_sftp_backend_ready,
    }
}

fn class_from_word(word: &str) -> ToolClass {
    match word {
        "network_read" => ToolClass::NetworkRead,
        "draft_intent" => ToolClass::DraftIntent,
        "phone_read" => ToolClass::PhoneRead,
        "world_acting" => ToolClass::WorldActing,
        "sensitive" => ToolClass::Sensitive,
        _ => ToolClass::ReadOnly,
    }
}

/// The transfer registry installed on an agent run that
/// asked for this family.
pub struct TransferRegistry {
    config: pa_tools_transfer::TransferConfig,
    tiers: TierBook,
}

impl TransferRegistry {
    pub(crate) fn new(config: pa_tools_transfer::TransferConfig, tiers: TierBook) -> Self {
        Self { config, tiers }
    }
}

impl ToolRegistry for TransferRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_transfer::is_transfer_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let _ = &self.tiers;
        // Live settings win for credentials and profiles,
        // which the user may have saved after the run
        // began; toggles and caps ride the run config.
        let mut config = self.config.clone();
        let live = state::settings_or_default();
        config.share_username = live.transfer_share_username.clone();
        config.share_password = live.transfer_share_password.clone();
        config.sync_profile_json = live.transfer_sync_profile_json.clone();
        config.sftp_backend_ready = live.transfer_sftp_backend_ready;
        let outcome = pa_tools_transfer::run_tool(name, arguments, &config);
        for notice in &outcome.notices {
            state::diag_log(notice);
        }
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_tools_transfer::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_transfer::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_transfer::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

/// `nativeTransferToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a
/// JSON string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTransferToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_transfer_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_transfer::tool_definitions(&transfer_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeTransferSettingsJson()`: the transfer settings
/// sheet as one JSON object: the master switch, one row
/// per tool in spec table order with its live toggle,
/// and the family's caps. No credential or profile value
/// is ever included.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTransferSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = transfer_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_transfer::TOOL_SPECS
        .iter()
        .map(|spec| {
            serde_json::json!({
                "name": spec.name,
                "title": spec.title,
                "class": spec.class,
                "description": spec.line,
                "enabled": config.enabled(spec.name),
            })
        })
        .collect();
    let json = serde_json::json!({
        "master_enabled": settings.tools_transfer_enabled,
        "tools": tools,
        "max_file_bytes": settings.transfer_max_file_bytes,
        "max_total_bytes": settings.transfer_max_total_bytes,
        "max_entries": settings.transfer_max_entries,
        "share_port": settings.transfer_share_port,
        "share_read_only": settings.transfer_share_read_only,
        "share_lan": settings.transfer_share_lan,
        "share_configured": !settings.transfer_share_username.is_empty(),
        "profile_saved": !settings.transfer_sync_profile_json.is_empty(),
        "sftp_backend_ready": settings.transfer_sftp_backend_ready,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "transfer_sync_preview" => settings.tool_transfer_sync_preview_enabled = value,
        "transfer_sync_apply" => settings.tool_transfer_sync_apply_enabled = value,
        "transfer_share_start" => settings.tool_transfer_share_start_enabled = value,
        "transfer_share_status" => settings.tool_transfer_share_status_enabled = value,
        "transfer_share_stop" => settings.tool_transfer_share_stop_enabled = value,
        "remote_stat" => settings.tool_remote_stat_enabled = value,
        "remote_list" => settings.tool_remote_list_enabled = value,
        "remote_read" => settings.tool_remote_read_enabled = value,
        "remote_write" => settings.tool_remote_write_enabled = value,
        _ => return false,
    }
    true
}

/// `nativeSaveTransferSettings(String json)`: apply one
/// transfer settings object (the master switch and the
/// per-tool toggles) to the current settings and persist
/// them. Everything is validated before the settings are
/// touched, so an unknown tool name or bad JSON returns
/// false with a diag line and changes nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveTransferSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jni::sys::jboolean {
    use jni::sys::{JNI_FALSE, JNI_TRUE};
    let text = crate::json_help::jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log(
                "transfer_tools: transfer settings save refused, the JSON did not parse",
            );
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "transfer_tools: transfer settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log(
                "transfer_tools: transfer settings save refused, tools was not an array",
            );
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log("transfer_tools: transfer settings save refused, a tool row was missing its name or toggle");
                return JNI_FALSE;
            };
            if pa_tools_transfer::spec_for(name).is_none() {
                state::diag_log("transfer_tools: transfer settings save refused, an unknown tool name was named");
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_transfer_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("transfer_tools: transfer settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "transfer_tools: transfer settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}
