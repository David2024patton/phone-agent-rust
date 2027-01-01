//! The shell tools `Core` JNI exports and the per-run
//! registry for the shell tools family remainder
//! (KG22): the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::workspace_jni`: gather the arguments, call
//! pa-tools-shell (module 31-tools-shell, which owns
//! the behavior), and hand the result back as JSON.
//! The logic that lives here is only what this crate
//! owns by design: the mapping from 01-config settings
//! into the crate's `ShellToolsConfig`, and the per-run
//! tool registry the agent loop installs. The registry
//! rides the workspace road: its root is the workspace
//! root and its shell is the workspace shell path.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a
//! pulse, or any string built for logging. Diagnostics
//! here carry only a tool name, a status word, or a
//! plain-words sentence with no values from a call in
//! it. The package backend command templates come from
//! the user's own settings file and are never logged.

use std::collections::HashMap;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;

use crate::json_help::string_to_jstring;
use crate::state;

/// The settings toggle for one shell tool, by tool
/// name. A name with no switch reads as off.
fn tool_toggle(settings: &Settings, name: &str) -> bool {
    match name {
        "shell_background" => settings.tool_shell_background_enabled,
        "bg_list" => settings.tool_bg_list_enabled,
        "bg_kill" => settings.tool_bg_kill_enabled,
        "pkg_install" => settings.tool_pkg_install_enabled,
        "pkg_search" => settings.tool_pkg_search_enabled,
        "pkg_list" => settings.tool_pkg_list_enabled,
        "read_logcat" => settings.tool_read_logcat_enabled,
        "device_owner_shell" => settings.tool_device_owner_shell_enabled,
        "android_sdk_install" => settings.tool_android_sdk_install_enabled,
        "env_status" => settings.tool_env_status_enabled,
        "doctor" => settings.tool_doctor_enabled,
        _ => false,
    }
}

/// Map the current settings into the shell crate's own
/// config shape. The crate never reads 01-config
/// itself; this is the one place the two meet. The
/// current session is stamped by the agent begin path
/// when a registry is installed for a run; the settings
/// sheet mapping leaves it unset.
pub(crate) fn shell_tools_config(settings: &Settings) -> pa_tools_shell::ShellToolsConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_shell::TOOL_SPECS {
        enabled.insert(spec.name.to_owned(), tool_toggle(settings, spec.name));
    }
    pa_tools_shell::ShellToolsConfig {
        master_enabled: settings.tools_shell_enabled,
        enabled,
        root: crate::workspace_jni::workspace_root(),
        shell_path: settings.workspace_shell_path.clone(),
        bg_log_tail_chars: settings.shell_bg_log_tail_chars as usize,
        bg_command_preview_chars: settings.shell_bg_command_preview_chars as usize,
        bg_start_preview_chars: settings.shell_bg_start_preview_chars as usize,
        bg_kill_wait_ms: settings.shell_bg_kill_wait_ms,
        logcat_path: settings.shell_logcat_path.clone(),
        logcat_default_lines: settings.shell_logcat_default_lines,
        logcat_max_lines: settings.shell_logcat_max_lines,
        logcat_timeout_ms: settings.shell_logcat_timeout_ms,
        probe_timeout_ms: settings.shell_probe_timeout_ms,
        probe_max_output_chars: settings.shell_probe_max_output_chars as usize,
        pkg_install_command: settings.shell_pkg_install_command.clone(),
        pkg_search_command: settings.shell_pkg_search_command.clone(),
        pkg_list_command: settings.shell_pkg_list_command.clone(),
        pkg_timeout_ms: settings.shell_pkg_timeout_ms,
        pkg_max_output_chars: settings.shell_pkg_max_output_chars as usize,
        sdk_base_packages: settings
            .shell_sdk_base_packages
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect(),
        sdk_gradle_package: settings.shell_sdk_gradle_package.clone(),
        sdk_api_min: settings.shell_sdk_api_min,
        sdk_api_max: settings.shell_sdk_api_max,
        sdk_api_default: settings.shell_sdk_api_default,
        device_owner_route: settings.shell_device_owner_route.clone(),
        linux_env: Some(crate::linux_env_jni::linux_env_config(settings)),
        // Part B: tool installs report their progress
        // into the environment doors' progress cell,
        // so the run surface shows the same line the
        // doors poll.
        pkg_progress: Some(pa_tools_shell::PkgProgressSink::new(|status| {
            crate::linux_env_jni::note_tool_progress(status);
        })),
        ..pa_tools_shell::ShellToolsConfig::default()
    }
}

/// The agent loop class for one spec class word. Copied
/// from `crate::tools_jni` (the house pattern for this
/// tiny mapper): an unknown word falls back to the
/// safest class, read only.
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

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The shell tools registry installed on an agent run
/// that asked for this family: names the shell crate
/// owns run through its runners, and every other name
/// falls through to the empty registry's answer. The
/// tier book is held beside the config, the same book
/// the agent session's fence decides with, in the shape
/// of the neighboring family registries.
pub struct ShellToolsRegistry {
    config: pa_tools_shell::ShellToolsConfig,
    tiers: TierBook,
}

impl ShellToolsRegistry {
    /// Build the registry from a mapped config and the
    /// approvals stores' current tier book.
    pub(crate) fn new(config: pa_tools_shell::ShellToolsConfig, tiers: TierBook) -> Self {
        Self { config, tiers }
    }
}

impl ToolRegistry for ShellToolsRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_shell::is_shell_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        // The tier book rides with the registry for the
        // session fence shape; the shell runners
        // themselves decide from the config alone.
        let _ = &self.tiers;
        let outcome = pa_tools_shell::run_tool(name, arguments, &self.config);
        for notice in &outcome.notices {
            state::diag_log(notice);
        }
        // The in-run environment door (0.36.140): a
        // package tool that answered not-ready raises
        // the pending environment request, and the
        // conversation screen shows its install card.
        if outcome.text == pa_tools_shell::pkg::ENV_NOT_READY {
            crate::linux_env_jni::note_env_not_ready();
        }
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_tools_shell::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_shell::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_shell::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }

    /// The ask-detail hook (0.36.143): a pkg_install
    /// ask carries the install closure's lines from
    /// the family's preview; every other shell tool's
    /// card is the core's prompt alone. The preview's
    /// own diag line (counts only) goes to the log;
    /// the card lines themselves are the user's
    /// surface and are not logged here.
    fn ask_detail(&self, name: &str, arguments: &serde_json::Value) -> Vec<String> {
        if name != "pkg_install" {
            return Vec::new();
        }
        let names = pa_tools_shell::pkg_install::package_names(arguments);
        let reason = arguments
            .get("reason")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        match pa_tools_shell::pkg::linux_env_manager(&self.config) {
            Some(manager) => {
                let preview = manager.install_preview(&names);
                state::diag_log(&pa_linux_env::diag::preview_line(
                    preview.to_install.len(),
                    preview.download_bytes,
                ));
                pa_linux_env::preview_lines(&preview, reason)
            }
            None => pa_tools_shell::pkg_preview::install_ask_lines(&self.config, arguments),
        }
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeShellToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a
/// JSON string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeShellToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_shell_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_shell::tool_definitions(&shell_tools_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeShellSettingsJson()`: the shell tools
/// settings sheet as one JSON object: the master
/// switch, one row per tool in spec table order with
/// its live toggle, and the family's plain caps, all
/// from the current settings. The package backend
/// command templates are the user's own settings
/// values and are not echoed here.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeShellSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = shell_tools_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_shell::TOOL_SPECS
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
        "master_enabled": settings.tools_shell_enabled,
        "tools": tools,
        "bg_log_tail_chars": settings.shell_bg_log_tail_chars,
        "logcat_default_lines": settings.shell_logcat_default_lines,
        "logcat_max_lines": settings.shell_logcat_max_lines,
        "pkg_backend_configured": !settings.shell_pkg_install_command.is_empty(),
        "device_owner_route": settings.shell_device_owner_route,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Write one shell tool toggle back onto the settings,
/// by tool name. Returns false when the name has no
/// switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "shell_background" => settings.tool_shell_background_enabled = value,
        "bg_list" => settings.tool_bg_list_enabled = value,
        "bg_kill" => settings.tool_bg_kill_enabled = value,
        "pkg_install" => settings.tool_pkg_install_enabled = value,
        "pkg_search" => settings.tool_pkg_search_enabled = value,
        "pkg_list" => settings.tool_pkg_list_enabled = value,
        "read_logcat" => settings.tool_read_logcat_enabled = value,
        "device_owner_shell" => settings.tool_device_owner_shell_enabled = value,
        "android_sdk_install" => settings.tool_android_sdk_install_enabled = value,
        "env_status" => settings.tool_env_status_enabled = value,
        "doctor" => settings.tool_doctor_enabled = value,
        _ => return false,
    }
    true
}

/// `nativeSaveShellSettings(String json)`: apply one
/// shell settings object (the `nativeShellSettingsJson`
/// shape's master switch and per-tool toggles) to the
/// current settings and persist them. Everything is
/// validated before the settings are touched, so an
/// unknown tool name or bad JSON returns false with a
/// diag line and changes nothing; a successful save
/// writes `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveShellSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jni::sys::jboolean {
    use jni::sys::{JNI_FALSE, JNI_TRUE};
    let text = crate::json_help::jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("shell_tools: shell settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "shell_tools: shell settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("shell_tools: shell settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "shell_tools: shell settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_shell::spec_for(name).is_none() {
                state::diag_log(
                    "shell_tools: shell settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_shell_enabled = flag;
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
            state::diag_log("shell_tools: shell settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "shell_tools: shell settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}
