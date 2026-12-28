//! The actions `Core` JNI exports (Phase 8): the native
//! action methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::perception_jni`: gather the arguments, call
//! pa-actions (module 10-actions, which owns the
//! behavior), and hand the result back as JSON. The logic
//! that lives here is only what this crate owns by
//! design: the `ActionHost` bridge to the Java `ToolHost`
//! the shell registers (the same host slot the chat tools
//! and perception use, reached through
//! `state::tool_host()`), the mapping from 01-config
//! settings into the crate's `ActionsConfig`, the per-run
//! tool registry the agent loop installs, and the hands
//! emergency stop latch exports over `state`'s latch.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a pulse,
//! or any string built for logging. Above all, typed text
//! (the `type_text` tool's argument and the test tap's
//! target) is never logged. Diagnostics here carry only a
//! tool name, a status word, or a plain-words sentence
//! with no values from a call in it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_actions::host::{ActionHost, DeviceState, NodeHint, PressOutcome, SurfaceInfo, SurfaceKind};
use pa_actions::{ActionsConfig, Watchdog};
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;
use pa_perception::{HostApp, HostStatus};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::state::ToolHostRef;

/// The plain answer every phone-side action call gives
/// while no Java tool host has registered. Worded after
/// the perception bridge's no-host sentence in
/// `crate::perception_jni`.
const NO_HOST_TEXT: &str = "the phone side of the hands is not available right now";

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// The settings toggle for one action tool, by tool
/// name, or `None` when the name is not one of the seven
/// tools with a named switch in 01-config.
fn tool_toggle(settings: &Settings, name: &str) -> Option<bool> {
    match name {
        "tap" => Some(settings.tool_tap_enabled),
        "long_press" => Some(settings.tool_long_press_enabled),
        "scroll" => Some(settings.tool_scroll_enabled),
        "swipe" => Some(settings.tool_swipe_enabled),
        "type_text" => Some(settings.tool_type_text_enabled),
        "launch_app" => Some(settings.tool_launch_app_enabled),
        "system_button" => Some(settings.tool_system_button_enabled),
        _ => None,
    }
}

/// Write one action tool toggle back onto the settings,
/// by tool name. Returns false when the name has no
/// switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "tap" => settings.tool_tap_enabled = value,
        "long_press" => settings.tool_long_press_enabled = value,
        "scroll" => settings.tool_scroll_enabled = value,
        "swipe" => settings.tool_swipe_enabled = value,
        "type_text" => settings.tool_type_text_enabled = value,
        "launch_app" => settings.tool_launch_app_enabled = value,
        "system_button" => settings.tool_system_button_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the actions crate's own
/// config shape. The crate never reads 01-config itself;
/// this is the one place the two meet. The heat pause
/// point is stored in settings as an unsigned count of
/// tenths of a degree and converts to the crate's signed
/// shape here.
pub(crate) fn actions_config(settings: &Settings) -> ActionsConfig {
    let mut toggles: HashMap<String, bool> = HashMap::new();
    for spec in pa_actions::contract::TOOL_SPECS {
        if let Some(value) = tool_toggle(settings, spec.name) {
            toggles.insert(spec.name.to_owned(), value);
        }
    }
    ActionsConfig {
        enabled: settings.actions_enabled,
        toggles,
        settle_ms: settings.actions_settle_ms,
        watchdog_max_failed_verifications: settings.actions_watchdog_max_failed_verifications,
        battery_floor_percent: settings.hands_battery_floor_percent,
        heat_pause_tenths_celsius: settings.hands_heat_pause_tenths_celsius as i32,
        background_work_enabled: settings.hands_background_work_enabled,
        emergency_stop_enabled: settings.hands_emergency_stop_enabled,
        web_fallback_enabled: settings.open_app_web_fallback_enabled,
        maps_web_url: settings.open_app_maps_web_url.clone(),
        generic_web_search_url: settings.open_app_generic_web_search_url.clone(),
    }
}

/// The agent loop class for one spec class word. Copied
/// from `crate::perception_jni` (the house pattern for
/// this tiny mapper): an unknown word (a spec table newer
/// than this wiring) falls back to the safest class, read
/// only.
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
// The Java ActionHost bridge
// ----------------------------------------------------------------

/// The `ActionHost` bridge to the Java side: each trait
/// method serializes its arguments to JSON and calls
/// `ToolHost.executeTool(toolName, argsJson)` on the
/// calling thread, attached through the JavaVM the host
/// registered with, exactly like the perception bridge's
/// `JavaScreenHost` in `crate::perception_jni`. The Java
/// side answers one JSON string per the action host
/// protocol: the read side shares perception's names
/// (`perception_status`, `current_app`,
/// `screen_snapshot`), and the acting side adds
/// `action_press`, `action_stroke`, `action_set_text`,
/// `action_launch`, `action_global`, `device_status`,
/// and `active_surface`.
///
/// With no host registered, every method answers the
/// plain no-host error. Any JNI failure becomes a plain
/// `Err`, never a panic, and no argument value is ever
/// logged.
pub(crate) struct JavaActionHost {
    host: Option<Arc<ToolHostRef>>,
    /// The configured settle wait, applied on this
    /// (worker) thread after a performed action. The
    /// wait must NOT run inside the Java host call:
    /// the host performs on the main thread, and a
    /// sleep there blocks the very thread that has to
    /// deliver the tap and repaint the screen, so the
    /// verify read that follows would see the screen
    /// as it was before the action.
    settle_ms: u64,
}

impl JavaActionHost {
    /// Build the bridge over the registered host, if any.
    pub(crate) fn new(host: Option<Arc<ToolHostRef>>, settle_ms: u64) -> Self {
        Self { host, settle_ms }
    }

    /// Wait out one settle on this thread, after the
    /// host performed an action and before any verify
    /// read, so the main thread is free to deliver the
    /// action and settle the screen meanwhile.
    fn settle(&self, settle_ms: u64) {
        if settle_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(settle_ms));
        }
    }

    /// Run one call on the Java host and parse its reply
    /// JSON. `ok: false` becomes `Err` carrying the reply's
    /// plain text verbatim (the shell words the
    /// not-granted and no-field sentences, and the runners
    /// hand them to the model as they stand); a reply that
    /// does not parse, or a JNI failure at any step,
    /// becomes a plain `Err` too.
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

/// One node hint as the JSON object the action host
/// protocol carries: the owning package, the bounds
/// array, and the node's text and content description.
fn node_json(node: &NodeHint) -> serde_json::Value {
    serde_json::json!({
        "package": node.package,
        "bounds": node.bounds,
        "text": node.text,
        "desc": node.desc,
    })
}

impl ActionHost for JavaActionHost {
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

    fn surface(&self) -> Result<SurfaceInfo, String> {
        let reply = self.execute("active_surface", &serde_json::json!({}))?;
        let kind = match reply.get("kind").and_then(|value| value.as_str()) {
            Some("capsule") => SurfaceKind::Capsule,
            Some("main") => SurfaceKind::Main,
            _ => return Err(NO_HOST_TEXT.to_owned()),
        };
        let display_id = reply
            .get("display_id")
            .and_then(|value| value.as_i64())
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or(0);
        let shizuku_ready = reply
            .get("shizuku_ready")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        Ok(SurfaceInfo {
            kind,
            display_id,
            shizuku_ready,
        })
    }

    fn device(&self) -> Result<DeviceState, String> {
        let reply = self.execute("device_status", &serde_json::json!({}))?;
        let battery_percent = reply
            .get("battery_percent")
            .and_then(|value| value.as_u64())
            .and_then(|value| u32::try_from(value).ok());
        let charging = reply
            .get("charging")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let battery_temp_tenths = reply
            .get("battery_temp_tenths")
            .and_then(|value| value.as_i64())
            .and_then(|value| i32::try_from(value).ok());
        Ok(DeviceState {
            battery_percent,
            charging,
            battery_temp_tenths,
        })
    }

    fn press(
        &self,
        x: i32,
        y: i32,
        duration_ms: u64,
        node: Option<&NodeHint>,
        settle_ms: u64,
    ) -> Result<PressOutcome, String> {
        let mut args = serde_json::json!({
            "x": x,
            "y": y,
            "duration_ms": duration_ms,
            "settle_ms": settle_ms,
        });
        if let Some(node) = node {
            args["node"] = node_json(node);
        }
        let reply = self.execute("action_press", &args)?;
        let via = reply
            .get("via")
            .and_then(|value| value.as_str())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?
            .to_owned();
        self.settle(settle_ms);
        Ok(PressOutcome { via })
    }

    fn stroke(
        &self,
        points: &[(i32, i32)],
        duration_ms: u64,
        settle_ms: u64,
    ) -> Result<PressOutcome, String> {
        let points_json: Vec<serde_json::Value> = points
            .iter()
            .map(|point| serde_json::json!([point.0, point.1]))
            .collect();
        let reply = self.execute(
            "action_stroke",
            &serde_json::json!({
                "points": points_json,
                "duration_ms": duration_ms,
                "settle_ms": settle_ms,
            }),
        )?;
        let via = reply
            .get("via")
            .and_then(|value| value.as_str())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?
            .to_owned();
        self.settle(settle_ms);
        Ok(PressOutcome { via })
    }

    fn set_text(&self, text: &str, node: Option<&NodeHint>) -> Result<(), String> {
        let mut args = serde_json::json!({ "text": text });
        if let Some(node) = node {
            args["node"] = node_json(node);
        }
        self.execute("action_set_text", &args)?;
        self.settle(self.settle_ms);
        Ok(())
    }

    fn launch(&self, package: &str, settle_ms: u64) -> Result<(), String> {
        self.execute(
            "action_launch",
            &serde_json::json!({ "package": package, "settle_ms": settle_ms }),
        )?;
        self.settle(settle_ms);
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        // The web fallback rides the chat tools
        // open_app door with a URL target, which the
        // Java host opens with a VIEW intent.
        self.execute("open_app", &serde_json::json!({ "target": url }))?;
        Ok(())
    }

    fn global(&self, button: &str) -> Result<(), String> {
        self.execute("action_global", &serde_json::json!({ "button": button }))?;
        self.settle(self.settle_ms);
        Ok(())
    }
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The actions registry installed on an agent run that
/// asked for this family: names the actions crate owns
/// run through its runner over the registered Java host
/// (or the no-host bridge when none registered), gated by
/// the tier book loaded at construction, watched by one
/// watchdog shared across the run's calls, and every
/// other name falls through to the empty registry's
/// answer. The hands stop latch in `state` is read fresh
/// on every call and handed to the runner, so an
/// emergency stop pressed mid-run halts the hands at the
/// next call.
pub(crate) struct ActionsRegistry {
    config: ActionsConfig,
    book: TierBook,
    host: Option<Arc<ToolHostRef>>,
    watchdog: Mutex<Watchdog>,
}

impl ActionsRegistry {
    /// Build the registry from the current settings and
    /// the registered tool host, if any. The tier book is
    /// the approvals stores' current book, the same one
    /// the agent session's fence decides with.
    pub(crate) fn new(settings: &Settings) -> Self {
        Self {
            config: actions_config(settings),
            book: crate::approvals_jni::tier_book(),
            host: state::tool_host(),
            watchdog: Mutex::new(Watchdog::default()),
        }
    }
}

impl ToolRegistry for ActionsRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_actions::contract::is_action_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let host = JavaActionHost::new(self.host.clone(), self.config.settle_ms);
        let mut watchdog = self
            .watchdog
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let outcome = pa_actions::tools::run_action(
            &host,
            &self.book,
            &self.config,
            &mut watchdog,
            state::hands_stopped(),
            name,
            arguments,
        );
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_actions::tools::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_actions::contract::spec_for(name).map(|spec| ToolInfo {
            family: pa_actions::contract::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeActionsToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a JSON
/// string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeActionsToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.actions_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_actions::tools::tool_definitions(&actions_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeActionsSettingsJson()`: the actions settings
/// sheet as one JSON object: the master switch, one row
/// per tool in spec table order with its live toggle, and
/// the settle, watchdog, battery, heat, background work,
/// and emergency stop values, all from the current
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeActionsSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = actions_config(&settings);
    let tools: Vec<serde_json::Value> = pa_actions::contract::TOOL_SPECS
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
        "master_enabled": settings.actions_enabled,
        "tools": tools,
        "settle_ms": settings.actions_settle_ms,
        "watchdog_max_failed_verifications": settings.actions_watchdog_max_failed_verifications,
        "battery_floor_percent": settings.hands_battery_floor_percent,
        "heat_pause_tenths_celsius": settings.hands_heat_pause_tenths_celsius,
        "background_work_enabled": settings.hands_background_work_enabled,
        "emergency_stop_enabled": settings.hands_emergency_stop_enabled,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Read one optional numeric field out of an actions
/// settings save object. `Err(())` when the field is
/// present but is not a non-negative integer at most
/// `max`.
fn save_number(parsed: &serde_json::Value, key: &str, max: u64) -> Result<Option<u64>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => match value.as_u64() {
            Some(number) if number <= max => Ok(Some(number)),
            _ => Err(()),
        },
    }
}

/// Read one optional bool field out of an actions
/// settings save object. `Err(())` when the field is
/// present but is not a bool.
fn save_bool(parsed: &serde_json::Value, key: &str) -> Result<Option<bool>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => value.as_bool().map(Some).ok_or(()),
    }
}

/// `nativeSaveActionsSettings(String json)`: apply one
/// actions settings object (the
/// `nativeActionsSettingsJson` shape) to the current
/// settings and persist them. Only the recognized fields
/// are touched: the master switch, the per-tool toggles
/// by name, the settle, watchdog, battery floor, and heat
/// caps, and the background work and emergency stop
/// switches. Everything is validated before the settings
/// are touched, so an unknown tool name, a bad bool, an
/// out-of-range number, or bad JSON returns false with a
/// diag line and changes nothing; a successful save
/// writes `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveActionsSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("actions: actions settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    // Validate everything before touching the settings, so
    // a refused save changes nothing.
    let master = match save_bool(&parsed, "master_enabled") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, master_enabled was not a bool",
            );
            return JNI_FALSE;
        }
    };
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("actions: actions settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "actions: actions settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_actions::contract::spec_for(name).is_none()
                || tool_toggle(&state::settings_or_default(), name).is_none()
            {
                state::diag_log(
                    "actions: actions settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let settle_ms = match save_number(&parsed, "settle_ms", 60_000) {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, settle_ms was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    let watchdog = match save_number(&parsed, "watchdog_max_failed_verifications", 100) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, watchdog_max_failed_verifications was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    let battery_floor = match save_number(&parsed, "battery_floor_percent", 100) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, battery_floor_percent was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    let heat_pause = match save_number(&parsed, "heat_pause_tenths_celsius", 1_000) {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, heat_pause_tenths_celsius was not a non-negative integer in range",
            );
            return JNI_FALSE;
        }
    };
    let background_work = match save_bool(&parsed, "background_work_enabled") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, background_work_enabled was not a bool",
            );
            return JNI_FALSE;
        }
    };
    let emergency_stop = match save_bool(&parsed, "emergency_stop_enabled") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "actions: actions settings save refused, emergency_stop_enabled was not a bool",
            );
            return JNI_FALSE;
        }
    };
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.actions_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(value) = settle_ms {
            state.settings.actions_settle_ms = value;
        }
        if let Some(value) = watchdog {
            state.settings.actions_watchdog_max_failed_verifications = value;
        }
        if let Some(value) = battery_floor {
            state.settings.hands_battery_floor_percent = value;
        }
        if let Some(value) = heat_pause {
            state.settings.hands_heat_pause_tenths_celsius = value;
        }
        if let Some(flag) = background_work {
            state.settings.hands_background_work_enabled = flag;
        }
        if let Some(flag) = emergency_stop {
            state.settings.hands_emergency_stop_enabled = flag;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("actions: actions settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "actions: actions settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}

/// `nativeActionsConfigJson()`: the actions config the
/// Java shell reads, as one JSON object: the master
/// switch, the settle time, the emergency stop and
/// background work switches, and the battery floor, from
/// the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeActionsConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "enabled": settings.actions_enabled,
        "settle_ms": settings.actions_settle_ms,
        "emergency_stop_enabled": settings.hands_emergency_stop_enabled,
        "background_work_enabled": settings.hands_background_work_enabled,
        "battery_floor_percent": settings.hands_battery_floor_percent,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeActionsTestTap(String target)`: run the tap
/// tool once for the named target through a fresh
/// watchdog and the registered host, exactly the executor
/// path an agent run takes, so the settings screen's test
/// row proves the hands end to end. Answers
/// `{"ok": bool, "text": ..., "proof": ...}` with the
/// runner's own outcome. The target is an argument value:
/// it goes to the runner and nowhere else, never to a
/// diagnostic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeActionsTestTap<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    target: JString<'local>,
) -> JString<'local> {
    let target = jstring_to_string(&mut env, &target);
    let settings = state::settings_or_default();
    let config = actions_config(&settings);
    let book = crate::approvals_jni::tier_book();
    let host = JavaActionHost::new(state::tool_host(), config.settle_ms);
    let mut watchdog = Watchdog::default();
    let outcome = pa_actions::tools::run_action(
        &host,
        &book,
        &config,
        &mut watchdog,
        state::hands_stopped(),
        "tap",
        &serde_json::json!({ "target": target }),
    );
    let json = serde_json::json!({
        "ok": !outcome.is_error,
        "text": outcome.text,
        "proof": outcome.proof,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeHandsStop()`: press the hands emergency stop.
/// Sets the latch the actions registry reads before every
/// call, so the hands halt at the next call, and writes
/// the stop to the diagnostic log.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHandsStop(_env: JNIEnv, _class: JClass) {
    state::set_hands_stopped(true);
    state::diag_log("hands: the emergency stop was pressed");
}

/// `nativeHandsStopped()`: true while the hands emergency
/// stop latch is set.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHandsStopped(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::hands_stopped() {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeHandsReset()`: clear the hands emergency stop
/// latch. The shell calls this when a hands run starts,
/// so a stop pressed during an earlier run does not
/// silently block the next one.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHandsReset(
    _env: JNIEnv,
    _class: JClass,
) {
    state::set_hands_stopped(false);
    state::diag_log("hands: the emergency stop latch was cleared for a new run");
}
