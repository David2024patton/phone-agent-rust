//! The subagent tools `Core` JNI exports and the per-run
//! registry for the subagent tool family (KG26 plus U6):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::settings_jni`: gather the arguments, call
//! pa-subagents (module 31-subagents, which owns the
//! behavior), and hand the result back as JSON. The logic
//! that lives here is only what this crate owns by
//! design: the mapping from 01-config settings into the
//! crate's `SubagentsConfig`, the shared child run
//! records over the app files folder, and the production
//! child door, an OpenAI chat completions call over HTTPS
//! built from the door keys the shell rides on the begin
//! (the forge token pattern: the keys live only in the
//! registry's memory for the run, never logged, never in
//! an action JSON or a trail line).
//!
//! Secret handling, stated once for the whole file: no
//! door key, prompt, reply, or catalog ever reaches a
//! diagnostic line or a pulse from this file. Diagnostics
//! carry only a tool name, an event name, a count, or a
//! child run id.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_subagents::{ChatDoor, DoorCall, DoorReply, RunStore, Runs, ToolContext};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The settings toggle for one subagent tool, by tool
/// name, or `None` when the name is not one of the four.
fn tool_toggle(settings: &Settings, name: &str) -> Option<bool> {
    match name {
        "task" => Some(settings.tool_task_enabled),
        "subagent_status" => Some(settings.tool_subagent_status_enabled),
        "subagent_wait" => Some(settings.tool_subagent_wait_enabled),
        "subagent_stop" => Some(settings.tool_subagent_stop_enabled),
        _ => None,
    }
}

/// Write one subagent tool toggle back onto the settings,
/// by tool name. Returns false when the name has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "task" => settings.tool_task_enabled = value,
        "subagent_status" => settings.tool_subagent_status_enabled = value,
        "subagent_wait" => settings.tool_subagent_wait_enabled = value,
        "subagent_stop" => settings.tool_subagent_stop_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the subagents crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn subagents_config(settings: &Settings) -> pa_subagents::SubagentsConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_subagents::TOOL_SPECS {
        if let Some(value) = tool_toggle(settings, spec.name) {
            enabled.insert(spec.name.to_owned(), value);
        }
    }
    pa_subagents::SubagentsConfig {
        master_enabled: settings.subagents_enabled,
        enabled,
        background_allowed: settings.subagent_background_allowed,
        action_tools_allowed: settings.subagent_action_tools_allowed,
        model_override_provider_id: settings.subagent_model_override_provider_id.clone(),
        model_override: settings.subagent_model_override.clone(),
        name_max_chars: settings.subagent_name_max_chars,
        output_max_chars: settings.subagent_output_max_chars,
        report_prompt_chars: settings.subagent_report_prompt_chars,
        report_output_chars: settings.subagent_report_output_chars,
        step_max_chars: settings.subagent_step_max_chars,
        steps_kept: settings.subagent_steps_kept,
        preview_max_chars: settings.subagent_preview_max_chars,
        finished_kept: settings.subagent_finished_kept,
        status_list_cap: settings.subagent_status_list_cap,
        wait_default_seconds: settings.subagent_wait_default_seconds,
        wait_max_seconds: settings.subagent_wait_max_seconds,
        background_parallelism: settings.subagent_background_parallelism,
        catalog_list_cap: settings.subagent_catalog_list_cap,
        system_read_only: pa_subagents::config::SYSTEM_READ_ONLY.to_string(),
        system_action: pa_subagents::config::SYSTEM_ACTION.to_string(),
        empty_reply_nudge: pa_subagents::config::EMPTY_REPLY_NUDGE.to_string(),
    }
}

// ----------------------------------------------------------------
// The shared child run records
// ----------------------------------------------------------------

/// The one runs manager for the whole process, built on
/// first use over the child records file in the app
/// files folder. Background delegates outlive the run
/// that spawned them, so their records cannot live
/// inside one run's registry.
static SHARED_RUNS: OnceLock<Arc<Runs>> = OnceLock::new();

/// The shared runs manager, or None when the app state
/// is not up yet (no files folder to keep records in).
pub(crate) fn shared_runs(settings: &Settings) -> Option<Arc<Runs>> {
    if let Some(runs) = SHARED_RUNS.get() {
        return Some(runs.clone());
    }
    let files_dir = state::with_state(|state| state.files_dir.clone())?;
    let path = files_dir.join(&settings.subagent_runs_file_name);
    let runs = Arc::new(Runs::new(
        Box::new(pa_subagents::FileStore::new(path)),
        subagents_config(settings),
        pa_subagents::runs::now_ms(),
    ));
    let _ = SHARED_RUNS.set(runs.clone());
    Some(runs)
}

// ----------------------------------------------------------------
// The production child door
// ----------------------------------------------------------------

/// The production `ChatDoor`: one OpenAI chat completions
/// call over HTTPS against the door the shell named on
/// the begin. The key rides only in the Authorization
/// header of the child's own calls.
pub(crate) struct HttpDoor {
    base_url: String,
    api_key: String,
    connect_timeout_ms: u64,
    read_timeout_ms: u64,
}

impl HttpDoor {
    /// Build a door from the begin's door keys. None when
    /// no base URL rode the begin (a local-only run).
    pub(crate) fn from_begin(
        settings: &Settings,
        base_url: Option<String>,
        api_key: Option<String>,
    ) -> Option<Arc<dyn ChatDoor>> {
        let base = base_url?.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return None;
        }
        Some(Arc::new(HttpDoor {
            base_url: base,
            api_key: api_key.unwrap_or_default(),
            connect_timeout_ms: settings.provider_connect_timeout_ms,
            read_timeout_ms: settings.provider_read_timeout_ms,
        }))
    }

    fn agent(&self) -> ureq::Agent {
        ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_millis(
                self.connect_timeout_ms.max(1),
            ))
            .timeout_read(std::time::Duration::from_millis(
                self.read_timeout_ms.max(1),
            ))
            .build()
    }

    fn get_json(&self, url: &str) -> Result<serde_json::Value, String> {
        let mut request = self.agent().get(url).set("Accept", "application/json");
        if !self.api_key.is_empty() {
            request = request.set("Authorization", &format!("Bearer {}", self.api_key));
        }
        let response = request
            .call()
            .map_err(|e| format!("the subagent door could not be reached: {e}"))?;
        let text = response
            .into_string()
            .map_err(|e| format!("the subagent door answer could not be read: {e}"))?;
        serde_json::from_str::<serde_json::Value>(&text)
            .map_err(|e| format!("the subagent door answered with unreadable JSON: {e}"))
    }
}

impl ChatDoor for HttpDoor {
    fn complete(
        &self,
        model: &str,
        messages: &[serde_json::Value],
        tools: &[serde_json::Value],
    ) -> Result<DoorReply, String> {
        let mut body = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": false,
        });
        if !tools.is_empty() {
            body["tools"] = serde_json::Value::Array(tools.to_vec());
            body["tool_choice"] = serde_json::json!("auto");
        }
        let url = format!("{}/chat/completions", self.base_url);
        let mut request = self
            .agent()
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if !self.api_key.is_empty() {
            request = request.set("Authorization", &format!("Bearer {}", self.api_key));
        }
        let response = request
            .send_string(&body.to_string())
            .map_err(|e| format!("the subagent door could not be reached: {e}"))?;
        let text = response
            .into_string()
            .map_err(|e| format!("the subagent door answer could not be read: {e}"))?;
        let json = serde_json::from_str::<serde_json::Value>(&text)
            .map_err(|e| format!("the subagent door answered with unreadable JSON: {e}"))?;
        parse_completion(&json)
    }

    fn catalog(&self) -> Result<Vec<String>, String> {
        let url = format!("{}/models", self.base_url);
        let json = self.get_json(&url)?;
        let ids = json
            .get("data")
            .and_then(|d| d.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row.get("id").and_then(|id| id.as_str()).map(str::to_owned))
                    .collect::<Vec<String>>()
            })
            .unwrap_or_default();
        Ok(ids)
    }
}

/// Parse one chat completions answer into a door reply:
/// the message text plus its tool calls, with call
/// arguments parsed from their JSON string form.
fn parse_completion(json: &serde_json::Value) -> Result<DoorReply, String> {
    let message = json
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|rows| rows.first())
        .and_then(|row| row.get("message"))
        .ok_or_else(|| "the subagent door answered with no message".to_string())?;
    let text = match message.get("content") {
        Some(serde_json::Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    let mut calls = Vec::new();
    if let Some(rows) = message.get("tool_calls").and_then(|t| t.as_array()) {
        for row in rows {
            let Some(function) = row.get("function") else {
                continue;
            };
            let name = function
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            let arguments = match function.get("arguments") {
                Some(serde_json::Value::String(s)) => serde_json::from_str::<serde_json::Value>(s)
                    .unwrap_or(serde_json::Value::String(s.clone())),
                Some(value) => value.clone(),
                None => serde_json::json!({}),
            };
            calls.push(DoorCall {
                id: row
                    .get("id")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .to_string(),
                name,
                arguments,
            });
        }
    }
    Ok(DoorReply { text, calls })
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The subagent registry installed on an agent run that
/// asked for this family: the four tools run through
/// pa-subagents over the shared records, the production
/// door, and the parent run's own registry as the inner
/// tools seam, so a child holds exactly the parent's
/// tools and classes and never more.
pub(crate) struct SubagentRegistry {
    ctx: ToolContext,
}

impl SubagentRegistry {
    /// Build the registry for one run.
    pub(crate) fn new(
        settings: &Settings,
        inner: Arc<dyn pa_subagents::InnerTools>,
        door: Option<Arc<dyn ChatDoor>>,
        parent_run_id: String,
        parent_model: String,
        parent_provider_id: String,
    ) -> Option<Self> {
        let runs = shared_runs(settings)?;
        let door_for_resolver = door.clone();
        Some(Self {
            ctx: ToolContext {
                config: subagents_config(settings),
                runs,
                door,
                inner,
                parent_run_id,
                parent_model,
                parent_provider_id,
                resolver: Arc::new(pa_subagents::ModelResolver::new(
                    move || match &door_for_resolver {
                        Some(door) => door.catalog(),
                        None => Err("this run has no provider door".to_string()),
                    },
                )),
            },
        })
    }
}

impl ToolRegistry for SubagentRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_subagents::is_subagent_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let outcome = pa_subagents::run_tool(name, arguments, &self.ctx);
        for line in &outcome.diag {
            state::diag_log(line);
        }
        state::diag_log(&format!("subagents: pulse event {}", outcome.event));
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_subagents::tool_definitions(&self.ctx.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_subagents::spec_for(name).map(|spec| ToolInfo {
            family: pa_subagents::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

/// The agent loop class for one spec class word, the
/// settings_jni mapper pattern: an unknown word falls
/// back to the safest class, read only.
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
// JNI exports
// ----------------------------------------------------------------

/// `nativeSubagentToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a JSON
/// string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSubagentToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.subagents_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_subagents::tool_definitions(&subagents_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSubagentSettingsJson()`: the subagent settings
/// sheet as one JSON object: the master switch, the
/// background and action switches, one row per tool with
/// its live toggle, and the U6 override provider id and
/// model, all from the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSubagentSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = subagents_config(&settings);
    let tools: Vec<serde_json::Value> = pa_subagents::TOOL_SPECS
        .iter()
        .map(|spec| {
            serde_json::json!({
                "name": spec.name,
                "title": spec.title,
                "description": spec.description,
                "class": spec.class,
                "enabled": config.enabled(spec.name),
            })
        })
        .collect();
    let json = serde_json::json!({
        "master_enabled": settings.subagents_enabled,
        "background_allowed": settings.subagent_background_allowed,
        "action_tools_allowed": settings.subagent_action_tools_allowed,
        "tools": tools,
        "model_override_provider_id": settings.subagent_model_override_provider_id,
        "model_override": settings.subagent_model_override,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveSubagentSettings(String json)`: apply one
/// subagent settings object (the
/// `nativeSubagentSettingsJson` shape) to the current
/// settings and persist them. Only the recognized fields
/// are touched. An unknown tool name or bad JSON returns
/// false with a diag line and changes nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveSubagentSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("subagents: settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    let mut background: Option<bool> = None;
    let mut action: Option<bool> = None;
    for (key, slot) in [
        ("master_enabled", &mut master),
        ("background_allowed", &mut background),
        ("action_tools_allowed", &mut action),
    ] {
        if let Some(value) = parsed.get(key) {
            match value.as_bool() {
                Some(flag) => *slot = Some(flag),
                None => {
                    state::diag_log(&format!(
                        "subagents: settings save refused, {key} was not a bool"
                    ));
                    return JNI_FALSE;
                }
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("subagents: settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "subagents: settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_subagents::spec_for(name).is_none()
                || tool_toggle(&state::settings_or_default(), name).is_none()
            {
                state::diag_log("subagents: settings save refused, an unknown tool name was named");
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let mut override_provider: Option<String> = None;
    let mut override_model: Option<String> = None;
    for (key, slot) in [
        ("model_override_provider_id", &mut override_provider),
        ("model_override", &mut override_model),
    ] {
        if let Some(value) = parsed.get(key) {
            match value.as_str() {
                Some(word) => *slot = Some(word.to_owned()),
                None => {
                    state::diag_log(&format!(
                        "subagents: settings save refused, {key} was not a string"
                    ));
                    return JNI_FALSE;
                }
            }
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.subagents_enabled = flag;
        }
        if let Some(flag) = background {
            state.settings.subagent_background_allowed = flag;
        }
        if let Some(flag) = action {
            state.settings.subagent_action_tools_allowed = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(word) = override_provider {
            state.settings.subagent_model_override_provider_id = word;
        }
        if let Some(word) = override_model {
            state.settings.subagent_model_override = word;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("subagents: settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log("subagents: settings save failed, the settings could not be written");
            JNI_FALSE
        }
    }
}

/// `nativeSubagentRunsJson()`: every child run record in
/// the store, newest first, as one JSON object. The
/// shell's Tools surface and the proof harnesses read the
/// child records through this one door. Records carry
/// prompts and outputs by design (they are the run
/// record); this export is on-device only, like the run
/// store's own reads.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSubagentRunsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    // Build the shared manager first (its load applies
    // the interrupted sweep), then read every parent's
    // records through a fresh file store handle over the
    // same path.
    let _ = shared_runs(&settings);
    let records =
        state::with_state(|state| state.files_dir.join(&settings.subagent_runs_file_name))
            .map(|path| pa_subagents::FileStore::new(path).load())
            .unwrap_or_default();
    let mut rows: Vec<serde_json::Value> = records
        .iter()
        .filter_map(|record| serde_json::to_value(record).ok())
        .collect();
    rows.reverse();
    let json = serde_json::json!({ "runs": rows }).to_string();
    string_to_jstring(&mut env, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_mapping_reads_the_named_settings() {
        let settings = Settings::default();
        let config = subagents_config(&settings);
        assert!(config.master_enabled);
        assert!(config.enabled("task"));
        assert!(!config.background_allowed);
        assert!(!config.action_tools_allowed);
        assert_eq!(config.name_max_chars, 40);
        assert_eq!(config.output_max_chars, 32_000);
        assert_eq!(config.wait_max_seconds, 30);
    }

    #[test]
    fn completion_parsing_reads_text_and_calls() {
        let json = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "looking",
                    "tool_calls": [{
                        "id": "c1",
                        "type": "function",
                        "function": { "name": "read_file", "arguments": "{\"path\":\"a.txt\"}" }
                    }]
                }
            }]
        });
        let reply = parse_completion(&json).unwrap();
        assert_eq!(reply.text, "looking");
        assert_eq!(reply.calls.len(), 1);
        assert_eq!(reply.calls[0].name, "read_file");
        assert_eq!(reply.calls[0].arguments["path"], "a.txt");
    }

    #[test]
    fn completion_parsing_refuses_a_messageless_answer() {
        let json = serde_json::json!({ "choices": [] });
        assert!(parse_completion(&json).is_err());
    }

    #[test]
    fn toggles_round_trip_by_name() {
        let mut settings = Settings::default();
        assert!(set_tool_toggle(&mut settings, "task", false));
        assert_eq!(tool_toggle(&settings, "task"), Some(false));
        assert!(!set_tool_toggle(&mut settings, "nope", true));
        assert_eq!(tool_toggle(&settings, "nope"), None);
    }
}
