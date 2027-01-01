//! The workspace `Core` JNI exports: the native
//! workspace methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::perception_jni`: gather the arguments, call
//! pa-tools-workspace (module 25-tools-workspace, which
//! owns the behavior), and hand the result back as JSON.
//! The logic that lives here is only what this crate owns
//! by design: the mapping from 01-config settings into
//! the crate's `WorkspaceConfig`, the workspace root
//! under the app files dir, and the per-run tool registry
//! the agent loop installs.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a pulse,
//! or any string built for logging. Diagnostics here carry
//! only a tool name, a status word, or a plain-words
//! sentence with no values from a call in it.

use std::collections::HashMap;
use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// `nativeRequestRunCancel()`: set the workspace run stop
/// latch (KG17). The shell's stop path calls this beside
/// the provider cancel, so a stop that lands while a
/// workspace tool step (above all a Bash command) is
/// running cuts that step mid run: the Bash poll loop
/// sees the latch on its next poll and kills the
/// command's process group. The latch is cleared at the
/// next agent begin and when a tool step consumes it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRequestRunCancel(
    _env: JNIEnv,
    _class: JClass,
) {
    pa_tools_workspace::request_run_cancel();
    state::diag_log("run cancel requested: workspace tool steps will stop at the next poll");
}

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// The settings toggle for one workspace tool, by tool
/// name. A name with no switch reads as off.
fn tool_toggle(settings: &Settings, name: &str) -> bool {
    match name {
        "Glob" => settings.tool_workspace_glob_enabled,
        "Read" => settings.tool_workspace_read_enabled,
        "Write" => settings.tool_workspace_write_enabled,
        "Edit" => settings.tool_workspace_edit_enabled,
        "Bash" => settings.tool_workspace_bash_enabled,
        "MakePdf" => settings.tool_workspace_make_pdf_enabled,
        "NoteWrite" => settings.tool_workspace_note_write_enabled,
        "NoteRead" => settings.tool_workspace_note_read_enabled,
        "NoteList" => settings.tool_workspace_note_list_enabled,
        "NoteSearch" => settings.tool_workspace_note_search_enabled,
        "MultiEdit" => settings.tool_workspace_multi_edit_enabled,
        "ApplyPatch" => settings.tool_workspace_apply_patch_enabled,
        "FileHistory" => settings.tool_workspace_file_history_enabled,
        "FileRestore" => settings.tool_workspace_file_restore_enabled,
        _ => false,
    }
}

/// Write one workspace tool toggle back onto the
/// settings, by tool name. Returns false when the name
/// has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "Glob" => settings.tool_workspace_glob_enabled = value,
        "Read" => settings.tool_workspace_read_enabled = value,
        "Write" => settings.tool_workspace_write_enabled = value,
        "Edit" => settings.tool_workspace_edit_enabled = value,
        "Bash" => settings.tool_workspace_bash_enabled = value,
        "MakePdf" => settings.tool_workspace_make_pdf_enabled = value,
        "NoteWrite" => settings.tool_workspace_note_write_enabled = value,
        "NoteRead" => settings.tool_workspace_note_read_enabled = value,
        "NoteList" => settings.tool_workspace_note_list_enabled = value,
        "NoteSearch" => settings.tool_workspace_note_search_enabled = value,
        "MultiEdit" => settings.tool_workspace_multi_edit_enabled = value,
        "ApplyPatch" => settings.tool_workspace_apply_patch_enabled = value,
        "FileHistory" => settings.tool_workspace_file_history_enabled = value,
        "FileRestore" => settings.tool_workspace_file_restore_enabled = value,
        _ => return false,
    }
    true
}

/// The workspace root: the `workspace` folder under the
/// app files dir, or a plain relative `workspace` path
/// when setup has not run yet.
pub(crate) fn workspace_root() -> PathBuf {
    state::with_state(|state| state.files_dir.join("workspace"))
        .unwrap_or_else(|| PathBuf::from("workspace"))
}

/// Map the current settings into the workspace crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn workspace_config(settings: &Settings) -> pa_tools_workspace::WorkspaceConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_workspace::TOOL_SPECS {
        enabled.insert(spec.name.to_owned(), tool_toggle(settings, spec.name));
    }
    pa_tools_workspace::WorkspaceConfig {
        master_enabled: settings.tools_workspace_enabled,
        enabled,
        root: workspace_root(),
        read_max_bytes: settings.workspace_read_max_bytes,
        write_max_bytes: settings.workspace_write_max_bytes,
        glob_max_results: settings.workspace_glob_max_results,
        bash_notice_ms: settings.workspace_bash_notice_ms,
        bash_poll_ms: settings.workspace_bash_poll_ms,
        bash_max_output_bytes: settings.workspace_bash_max_output_bytes,
        shell_path: settings.workspace_shell_path.clone(),
        snapshot_max_entries: settings.workspace_snapshot_max_entries,
        snapshot_names_cap: settings.workspace_snapshot_names_cap,
        pdf_page_size: settings.documents_write_page_size.clone(),
        pdf_margin_points: settings.documents_write_margin_points,
        pdf_base_font_points: settings.documents_write_base_font_points,
        skill_folders: crate::skills_jni::skill_folders_for_shell(),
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
        // Part B: Bash runs inside the provisioned
        // environment when it can execute.
        linux_env: Some(crate::linux_env_jni::linux_env_config(settings)),
        notes_enabled: settings.workspace_notes_enabled,
        notes_dir: settings.workspace_notes_dir.clone(),
        notes_core_file: settings.workspace_notes_core_file.clone(),
        notes_topics_dir: settings.workspace_notes_topics_dir.clone(),
        notes_core_max_chars: settings.workspace_notes_core_max_chars,
        notes_topic_max_chars: settings.workspace_notes_topic_max_chars,
        notes_core_max_lines: settings.workspace_notes_core_max_lines,
        notes_search_max_results: settings.workspace_notes_search_max_results,
        history_enabled: settings.workspace_history_enabled,
        history_dir: settings.workspace_history_dir.clone(),
        history_subdir: settings.workspace_history_subdir.clone(),
        history_max_bytes: settings.workspace_history_max_bytes,
        history_list_max: settings.workspace_history_list_max,
        patch_search_window: settings.workspace_patch_search_window,
    }
}

/// The agent loop class for one spec class word. Copied
/// from `crate::tools_jni` (the house pattern for this
/// tiny mapper): an unknown word (a spec table newer than
/// this wiring) falls back to the safest class, read only.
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

/// The workspace registry installed on an agent run that
/// asked for this family: names the workspace crate owns
/// run through its runners, and every other name falls
/// through to the empty registry's answer. The tier book
/// is held beside the config, the same book the agent
/// session's fence decides with, in the shape of the
/// neighboring family registries. The tools themselves
/// are pure std tools and need no host seam.
pub struct WorkspaceRegistry {
    config: pa_tools_workspace::WorkspaceConfig,
    tiers: TierBook,
    /// The workspace tool gate (U13) for this run, with
    /// the settings it reads its messages from. None
    /// means no gate was attached; an attached inactive
    /// gate decides Allow for every call.
    gate: Option<(pa_workspace_config::ToolGate, Settings)>,
}

impl WorkspaceRegistry {
    /// Build the registry from a mapped config and the
    /// approvals stores' current tier book.
    pub(crate) fn new(config: pa_tools_workspace::WorkspaceConfig, tiers: TierBook) -> Self {
        Self {
            config,
            tiers,
            gate: None,
        }
    }

    /// Attach the workspace tool gate (U13) to this
    /// registry: workspace tool calls are route checked
    /// against it before they run.
    pub(crate) fn with_gate(
        mut self,
        gate: pa_workspace_config::ToolGate,
        settings: &Settings,
    ) -> Self {
        self.gate = Some((gate, settings.clone()));
        self
    }
}

impl ToolRegistry for WorkspaceRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_workspace::is_workspace_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        // The tier book rides with the registry for the
        // session fence shape; the workspace runners
        // themselves decide from the config alone.
        let _ = &self.tiers;
        // U13 route enforcement: the workspace gate is
        // checked before the runner, the same check the
        // begin scrub applied at availability time, so a
        // call that arrives anyway (a resumed ledger, a
        // direct call) is refused here. The gate only
        // adds refusals; the approvals ladder and the
        // BLOCKED floor are decided elsewhere and are
        // never lifted by anything in this check.
        if let Some((gate, gate_settings)) = &self.gate {
            if let Some(spec) = pa_tools_workspace::spec_for(name) {
                let is_read_only = spec.class == "read_only";
                let is_file_tool = name != "Bash";
                if let pa_workspace_config::RouteDecision::Refuse(text) = gate.route_decision(
                    pa_tools_workspace::TOOL_FAMILY,
                    is_read_only,
                    is_file_tool,
                    gate_settings,
                ) {
                    state::diag_log(&format!(
                        "{}: family={} tool={}",
                        pa_workspace_config::EVENT_GATING_REFUSED,
                        pa_tools_workspace::TOOL_FAMILY,
                        name
                    ));
                    return ToolOutcome::error(text).with_proof("refused");
                }
            }
        }
        let outcome = pa_tools_workspace::run_tool(name, arguments, &self.config);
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
        pa_tools_workspace::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_workspace::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_workspace::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeWorkspaceToolsJson()`: the toggle-filtered
/// tool definitions array from the current settings, as
/// a JSON string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWorkspaceToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_workspace_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_workspace::tool_definitions(&workspace_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeWorkspaceSettingsJson()`: the workspace
/// settings sheet as one JSON object: the master switch,
/// one row per tool in spec table order with its live
/// toggle, and the read, write, glob, and bash caps plus
/// the shell path, all from the current settings. A row's
/// description is the spec's one line toggle sheet line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWorkspaceSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = workspace_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_workspace::TOOL_SPECS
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
        "master_enabled": settings.tools_workspace_enabled,
        "tools": tools,
        "read_max_bytes": settings.workspace_read_max_bytes,
        "write_max_bytes": settings.workspace_write_max_bytes,
        "glob_max_results": settings.workspace_glob_max_results,
        "bash_notice_ms": settings.workspace_bash_notice_ms,
        "bash_max_output_bytes": settings.workspace_bash_max_output_bytes,
        "shell_path": settings.workspace_shell_path,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeWorkspaceSnapshotJson()`: the workspace
/// snapshot as one JSON object: whether the workspace
/// folder exists, the file count and total bytes from
/// the bounded walk, the capped top-level names, and
/// the one-line plain-words statement of the snapshot.
/// The shell states the line before a run so the model
/// does not spend a run rediscovering the workspace.
/// The names and the line are data for the shell in
/// this returned JSON only; no name or path reaches a
/// diagnostic here.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWorkspaceSnapshotJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = workspace_config(&settings);
    let snap = pa_tools_workspace::snapshot(
        &workspace_root(),
        config.snapshot_max_entries,
        config.snapshot_names_cap,
    );
    let json = serde_json::json!({
        "exists": snap.exists,
        "file_count": snap.file_count,
        "total_bytes": snap.total_bytes,
        "names": snap.top_names,
        "line": pa_tools_workspace::snapshot_line(&snap),
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Read one optional cap field out of a workspace
/// settings save object. `Err(())` when the field is
/// present but is not an integer in the given range.
fn save_cap(parsed: &serde_json::Value, key: &str, min: u64, max: u64) -> Result<Option<u64>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => match value.as_u64() {
            Some(cap) if cap >= min && cap <= max => Ok(Some(cap)),
            _ => Err(()),
        },
    }
}

/// `nativeSaveWorkspaceSettings(String json)`: apply one
/// workspace settings object (the
/// `nativeWorkspaceSettingsJson` shape) to the current
/// settings and persist them. Only the recognized fields
/// are touched: the master switch, the per-tool toggles
/// by name, the read, write, glob, and bash caps, and the
/// shell path. Everything is validated before the
/// settings are touched, so an unknown tool name, a bad
/// cap, a bad shell path, or bad JSON returns false with
/// a diag line and changes nothing; a successful save
/// writes `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveWorkspaceSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("workspace: workspace settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    // Validate everything before touching the settings, so
    // a refused save changes nothing.
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "workspace: workspace settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("workspace: workspace settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "workspace: workspace settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_workspace::spec_for(name).is_none() {
                state::diag_log(
                    "workspace: workspace settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let read_max_bytes = match save_cap(&parsed, "read_max_bytes", 1024, 16_777_216) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "workspace: workspace settings save refused, read_max_bytes was not an integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("read_max_bytes").is_some() && read_max_bytes.is_none() {
        state::diag_log(
            "workspace: workspace settings save refused, read_max_bytes was out of range",
        );
        return JNI_FALSE;
    }
    let write_max_bytes = match save_cap(&parsed, "write_max_bytes", 1024, 16_777_216) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "workspace: workspace settings save refused, write_max_bytes was not an integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("write_max_bytes").is_some() && write_max_bytes.is_none() {
        state::diag_log(
            "workspace: workspace settings save refused, write_max_bytes was out of range",
        );
        return JNI_FALSE;
    }
    let glob_max_results = match save_cap(&parsed, "glob_max_results", 1, 5000) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "workspace: workspace settings save refused, glob_max_results was not an integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("glob_max_results").is_some() && glob_max_results.is_none() {
        state::diag_log(
            "workspace: workspace settings save refused, glob_max_results was out of range",
        );
        return JNI_FALSE;
    }
    let bash_notice_ms = match save_cap(&parsed, "bash_notice_ms", 250, 600_000) {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "workspace: workspace settings save refused, bash_notice_ms was not an integer in range",
            );
            return JNI_FALSE;
        }
    };
    let bash_max_output_bytes = match save_cap(&parsed, "bash_max_output_bytes", 1024, 1_048_576) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                    "workspace: workspace settings save refused, bash_max_output_bytes was not an integer in range",
                );
            return JNI_FALSE;
        }
    };
    if parsed.get("bash_max_output_bytes").is_some() && bash_max_output_bytes.is_none() {
        state::diag_log(
            "workspace: workspace settings save refused, bash_max_output_bytes was out of range",
        );
        return JNI_FALSE;
    }
    let mut shell_path: Option<String> = None;
    if let Some(value) = parsed.get("shell_path") {
        match value.as_str() {
            Some(path) if !path.is_empty() => shell_path = Some(path.to_owned()),
            _ => {
                state::diag_log(
                    "workspace: workspace settings save refused, shell_path was not a non-empty string",
                );
                return JNI_FALSE;
            }
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_workspace_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(value) = read_max_bytes {
            state.settings.workspace_read_max_bytes = value;
        }
        if let Some(value) = write_max_bytes {
            state.settings.workspace_write_max_bytes = value;
        }
        if let Some(value) = glob_max_results {
            state.settings.workspace_glob_max_results = value;
        }
        if let Some(value) = bash_notice_ms {
            state.settings.workspace_bash_notice_ms = value;
        }
        if let Some(value) = bash_max_output_bytes {
            state.settings.workspace_bash_max_output_bytes = value;
        }
        if let Some(path) = shell_path {
            state.settings.workspace_shell_path = path;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("workspace: workspace settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "workspace: workspace settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}
