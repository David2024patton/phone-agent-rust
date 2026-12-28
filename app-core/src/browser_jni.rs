//! The browser `Core` JNI exports (KG20): the native
//! browser methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::perception_jni`: gather the arguments, call
//! pa-tools-browser (module 30-tools-browser, which owns
//! the behavior), and hand the result back as JSON. The
//! logic that lives here is only what this crate owns by
//! design: the `BrowserHost` bridge to the Java `ToolHost`
//! the shell registers (the same host slot the chat tools,
//! perception, and actions use, reached through
//! `state::tool_host()`), the mapping from 01-config
//! settings into the crate's `BrowserConfig`, and the
//! per-run tool registry the agent loop installs.
//!
//! The host protocol is the perception shape: each host
//! operation rides `ToolHost.executeTool(toolName,
//! argsJson)` with the tool's own name, its plain
//! arguments, and a "config" object carrying the family's
//! host caps from the current settings, so the settings
//! file stays the one place those values live. The Java
//! side answers one JSON string: `{"ok": bool, ...}` with
//! a "state" object for state operations, an eval outcome
//! for browser_eval, a "logs" array for browser_get_logs,
//! a "shot" object for browser_screenshot, and "url" and
//! "title" for browser_get_url. `ok: false` carries a
//! plain "text" sentence the runners hand to the model
//! unchanged.
//!
//! Secret handling, stated once for the whole file: no
//! argument value ever reaches a diagnostic line, a pulse,
//! or any string built for logging. Above all, typed text
//! (the browser_type tool's argument) and page content
//! are never logged. Diagnostics here carry only a tool
//! name, a status word, or a plain-words sentence with no
//! values from a call in it.

use std::collections::HashMap;
use std::sync::Arc;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;
use pa_tools_browser::{
    BrowserConfig, BrowserConsoleLog, BrowserEvalOutcome, BrowserHost, BrowserScreenshotResult,
    BrowserState, ElementTarget,
};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::state::ToolHostRef;

/// The plain answer every phone-side browser call gives
/// while no Java tool host has registered. Worded after
/// the perception bridge's no-host sentence in
/// `crate::perception_jni`.
const NO_HOST_TEXT: &str = "the phone side of the browser is not available right now";

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// The settings toggle for one browser tool, by tool
/// name. A name with no switch reads as off.
fn tool_toggle(settings: &Settings, name: &str) -> bool {
    match name {
        "browser_navigate" => settings.tool_browser_navigate_enabled,
        "browser_click" => settings.tool_browser_click_enabled,
        "browser_type" => settings.tool_browser_type_enabled,
        "browser_scroll" => settings.tool_browser_scroll_enabled,
        "browser_get_dom" => settings.tool_browser_get_dom_enabled,
        "browser_read" => settings.tool_browser_read_enabled,
        "browser_eval" => settings.tool_browser_eval_enabled,
        "browser_screenshot" => settings.tool_browser_screenshot_enabled,
        "browser_get_logs" => settings.tool_browser_get_logs_enabled,
        "browser_wait_for" => settings.tool_browser_wait_for_enabled,
        "browser_back" => settings.tool_browser_back_enabled,
        "browser_forward" => settings.tool_browser_forward_enabled,
        "browser_refresh" => settings.tool_browser_refresh_enabled,
        "browser_get_url" => settings.tool_browser_get_url_enabled,
        "browser_open_external" => settings.tool_browser_open_external_enabled,
        _ => false,
    }
}

/// Write one browser tool toggle back onto the settings,
/// by tool name. Returns false when the name has no
/// switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "browser_navigate" => settings.tool_browser_navigate_enabled = value,
        "browser_click" => settings.tool_browser_click_enabled = value,
        "browser_type" => settings.tool_browser_type_enabled = value,
        "browser_scroll" => settings.tool_browser_scroll_enabled = value,
        "browser_get_dom" => settings.tool_browser_get_dom_enabled = value,
        "browser_read" => settings.tool_browser_read_enabled = value,
        "browser_eval" => settings.tool_browser_eval_enabled = value,
        "browser_screenshot" => settings.tool_browser_screenshot_enabled = value,
        "browser_get_logs" => settings.tool_browser_get_logs_enabled = value,
        "browser_wait_for" => settings.tool_browser_wait_for_enabled = value,
        "browser_back" => settings.tool_browser_back_enabled = value,
        "browser_forward" => settings.tool_browser_forward_enabled = value,
        "browser_refresh" => settings.tool_browser_refresh_enabled = value,
        "browser_get_url" => settings.tool_browser_get_url_enabled = value,
        "browser_open_external" => settings.tool_browser_open_external_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the browser crate's own
/// config shape. The crate never reads 01-config itself;
/// this is the one place the two meet.
pub(crate) fn browser_config(settings: &Settings) -> BrowserConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_browser::TOOL_SPECS {
        enabled.insert(spec.name.to_owned(), tool_toggle(settings, spec.name));
    }
    BrowserConfig {
        master_enabled: settings.tools_browser_enabled,
        enabled,
        navigate_timeout_ms: settings.browser_navigate_timeout_ms,
        detect_ms: settings.browser_detect_ms,
        poll_ms: settings.browser_poll_ms,
        eval_timeout_ms: settings.browser_eval_timeout_ms,
        promise_timeout_ms: settings.browser_promise_timeout_ms,
        wait_default_ms: settings.browser_wait_default_ms,
        wait_min_ms: settings.browser_wait_min_ms,
        wait_max_ms: settings.browser_wait_max_ms,
        logs_max: settings.browser_logs_max,
        track_max: settings.browser_track_max,
        dom_max_elements: settings.browser_dom_max_elements,
        dom_text_max_chars: settings.browser_dom_text_max_chars,
        state_text_excerpt_chars: settings.browser_state_text_excerpt_chars,
        read_default_chars: settings.browser_read_default_chars,
        read_min_chars: settings.browser_read_min_chars,
        read_max_chars: settings.browser_read_max_chars,
        read_max_images: settings.browser_read_max_images,
        scroll_default_px: settings.browser_scroll_default_px,
        history_max_attempts: settings.browser_history_max_attempts,
        pending_load_ms: settings.browser_pending_load_ms,
        scroll_settle_ms: settings.browser_scroll_settle_ms,
        screenshots_dir: settings.browser_screenshots_dir.clone(),
        workspace_host: settings.browser_workspace_host.clone(),
        workspace_path_prefix: settings.browser_workspace_path_prefix.clone(),
        user_agent_suffix: settings.browser_user_agent_suffix.clone(),
        viewport_width_px: settings.browser_viewport_width_px,
        viewport_height_px: settings.browser_viewport_height_px,
    }
}

/// The host caps as the wire "config" object the Java
/// host reads on every call. Only caps and labels ride
/// here, never a call's argument values.
fn config_wire(config: &BrowserConfig) -> serde_json::Value {
    serde_json::json!({
        "navigate_timeout_ms": config.navigate_timeout_ms,
        "detect_ms": config.detect_ms,
        "poll_ms": config.poll_ms,
        "eval_timeout_ms": config.eval_timeout_ms,
        "promise_timeout_ms": config.promise_timeout_ms,
        "logs_max": config.logs_max,
        "track_max": config.track_max,
        "dom_max_elements": config.dom_max_elements,
        "dom_text_max_chars": config.dom_text_max_chars,
        "history_max_attempts": config.history_max_attempts,
        "pending_load_ms": config.pending_load_ms,
        "scroll_settle_ms": config.scroll_settle_ms,
        "screenshots_dir": config.screenshots_dir,
        "workspace_host": config.workspace_host,
        "workspace_path_prefix": config.workspace_path_prefix,
        "user_agent_suffix": config.user_agent_suffix,
        "viewport_width_px": config.viewport_width_px,
        "viewport_height_px": config.viewport_height_px,
    })
}

/// The agent loop class for one spec class word, the
/// house pattern from `crate::workspace_jni`: an unknown
/// word falls back to the safest class, read only.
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
// The Java browser host bridge
// ----------------------------------------------------------------

/// The `BrowserHost` bridge to the Java side: each trait
/// method serializes its arguments to JSON and calls
/// `ToolHost.executeTool(toolName, argsJson)` on the
/// calling thread, attached through the JavaVM the host
/// registered with, exactly like the perception bridge's
/// `JavaScreenHost` in `crate::perception_jni`.
///
/// With no host registered, every method answers the
/// plain no-host error. Any JNI failure becomes a plain
/// `Err`, never a panic, and no argument value is ever
/// logged.
pub(crate) struct JavaBrowserHost {
    host: Option<Arc<ToolHostRef>>,
}

impl JavaBrowserHost {
    /// Build the bridge over the registered host, if any.
    pub(crate) fn new(host: Option<Arc<ToolHostRef>>) -> Self {
        Self { host }
    }

    /// Run one call on the Java host and parse its reply
    /// JSON. `ok: false` becomes `Err` carrying the
    /// reply's plain text verbatim (the shell words the
    /// no-page and element-gone sentences, and the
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

    /// One state operation: run it and parse the reply's
    /// "state" object into a BrowserState.
    fn state_call(
        &self,
        tool_name: &str,
        mut args: serde_json::Value,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        args["config"] = config_wire(config);
        let reply = self.execute(tool_name, &args)?;
        let state = reply
            .get("state")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        serde_json::from_value(state).map_err(|_| NO_HOST_TEXT.to_owned())
    }
}

impl BrowserHost for JavaBrowserHost {
    fn navigate(&self, url: &str, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call(
            "browser_navigate",
            serde_json::json!({ "url": url }),
            config,
        )
    }

    fn click(
        &self,
        target: &ElementTarget,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.state_call(
            "browser_click",
            serde_json::json!({
                "id": target.element_id,
                "selector": target.selector,
            }),
            config,
        )
    }

    fn type_text(
        &self,
        target: &ElementTarget,
        text: &str,
        clear_first: bool,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.state_call(
            "browser_type",
            serde_json::json!({
                "id": target.element_id,
                "selector": target.selector,
                "text": text,
                "clear_first": clear_first,
            }),
            config,
        )
    }

    fn scroll(&self, dx: i64, dy: i64, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call(
            "browser_scroll",
            serde_json::json!({ "dx": dx, "dy": dy }),
            config,
        )
    }

    fn extract_state(&self, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call("browser_get_dom", serde_json::json!({}), config)
    }

    fn eval_user(&self, code: &str, config: &BrowserConfig) -> Result<BrowserEvalOutcome, String> {
        let mut args = serde_json::json!({ "code": code });
        args["config"] = config_wire(config);
        let reply = self.execute("browser_eval", &args)?;
        let outcome = reply
            .get("eval")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        serde_json::from_value(outcome).map_err(|_| NO_HOST_TEXT.to_owned())
    }

    fn screenshot(&self, config: &BrowserConfig) -> Result<BrowserScreenshotResult, String> {
        let mut args = serde_json::json!({});
        args["config"] = config_wire(config);
        let reply = self.execute("browser_screenshot", &args)?;
        let shot = reply
            .get("shot")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        serde_json::from_value(shot).map_err(|_| NO_HOST_TEXT.to_owned())
    }

    fn get_logs(
        &self,
        level: Option<&str>,
        source: Option<&str>,
        clear: bool,
        config: &BrowserConfig,
    ) -> Result<Vec<BrowserConsoleLog>, String> {
        let mut args = serde_json::json!({
            "level": level,
            "source": source,
            "clear": clear,
        });
        args["config"] = config_wire(config);
        let reply = self.execute("browser_get_logs", &args)?;
        let logs = reply
            .get("logs")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        serde_json::from_value(logs).map_err(|_| NO_HOST_TEXT.to_owned())
    }

    fn wait_for(
        &self,
        condition: &str,
        value: &str,
        timeout_ms: u64,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.state_call(
            "browser_wait_for",
            serde_json::json!({
                "condition": condition,
                "value": value,
                "timeout_ms": timeout_ms,
            }),
            config,
        )
    }

    fn back(&self, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call("browser_back", serde_json::json!({}), config)
    }

    fn forward(&self, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call("browser_forward", serde_json::json!({}), config)
    }

    fn refresh(&self, config: &BrowserConfig) -> Result<BrowserState, String> {
        self.state_call("browser_refresh", serde_json::json!({}), config)
    }

    fn get_url(&self, config: &BrowserConfig) -> Result<(String, String), String> {
        let mut args = serde_json::json!({});
        args["config"] = config_wire(config);
        let reply = self.execute("browser_get_url", &args)?;
        let url = reply
            .get("url")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        let title = reply
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        Ok((url, title))
    }

    fn open_external(&self, url: &str, config: &BrowserConfig) -> Result<(), String> {
        let mut args = serde_json::json!({ "url": url });
        args["config"] = config_wire(config);
        self.execute("browser_open_external", &args)?;
        Ok(())
    }
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The browser registry installed on an agent run that
/// asked for this family: names the browser crate owns
/// run through its runners over the registered Java host
/// (or the no-host bridge when none registered), gated by
/// the tier book loaded at construction, and every other
/// name falls through to the empty registry's answer.
pub(crate) struct BrowserRegistry {
    config: BrowserConfig,
    book: TierBook,
    host: Option<Arc<ToolHostRef>>,
}

impl BrowserRegistry {
    /// Build the registry from the current settings and
    /// the registered tool host, if any. The tier book is
    /// the approvals stores' current book, the same one
    /// the agent session's fence decides with.
    pub(crate) fn new(settings: &Settings) -> Self {
        Self {
            config: browser_config(settings),
            book: crate::approvals_jni::tier_book(),
            host: state::tool_host(),
        }
    }
}

impl ToolRegistry for BrowserRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_browser::is_browser_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        // The tier book rides with the registry for the
        // session fence shape; the browser runners
        // themselves decide from the config alone.
        let _ = &self.book;
        let host = JavaBrowserHost::new(self.host.clone());
        let outcome = pa_tools_browser::run_tool(name, arguments, &self.config, &host);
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
        pa_tools_browser::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_browser::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_browser::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeBrowserToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a JSON
/// string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBrowserToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_browser_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_browser::tool_definitions(&browser_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeBrowserSettingsJson()`: the browser settings
/// sheet as one JSON object: the master switch and one
/// row per tool in spec table order with its live toggle,
/// all from the current settings. A row's description is
/// the spec's one line toggle sheet line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBrowserSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = browser_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_browser::TOOL_SPECS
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
        "master_enabled": settings.tools_browser_enabled,
        "tools": tools,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveBrowserSettings(String json)`: apply one
/// browser settings object (the
/// `nativeBrowserSettingsJson` shape) to the current
/// settings and persist them. Only the recognized fields
/// are touched: the master switch and the per-tool
/// toggles by name. Everything is validated before the
/// settings are touched, so an unknown tool name or bad
/// JSON returns false with a diag line and changes
/// nothing; a successful save writes
/// `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveBrowserSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("browser: browser settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "browser: browser settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("browser: browser settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "browser: browser settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_browser::spec_for(name).is_none() {
                state::diag_log(
                    "browser: browser settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_browser_enabled = flag;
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
            state::diag_log("browser: browser settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "browser: browser settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}
