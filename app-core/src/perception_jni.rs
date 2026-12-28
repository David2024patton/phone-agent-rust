//! The perception `Core` JNI exports (Phase 8): the
//! native perception methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::tools_jni`: gather the arguments, call
//! pa-perception (module 09-perception, which owns the
//! behavior), and hand the result back as JSON. The logic
//! that lives here is only what this crate owns by design:
//! the `ScreenHost` bridge to the Java `ToolHost` the
//! shell registers (the same host slot the chat tools use,
//! reached through `state::tool_host()`), the mapping from
//! 01-config settings into the crate's `PerceptionConfig`,
//! and the per-run tool registry the agent loop installs.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a pulse,
//! or any string built for logging. Diagnostics here carry
//! only a tool name, a status word, or a plain-words
//! sentence with no values from a call in it.

use std::collections::HashMap;
use std::sync::Arc;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;
use pa_perception::{CaptureScope, HostApp, HostCapture, HostStatus, PerceptionConfig, ScreenHost};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::state::ToolHostRef;

/// The plain answer every phone-side perception call
/// gives while no Java tool host has registered. Worded
/// after the chat tools' no-host sentence in
/// `crate::tools_jni`.
const NO_HOST_TEXT: &str = "the phone side of perception is not available right now";

/// The plain sentence handed back when a snapshot string
/// cannot be read as a screen tree at all.
const UNREADABLE_SCREEN_TEXT: &str =
    "The screen could not be read, so there is no summary to show.";

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// The settings toggle for one perception tool, by tool
/// name, or `None` when the name is not one of the three
/// tools with a named switch in 01-config.
fn tool_toggle(settings: &Settings, name: &str) -> Option<bool> {
    match name {
        "current_app" => Some(settings.tool_current_app_enabled),
        "screen_summary" => Some(settings.tool_screen_summary_enabled),
        "screen_capture" => Some(settings.tool_screen_capture_enabled),
        _ => None,
    }
}

/// Write one perception tool toggle back onto the
/// settings, by tool name. Returns false when the name
/// has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "current_app" => settings.tool_current_app_enabled = value,
        "screen_summary" => settings.tool_screen_summary_enabled = value,
        "screen_capture" => settings.tool_screen_capture_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the perception crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn perception_config(settings: &Settings) -> PerceptionConfig {
    let mut toggles: HashMap<String, bool> = HashMap::new();
    for spec in pa_perception::TOOL_SPECS {
        if let Some(value) = tool_toggle(settings, spec.name) {
            toggles.insert(spec.name.to_owned(), value);
        }
    }
    PerceptionConfig {
        enabled: settings.perception_enabled,
        summary_token_cap: settings.perception_summary_token_cap,
        max_nodes: settings.perception_max_nodes,
        max_depth: settings.perception_max_depth,
        capture_keep: settings.perception_capture_keep,
        toggles,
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
// The Java ScreenHost bridge
// ----------------------------------------------------------------

/// The `ScreenHost` bridge to the Java side: each trait
/// method serializes its arguments to JSON and calls
/// `ToolHost.executeTool(toolName, argsJson)` on the
/// calling thread, attached through the JavaVM the host
/// registered with, exactly like the chat tools'
/// `JavaIntentHost` in `crate::tools_jni`. The Java side
/// answers one JSON string per the perception host
/// protocol: `perception_status`, `current_app`,
/// `screen_snapshot`, and `screen_capture`.
///
/// With no host registered, every method answers the
/// plain no-host error. Any JNI failure becomes a plain
/// `Err`, never a panic, and no argument value is ever
/// logged.
pub(crate) struct JavaScreenHost {
    host: Option<Arc<ToolHostRef>>,
}

impl JavaScreenHost {
    /// Build the bridge over the registered host, if any.
    pub(crate) fn new(host: Option<Arc<ToolHostRef>>) -> Self {
        Self { host }
    }

    /// Run one call on the Java host and parse its reply
    /// JSON. `ok: false` becomes `Err` carrying the reply's
    /// plain text verbatim (the shell words the
    /// not-granted and secure-screen sentences, and the
    /// runners hand them to the model as they stand); a
    /// reply that does not parse, or a JNI failure at any
    /// step, becomes a plain `Err` too.
    fn execute(
        &self,
        tool_name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let Some(host) = &self.host else {
            return Err(NO_HOST_TEXT.to_owned());
        };
        let mut guard = host
            .vm
            .attach_current_thread()
            .map_err(|_| NO_HOST_TEXT.to_owned())?;
        let env = &mut guard;
        let name_j = env
            .new_string(tool_name)
            .map_err(|_| NO_HOST_TEXT.to_owned())?;
        let args_j = env
            .new_string(args.to_string())
            .map_err(|_| NO_HOST_TEXT.to_owned())?;
        let name_obj: &JObject = &name_j;
        let args_obj: &JObject = &args_j;
        let result = env.call_method(
            host.host.as_obj(),
            "executeTool",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(name_obj), JValue::Object(args_obj)],
        );
        let value = match result {
            Ok(value) => value,
            Err(_) => {
                let _ = env.exception_clear();
                return Err(NO_HOST_TEXT.to_owned());
            }
        };
        let reply_obj = value.l().map_err(|_| NO_HOST_TEXT.to_owned())?;
        if reply_obj.is_null() {
            return Err(NO_HOST_TEXT.to_owned());
        }
        let reply_j = JString::from(reply_obj);
        let reply_text = env
            .get_string(&reply_j)
            .map(String::from)
            .map_err(|_| NO_HOST_TEXT.to_owned())?;
        let reply: serde_json::Value =
            serde_json::from_str(&reply_text).map_err(|_| NO_HOST_TEXT.to_owned())?;
        let ok = reply
            .get("ok")
            .and_then(|flag| flag.as_bool())
            .unwrap_or(false);
        if !ok {
            let text = reply
                .get("text")
                .and_then(|text| text.as_str())
                .filter(|text| !text.is_empty())
                .unwrap_or(NO_HOST_TEXT);
            return Err(text.to_owned());
        }
        Ok(reply)
    }
}

impl ScreenHost for JavaScreenHost {
    fn status(&self) -> Result<HostStatus, String> {
        let reply = self.execute("perception_status", &serde_json::json!({}))?;
        let service_on = reply
            .get("service_on")
            .and_then(|value| value.as_bool())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        Ok(HostStatus { service_on })
    }

    fn current_app(&self) -> Result<HostApp, String> {
        let reply = self.execute("current_app", &serde_json::json!({}))?;
        let package = reply
            .get("package")
            .and_then(|value| value.as_str())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?
            .to_owned();
        let label = reply
            .get("label")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        Ok(HostApp { package, label })
    }

    fn snapshot(&self) -> Result<String, String> {
        let reply = self.execute("screen_snapshot", &serde_json::json!({}))?;
        reply
            .get("snapshot_json")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
            .ok_or_else(|| NO_HOST_TEXT.to_owned())
    }

    fn capture(&self, scope: CaptureScope) -> Result<HostCapture, String> {
        let reply = self.execute(
            "screen_capture",
            &serde_json::json!({ "scope": scope.as_str() }),
        )?;
        let file = reply
            .get("file")
            .and_then(|value| value.as_str())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?
            .to_owned();
        let width = reply
            .get("width")
            .and_then(|value| value.as_u64())
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        let height = reply
            .get("height")
            .and_then(|value| value.as_u64())
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        Ok(HostCapture {
            file,
            width,
            height,
        })
    }
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The perception registry installed on an agent run that
/// asked for this family: names the perception crate owns
/// run through its runners over the registered Java host
/// (or the no-host bridge when none registered), gated by
/// the tier book loaded at construction, and every other
/// name falls through to the empty registry's answer.
pub(crate) struct PerceptionRegistry {
    config: PerceptionConfig,
    book: TierBook,
    host: Option<Arc<ToolHostRef>>,
}

impl PerceptionRegistry {
    /// Build the registry from the current settings and
    /// the registered tool host, if any. The tier book is
    /// the approvals stores' current book, the same one
    /// the agent session's fence decides with.
    pub(crate) fn new(settings: &Settings) -> Self {
        Self {
            config: perception_config(settings),
            book: crate::approvals_jni::tier_book(),
            host: state::tool_host(),
        }
    }
}

impl ToolRegistry for PerceptionRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_perception::is_perception_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let host = JavaScreenHost::new(self.host.clone());
        let outcome = match name {
            "current_app" => pa_perception::run_current_app(&host, &self.book, &self.config),
            "screen_summary" => pa_perception::run_screen_summary(&host, &self.book, &self.config),
            "screen_capture" => {
                let scope = match arguments.get("scope").and_then(|value| value.as_str()) {
                    Some("screen") => CaptureScope::OtherScreen,
                    _ => CaptureScope::SelfScreen,
                };
                pa_perception::run_screen_capture(&host, &self.book, &self.config, scope)
            }
            _ => return pa_agent_loop::EmptyRegistry.lookup(name, arguments),
        };
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_perception::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_perception::spec_for(name).map(|spec| ToolInfo {
            family: pa_perception::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativePerceptionToolsJson()`: the toggle-filtered
/// tool definitions array from the current settings, as
/// a JSON string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePerceptionToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.perception_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_perception::tool_definitions(&perception_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativePerceptionSettingsJson()`: the perception
/// settings sheet as one JSON object: the master switch,
/// one row per tool in spec table order with its live
/// toggle, and the summary, tree, and capture caps, all
/// from the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePerceptionSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = perception_config(&settings);
    let tools: Vec<serde_json::Value> = pa_perception::TOOL_SPECS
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
        "master_enabled": settings.perception_enabled,
        "tools": tools,
        "summary_token_cap": settings.perception_summary_token_cap,
        "max_nodes": settings.perception_max_nodes,
        "max_depth": settings.perception_max_depth,
        "capture_keep": settings.perception_capture_keep,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Read one optional cap field out of a perception
/// settings save object. `Err(())` when the field is
/// present but is not a non-negative integer in the sane
/// range (above zero and at most 100000).
fn save_cap(parsed: &serde_json::Value, key: &str) -> Result<Option<u64>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => match value.as_u64() {
            Some(cap) if cap > 0 && cap <= 100_000 => Ok(Some(cap)),
            _ => Err(()),
        },
    }
}

/// `nativeSavePerceptionSettings(String json)`: apply one
/// perception settings object (the
/// `nativePerceptionSettingsJson` shape) to the current
/// settings and persist them. Only the recognized fields
/// are touched: the master switch, the per-tool toggles
/// by name, and the four numeric caps. Everything is
/// validated before the settings are touched, so an
/// unknown tool name, a bad cap, or bad JSON returns
/// false with a diag line and changes nothing; a
/// successful save writes `files_dir/settings.json` and
/// returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSavePerceptionSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("perception: perception settings save refused, the JSON did not parse");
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
                    "perception: perception settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("perception: perception settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "perception: perception settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_perception::spec_for(name).is_none()
                || tool_toggle(&state::settings_or_default(), name).is_none()
            {
                state::diag_log(
                    "perception: perception settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let summary_token_cap = match save_cap(&parsed, "summary_token_cap") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "perception: perception settings save refused, summary_token_cap was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    let max_nodes = match save_cap(&parsed, "max_nodes") {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "perception: perception settings save refused, max_nodes was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("max_nodes").is_some() && max_nodes.is_none() {
        state::diag_log("perception: perception settings save refused, max_nodes was out of range");
        return JNI_FALSE;
    }
    let max_depth = match save_cap(&parsed, "max_depth") {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "perception: perception settings save refused, max_depth was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("max_depth").is_some() && max_depth.is_none() {
        state::diag_log("perception: perception settings save refused, max_depth was out of range");
        return JNI_FALSE;
    }
    let capture_keep = match save_cap(&parsed, "capture_keep") {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "perception: perception settings save refused, capture_keep was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    if parsed.get("capture_keep").is_some() && capture_keep.is_none() {
        state::diag_log(
            "perception: perception settings save refused, capture_keep was out of range",
        );
        return JNI_FALSE;
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.perception_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(cap) = summary_token_cap {
            state.settings.perception_summary_token_cap = cap;
        }
        if let Some(value) = max_nodes {
            state.settings.perception_max_nodes = value;
        }
        if let Some(value) = max_depth {
            state.settings.perception_max_depth = value;
        }
        if let Some(value) = capture_keep {
            state.settings.perception_capture_keep = value;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("perception: perception settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "perception: perception settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}

/// `nativePerceptionConfigJson()`: the perception config
/// the Java service and surfaces read, as one JSON object:
/// the master switch and the four caps, from the current
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePerceptionConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "enabled": settings.perception_enabled,
        "summary_token_cap": settings.perception_summary_token_cap,
        "max_nodes": settings.perception_max_nodes,
        "max_depth": settings.perception_max_depth,
        "capture_keep": settings.perception_capture_keep,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativePerceptionMasked(String packageName)`: true
/// when the package is masked for perception (on the
/// approvals blocked floor or tiered so its screen
/// content stays hidden), per pa-perception's mask rule
/// over the current tier book.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePerceptionMasked<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    package: JString<'local>,
) -> jboolean {
    let package = jstring_to_string(&mut env, &package);
    if pa_perception::mask::is_masked(&crate::approvals_jni::tier_book(), &package) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativePerceptionSummarize(String snapshotJson)`: the
/// compact screen summary for one snapshot string, built
/// with the current perception config and tier book, so
/// the settings surface's test row shows exactly what the
/// model would get. A snapshot that cannot be read
/// answers a plain sentence saying the screen could not
/// be read.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePerceptionSummarize<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    snapshot_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &snapshot_json);
    let snapshot = match pa_perception::tree::parse_snapshot(&text) {
        Ok(snapshot) => snapshot,
        Err(_) => return string_to_jstring(&mut env, UNREADABLE_SCREEN_TEXT),
    };
    let settings = state::settings_or_default();
    let config = perception_config(&settings);
    let summary =
        pa_perception::summary::summarize(&snapshot, &crate::approvals_jni::tier_book(), &config);
    string_to_jstring(&mut env, &summary.text)
}
