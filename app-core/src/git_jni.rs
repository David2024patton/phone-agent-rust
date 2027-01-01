//! The git tools `Core` JNI exports and the per-run
//! registry for the local git tools family (KG22): the
//! native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::workspace_jni`: gather the arguments, call
//! pa-tools-git (module 30-tools-git, which owns the
//! behavior), and hand the result back as JSON. The
//! logic that lives here is only what this crate owns
//! by design: the mapping from 01-config settings into
//! the crate's `GitConfig`, and the per-run tool
//! registry the agent loop installs. The registry rides
//! the workspace road: its root is the workspace root,
//! its shell is the workspace shell path, and its git
//! and gh config exports are the provisioned toolchain
//! paths (NG29), exactly as the workspace registry's
//! Bash receives them.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a
//! pulse, or any string built for logging. Diagnostics
//! here carry only a tool name, a status word, or a
//! plain-words sentence with no values from a call in
//! it.

use std::collections::HashMap;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;

use crate::json_help::string_to_jstring;
use crate::state;

/// The settings toggle for one git tool, by tool name.
/// A name with no switch reads as off.
fn tool_toggle(settings: &Settings, name: &str) -> bool {
    match name {
        "git_status" => settings.tool_git_status_enabled,
        "git_diff" => settings.tool_git_diff_enabled,
        "git_commit" => settings.tool_git_commit_enabled,
        "git_log" => settings.tool_git_log_enabled,
        "git_show" => settings.tool_git_show_enabled,
        "git_branch" => settings.tool_git_branch_enabled,
        "git_branch_manage" => settings.tool_git_branch_manage_enabled,
        "git_checkout" => settings.tool_git_checkout_enabled,
        "git_push" => settings.tool_git_push_enabled,
        "git_pull" => settings.tool_git_pull_enabled,
        _ => false,
    }
}

/// Map the current settings into the git crate's own
/// config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn git_config(settings: &Settings) -> pa_tools_git::GitConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_git::TOOL_SPECS {
        enabled.insert(spec.name.to_owned(), tool_toggle(settings, spec.name));
    }
    pa_tools_git::GitConfig {
        master_enabled: settings.tools_git_enabled,
        enabled,
        root: crate::workspace_jni::workspace_root(),
        shell_path: settings.workspace_shell_path.clone(),
        timeout_ms: settings.git_command_timeout_ms,
        check_timeout_ms: settings.git_check_timeout_ms,
        max_output_chars: settings.git_max_output_chars as usize,
        log_default_limit: settings.git_log_default_limit,
        log_max_limit: settings.git_log_max_limit,
        lock_max_retries: settings.git_lock_max_retries,
        lock_retry_base_ms: settings.git_lock_retry_base_ms,
        identity_name: settings.git_identity_name.clone(),
        identity_email: settings.git_identity_email.clone(),
        git_config_global: {
            let config = crate::github_provision_jni::provision_config(settings);
            let prefix = crate::github_provision_jni::toolchain_prefix(settings);
            Some(pa_github_provision::paths(&prefix, &config).gitconfig_file)
        },
        gh_config_dir: {
            let config = crate::github_provision_jni::provision_config(settings);
            let prefix = crate::github_provision_jni::toolchain_prefix(settings);
            pa_github_provision::paths(&prefix, &config)
                .gh_hosts_file
                .parent()
                .map(|parent| parent.to_path_buf())
        },
        // Part B: git commands run inside the
        // provisioned environment when it can execute.
        linux_env: Some(crate::linux_env_jni::linux_env_config(settings)),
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

/// The git registry installed on an agent run that
/// asked for this family: names the git crate owns run
/// through its runners, and every other name falls
/// through to the empty registry's answer. The tier
/// book is held beside the config, the same book the
/// agent session's fence decides with, in the shape of
/// the neighboring family registries.
pub struct GitRegistry {
    config: pa_tools_git::GitConfig,
    tiers: TierBook,
}

impl GitRegistry {
    /// Build the registry from a mapped config and the
    /// approvals stores' current tier book.
    pub(crate) fn new(config: pa_tools_git::GitConfig, tiers: TierBook) -> Self {
        Self { config, tiers }
    }
}

impl ToolRegistry for GitRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_git::is_git_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        // The tier book rides with the registry for the
        // session fence shape; the git runners themselves
        // decide from the config alone.
        let _ = &self.tiers;
        let outcome = pa_tools_git::run_tool(name, arguments, &self.config);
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
        pa_tools_git::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_git::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_git::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeGitToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a
/// JSON string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_git_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_git::tool_definitions(&git_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeGitSettingsJson()`: the git settings sheet as
/// one JSON object: the master switch, one row per tool
/// in spec table order with its live toggle, and the
/// family's caps and identity, all from the current
/// settings. A row's description is the spec's one line
/// toggle sheet line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = git_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_git::TOOL_SPECS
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
        "master_enabled": settings.tools_git_enabled,
        "tools": tools,
        "command_timeout_ms": settings.git_command_timeout_ms,
        "max_output_chars": settings.git_max_output_chars,
        "log_default_limit": settings.git_log_default_limit,
        "log_max_limit": settings.git_log_max_limit,
        "identity_name": settings.git_identity_name,
        "identity_email": settings.git_identity_email,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Write one git tool toggle back onto the settings, by
/// tool name. Returns false when the name has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "git_status" => settings.tool_git_status_enabled = value,
        "git_diff" => settings.tool_git_diff_enabled = value,
        "git_commit" => settings.tool_git_commit_enabled = value,
        "git_log" => settings.tool_git_log_enabled = value,
        "git_show" => settings.tool_git_show_enabled = value,
        "git_branch" => settings.tool_git_branch_enabled = value,
        "git_branch_manage" => settings.tool_git_branch_manage_enabled = value,
        "git_checkout" => settings.tool_git_checkout_enabled = value,
        "git_push" => settings.tool_git_push_enabled = value,
        "git_pull" => settings.tool_git_pull_enabled = value,
        _ => return false,
    }
    true
}

/// `nativeSaveGitSettings(String json)`: apply one git
/// settings object (the `nativeGitSettingsJson` shape's
/// master switch and per-tool toggles) to the current
/// settings and persist them. Everything is validated
/// before the settings are touched, so an unknown tool
/// name or bad JSON returns false with a diag line and
/// changes nothing; a successful save writes
/// `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveGitSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jni::sys::jboolean {
    use jni::sys::{JNI_FALSE, JNI_TRUE};
    let text = crate::json_help::jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("git_tools: git settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "git_tools: git settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("git_tools: git settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "git_tools: git settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_git::spec_for(name).is_none() {
                state::diag_log(
                    "git_tools: git settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_git_enabled = flag;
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
            state::diag_log("git_tools: git settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "git_tools: git settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}
