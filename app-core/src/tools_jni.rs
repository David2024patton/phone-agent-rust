//! The chat tools `Core` JNI exports: the native chat
//! tool methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-tools-chat (module 08-tools-chat, which owns the
//! behavior), and hand the result back as JSON. The logic
//! that lives here is only what this crate owns by design:
//! the production `Net` transport on ureq (the tools crate
//! does no network work itself), the `IntentHost` bridge
//! to the Java `ToolHost` the shell registers, the mapping
//! from 01-config settings into the crate's `ToolsConfig`,
//! and the per-run tool registry the agent loop installs.
//!
//! Secret handling, stated once for the whole file: no
//! tool argument value and no search key ever reaches a
//! diagnostic line, a pulse, or any string built for
//! logging. Diagnostics here carry only a tool name, a
//! status word, or a plain-words sentence with no values
//! from a call in it. This stage runs the keyless search
//! door only: the registry takes no search key at all, so
//! there is nothing secret to hold.

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_tools_chat::{ApproxLocation, FetchReply, IntentHost, Net, PhoneTime, ToolsConfig};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::state::ToolHostRef;

/// The hard cap on bytes the transport reads from one
/// fetched page, in bytes (1 MiB). The tools crate
/// enforces its own smaller cap from settings on top of
/// this; this cap only stops a hostile or broken server
/// from streaming forever into the reader.
const TRANSPORT_CAP_BYTES: u64 = 1_048_576;

/// The plain answer every phone-side tool gives while no
/// Java tool host has registered.
const NO_HOST_TEXT: &str = "the phone side of this tool is not available right now";

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// The settings toggle for one chat tool, by tool name,
/// or `None` when the name is not one of the twelve tools
/// with a named switch in 01-config.
fn tool_toggle(settings: &Settings, name: &str) -> Option<bool> {
    match name {
        "calculate" => Some(settings.tool_calculate_enabled),
        "datetime" => Some(settings.tool_datetime_enabled),
        "read_url" => Some(settings.tool_read_url_enabled),
        "render_html" => Some(settings.tool_render_html_enabled),
        "web_search" => Some(settings.tool_web_search_enabled),
        "draft_email" => Some(settings.tool_draft_email_enabled),
        "draft_sms" => Some(settings.tool_draft_sms_enabled),
        "get_time" => Some(settings.tool_get_time_enabled),
        "set_alarm" => Some(settings.tool_set_alarm_enabled),
        "set_reminder" => Some(settings.tool_set_reminder_enabled),
        "open_app" => Some(settings.tool_open_app_enabled),
        "get_location" => Some(settings.tool_get_location_enabled),
        _ => None,
    }
}

/// Write one chat tool toggle back onto the settings, by
/// tool name. Returns false when the name has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "calculate" => settings.tool_calculate_enabled = value,
        "datetime" => settings.tool_datetime_enabled = value,
        "read_url" => settings.tool_read_url_enabled = value,
        "render_html" => settings.tool_render_html_enabled = value,
        "web_search" => settings.tool_web_search_enabled = value,
        "draft_email" => settings.tool_draft_email_enabled = value,
        "draft_sms" => settings.tool_draft_sms_enabled = value,
        "get_time" => settings.tool_get_time_enabled = value,
        "set_alarm" => settings.tool_set_alarm_enabled = value,
        "set_reminder" => settings.tool_set_reminder_enabled = value,
        "open_app" => settings.tool_open_app_enabled = value,
        "get_location" => settings.tool_get_location_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the tools crate's own
/// config shape. The crate never reads 01-config itself;
/// this is the one place the two meet.
pub(crate) fn tools_config(settings: &Settings) -> ToolsConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_chat::TOOL_SPECS {
        if let Some(value) = tool_toggle(settings, spec.name) {
            enabled.insert(spec.name.to_owned(), value);
        }
    }
    ToolsConfig {
        master_enabled: settings.tools_chat_enabled,
        enabled,
        allowed_hosts: settings.read_url_allowed_hosts.clone(),
        max_redirects: settings.read_url_max_redirects,
        timeout_ms: settings.read_url_timeout_ms,
        max_bytes: settings.read_url_max_bytes,
        search_endpoint: settings.web_search_endpoint.clone(),
        search_max_results: settings.web_search_max_results,
        search_depth: pa_config::chat_experience::search_depth_word(&settings.chat_search_depth)
            .to_string(),
        research_min_reads_deep: settings.research_min_reads_deep as u32,
        research_min_reads_deep_research: settings.research_min_reads_deep_research as u32,
        research_min_reads_max_research: settings.research_min_reads_max_research as u32,
        location_coarse: settings.tools_location_coarse,
        open_app_verify_timeout_ms: settings.open_app_verify_timeout_ms,
        open_app_verify_poll_ms: settings.open_app_verify_poll_ms,
        open_app_web_fallback_enabled: settings.open_app_web_fallback_enabled,
        open_app_maps_web_url: settings.open_app_maps_web_url.clone(),
        open_app_generic_web_search_url: settings.open_app_generic_web_search_url.clone(),
    }
}

/// The agent loop class for one spec class word. An
/// unknown word (a spec table newer than this wiring)
/// falls back to the safest class, read only.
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
// The ureq Net transport
// ----------------------------------------------------------------

/// The production `Net` transport for the chat tools,
/// built on ureq. One agent is built per fetch with
/// redirects off and the caller's timeout: redirect
/// following, with a fresh address check at every hop,
/// lives in the tools crate where it can be tested.
pub(crate) struct UreqNet;

impl UreqNet {
    /// Turn one ureq response into the crate's reply
    /// shape, reading at most the transport cap of body.
    fn reply_from(response: ureq::Response) -> Result<FetchReply, String> {
        let status = response.status();
        let location = response.header("Location").map(str::to_owned);
        let content_type = response.header("Content-Type").unwrap_or("").to_owned();
        let mut body = Vec::new();
        response
            .into_reader()
            .take(TRANSPORT_CAP_BYTES)
            .read_to_end(&mut body)
            .map_err(|_| "the reply body could not be read".to_owned())?;
        Ok(FetchReply {
            status,
            location,
            content_type,
            body,
        })
    }
}

impl Net for UreqNet {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        let addrs = (host, 443u16)
            .to_socket_addrs()
            .map_err(|_| format!("the host {host} could not be resolved"))?;
        let ips: Vec<IpAddr> = addrs.map(|addr| addr.ip()).collect();
        if ips.is_empty() {
            Err(format!("the host {host} resolved to no addresses"))
        } else {
            Ok(ips)
        }
    }

    fn fetch(&self, url: &str, timeout_ms: u64) -> Result<FetchReply, String> {
        let mut builder = ureq::AgentBuilder::new().redirects(0);
        if timeout_ms > 0 {
            // Connect, read, and write bounds only. No
            // global timeout: a fetch that keeps making
            // progress is never killed by a clock
            // (David's ruling, 2026-12-22). The read
            // value bounds one stalled read, not the
            // whole fetch.
            let timeout = Duration::from_millis(timeout_ms);
            builder = builder
                .timeout_connect(timeout)
                .timeout_read(timeout)
                .timeout_write(timeout);
        }
        let agent = builder.build();
        match agent.get(url).call() {
            Ok(response) => Self::reply_from(response),
            // An HTTP error status still carries a reply the
            // tools crate knows how to judge, so it goes back
            // the same as a success status.
            Err(ureq::Error::Status(_, response)) => Self::reply_from(response),
            Err(ureq::Error::Transport(_)) => Err("the page could not be fetched".to_owned()),
        }
    }
}

// ----------------------------------------------------------------
// The Java IntentHost bridge
// ----------------------------------------------------------------

/// The `IntentHost` bridge to the Java side: each trait
/// method serializes its arguments to JSON and calls
/// `ToolHost.executeTool(toolName, argsJson)` on the
/// calling thread, attached through the JavaVM the host
/// registered with. The Java side answers one JSON string:
/// `{"ok": bool, "text": string}` plus the extra fields
/// the contract names for the time and location reads.
///
/// With no host registered, every method answers the
/// plain no-host error. Any JNI failure becomes a plain
/// `Err`, never a panic, and no argument value is ever
/// logged.
pub(crate) struct JavaIntentHost {
    host: Option<Arc<ToolHostRef>>,
}

impl JavaIntentHost {
    /// Build the bridge over the registered host, if any.
    pub(crate) fn new(host: Option<Arc<ToolHostRef>>) -> Self {
        Self { host }
    }

    /// Run one tool on the Java host and parse its reply
    /// JSON. `ok: false` becomes `Err` carrying the reply's
    /// plain text; a reply that does not parse, or a JNI
    /// failure at any step, becomes a plain `Err` too.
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

    /// Run one tool whose whole answer is its plain text.
    fn execute_text(&self, tool_name: &str, args: &serde_json::Value) -> Result<String, String> {
        let reply = self.execute(tool_name, args)?;
        Ok(reply
            .get("text")
            .and_then(|text| text.as_str())
            .unwrap_or("")
            .to_owned())
    }
}

impl IntentHost for JavaIntentHost {
    fn draft_email(&self, to: &str, subject: &str, body: &str) -> Result<String, String> {
        self.execute_text(
            "draft_email",
            &serde_json::json!({ "to": to, "subject": subject, "body": body }),
        )
    }

    fn draft_sms(&self, to: &str, body: &str) -> Result<String, String> {
        self.execute_text("draft_sms", &serde_json::json!({ "to": to, "body": body }))
    }

    fn set_alarm(&self, hour: u32, minute: u32, label: &str) -> Result<String, String> {
        self.execute_text(
            "set_alarm",
            &serde_json::json!({ "hour": hour, "minutes": minute, "label": label }),
        )
    }

    fn set_reminder(
        &self,
        title: &str,
        start_epoch_ms: i64,
        notes: &str,
    ) -> Result<String, String> {
        self.execute_text(
            "set_reminder",
            &serde_json::json!({
                "title": title,
                "start_ms": start_epoch_ms,
                "notes": notes,
            }),
        )
    }

    fn open_app(&self, target: &str) -> Result<String, String> {
        self.execute_text("open_app", &serde_json::json!({ "target": target }))
    }

    fn foreground_package(&self) -> Result<Option<String>, String> {
        // The perception current_app tool is the real
        // foreground read. Any failure (eyes off, no
        // reading) is Ok(None): verification is
        // unavailable, never a guessed success.
        match self.execute("current_app", &serde_json::json!({})) {
            Ok(reply) => Ok(reply
                .get("package")
                .and_then(|value| value.as_str())
                .filter(|pkg| !pkg.is_empty())
                .map(str::to_owned)),
            Err(_) => Ok(None),
        }
    }

    fn phone_time(&self) -> Result<PhoneTime, String> {
        let reply = self.execute("get_time", &serde_json::json!({}))?;
        let epoch_ms = reply
            .get("epoch_ms")
            .and_then(|value| value.as_i64())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        let offset_minutes = reply
            .get("offset_minutes")
            .and_then(|value| value.as_i64())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())? as i32;
        let zone = reply
            .get("zone")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        Ok(PhoneTime {
            epoch_ms,
            offset_minutes,
            zone,
        })
    }

    fn location(&self) -> Result<ApproxLocation, String> {
        let reply = self.execute("get_location", &serde_json::json!({}))?;
        let lat = reply
            .get("lat")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        let lon = reply
            .get("lon")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| NO_HOST_TEXT.to_owned())?;
        let label = reply
            .get("label")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        Ok(ApproxLocation { lat, lon, label })
    }
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The chat tools registry installed on an agent run that
/// asked for this family: names the tools crate owns run
/// through it over the ureq transport and the registered
/// Java host (or the no-host bridge when none registered),
/// and every other name falls through to the empty
/// registry's answer.
pub(crate) struct ChatToolsRegistry {
    config: ToolsConfig,
    host: Option<Arc<ToolHostRef>>,
    /// The run's per-turn search source budget (NG18
    /// part 1): built fresh for every run from the
    /// turn's depth, claimed on by web_search and
    /// read_url as they run, and read back through
    /// `budget_snapshot` by the agent loop.
    budget: pa_tools_chat::SharedSearchBudget,
}

impl ChatToolsRegistry {
    /// Build the registry from the current settings and
    /// the registered tool host, if any.
    pub(crate) fn new(settings: &Settings) -> Self {
        Self::new_for_depth(settings, None)
    }

    /// Build the registry for one run whose begin named
    /// a search depth (the chat's own pick, resolved by
    /// the shell): a non-empty depth wins over the
    /// global chat_search_depth setting.
    pub(crate) fn new_for_depth(settings: &Settings, depth: Option<String>) -> Self {
        let mut config = tools_config(settings);
        if let Some(depth) = depth {
            if !depth.trim().is_empty() {
                config.search_depth =
                    pa_config::chat_experience::search_depth_word(&depth).to_string();
            }
        }
        let budget = pa_tools_chat::shared_budget(&config);
        Self {
            config,
            host: state::tool_host(),
            budget,
        }
    }

    /// The budget counters as one JSON object
    /// ({depth, min_reads, used, pages_read}), the
    /// shape the agent loop's nudge checks read.
    pub(crate) fn budget_snapshot(&self) -> serde_json::Value {
        match self.budget.lock() {
            Ok(budget) => budget.snapshot(),
            Err(_) => serde_json::json!({
                "depth": self.config.search_depth,
                "min_reads": self.config.min_reads_for_depth(),
                "used": 0,
                "pages_read": 0,
            }),
        }
    }
}

impl ToolRegistry for ChatToolsRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_chat::is_chat_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let net = UreqNet;
        let host = JavaIntentHost::new(self.host.clone());
        let outcome = pa_tools_chat::run_tool_with_budget(
            name,
            arguments,
            &self.config,
            &net,
            &host,
            Some(&self.budget),
        );
        if name == "open_app" {
            // Beacon telemetry, event names only: no
            // target or argument value ever rides a
            // diagnostic line.
            let event = match outcome.proof {
                "verified" => "open_app.verify_match",
                "unverified" => {
                    if outcome.text.contains("web fallback") {
                        "open_app.fallback_taken"
                    } else {
                        "open_app.verify_mismatch"
                    }
                }
                _ => "open_app.other",
            };
            state::diag_log(&format!("telemetry event: {event}"));
        }
        if name == "web_search" || name == "read_url" {
            let snap = self.budget_snapshot();
            state::diag_log(&format!(
                "search budget: depth {}, used {}, pages_read {}, min_reads {}",
                snap["depth"].as_str().unwrap_or(""),
                snap["used"].as_u64().unwrap_or(0),
                snap["pages_read"].as_u64().unwrap_or(0),
                snap["min_reads"].as_u64().unwrap_or(0),
            ));
        }
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_tools_chat::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_chat::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_chat::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }

    fn search_budget_snapshot(&self) -> Option<serde_json::Value> {
        Some(self.budget_snapshot())
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeRegisterToolHost(Object host)`: store the
/// shell's ToolHost as a global reference, with the
/// JavaVM it lives in, for the chat tools to call. A
/// failure to register is logged in plain words and
/// leaves any earlier host in place; the phone tools
/// then answer their no-host sentence.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRegisterToolHost<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    host: JObject<'local>,
) {
    if host.is_null() {
        state::diag_log("tools: tool host registration refused, the host object was null");
        return;
    }
    let vm = match env.get_java_vm() {
        Ok(vm) => vm,
        Err(_) => {
            state::diag_log("tools: tool host registration failed, the JavaVM was not available");
            return;
        }
    };
    match env.new_global_ref(&host) {
        Ok(global) => {
            state::set_tool_host(vm, global);
            state::diag_log("tools: tool host registered");
        }
        Err(_) => {
            state::diag_log(
                "tools: tool host registration failed, the global reference could not be made",
            );
        }
    }
}

/// `nativeChatToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a JSON
/// string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_chat_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_chat::tool_definitions(&tools_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeCapabilityLine(String json)`: the truthful
/// capability line (0.36.63) for one run, built by
/// pa-agent-loop from the families and availability
/// flags in the JSON. Bad JSON yields the no families
/// line, so a caller can never gain a claim from a
/// malformed request.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCapabilityLine<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let families: Vec<(String, u64)> = parsed
        .get("families")
        .and_then(|f| f.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| f.as_str().map(|s| (s.to_owned(), 0)))
                .collect()
        })
        .unwrap_or_default();
    let flag = |key: &str| parsed.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    let line = pa_agent_loop::capability_line(
        &families,
        pa_agent_loop::Availability {
            perception_available: flag("perception_available"),
            actions_available: flag("actions_available"),
            virtual_display_available: flag("virtual_display_available"),
        },
    );
    string_to_jstring(&mut env, &line)
}

/// `nativeToolSettingsJson()`: the tool settings sheet as
/// one JSON object: the master switch, one row per tool in
/// spec table order with its live toggle, and the read
/// URL, search, host timeout, and grammar values, all from
/// the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeToolSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = tools_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_chat::TOOL_SPECS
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
        "master_enabled": settings.tools_chat_enabled,
        "tools": tools,
        "read_url_allowed_hosts": settings.read_url_allowed_hosts.join(","),
        "web_search_endpoint": settings.web_search_endpoint,
        "tool_host_notice_ms": settings.tool_host_notice_ms,
        "local_tools_grammar_enabled": settings.local_tools_grammar_enabled,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveToolSettings(String json)`: apply one tool
/// settings object (the `nativeToolSettingsJson` shape)
/// to the current settings and persist them. Only the
/// recognized fields are touched: the master switch, the
/// per-tool toggles by name, the allowed hosts (split on
/// commas, trimmed, empties dropped), the search endpoint,
/// and the grammar switch. An unknown tool name or bad
/// JSON returns false with a diag line and changes
/// nothing; a successful save writes
/// `files_dir/settings.json` and returns true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveToolSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("tools: tool settings save refused, the JSON did not parse");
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
                state::diag_log("tools: tool settings save refused, master_enabled was not a bool");
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("tools: tool settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "tools: tool settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_chat::spec_for(name).is_none()
                || tool_toggle(&state::settings_or_default(), name).is_none()
            {
                state::diag_log(
                    "tools: tool settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let mut allowed_hosts: Option<Vec<String>> = None;
    if let Some(value) = parsed.get("read_url_allowed_hosts") {
        let Some(joined) = value.as_str() else {
            state::diag_log(
                "tools: tool settings save refused, read_url_allowed_hosts was not a string",
            );
            return JNI_FALSE;
        };
        allowed_hosts = Some(
            joined
                .split(',')
                .map(|host| host.trim().to_owned())
                .filter(|host| !host.is_empty())
                .collect(),
        );
    }
    let mut search_endpoint: Option<String> = None;
    if let Some(value) = parsed.get("web_search_endpoint") {
        let Some(endpoint) = value.as_str() else {
            state::diag_log(
                "tools: tool settings save refused, web_search_endpoint was not a string",
            );
            return JNI_FALSE;
        };
        search_endpoint = Some(endpoint.to_owned());
    }
    let mut grammar: Option<bool> = None;
    if let Some(value) = parsed.get("local_tools_grammar_enabled") {
        match value.as_bool() {
            Some(flag) => grammar = Some(flag),
            None => {
                state::diag_log(
                    "tools: tool settings save refused, local_tools_grammar_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_chat_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(hosts) = allowed_hosts {
            state.settings.read_url_allowed_hosts = hosts;
        }
        if let Some(endpoint) = search_endpoint {
            state.settings.web_search_endpoint = endpoint;
        }
        if let Some(flag) = grammar {
            state.settings.local_tools_grammar_enabled = flag;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("tools: tool settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log("tools: tool settings save failed, the settings could not be written");
            JNI_FALSE
        }
    }
}

/// `nativeToolGrammar(String toolsJson)`: the GBNF
/// grammar constraining local-brain tool calls to the
/// named tools, built from the function names in the
/// tools array JSON. "" when the grammar switch is off or
/// the array is empty or unparseable.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeToolGrammar<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    tools_json: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.local_tools_grammar_enabled {
        return string_to_jstring(&mut env, "");
    }
    let text = jstring_to_string(&mut env, &tools_json);
    let names = grammar_tool_names(&text);
    if names.is_empty() {
        return string_to_jstring(&mut env, "");
    }
    let grammar = pa_tools_chat::grammar::build_gbnf(&names);
    string_to_jstring(&mut env, &grammar)
}

/// The function names out of an OpenAI-style tools array
/// JSON: each entry's `function.name`, or a bare `name`
/// when the entry carries one directly. An unparseable or
/// non-array input yields no names.
fn grammar_tool_names(tools_json: &str) -> Vec<String> {
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(tools_json) else {
        return Vec::new();
    };
    let Some(rows) = parsed.as_array() else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| {
            row.get("function")
                .and_then(|function| function.get("name"))
                .or_else(|| row.get("name"))
                .and_then(|name| name.as_str())
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        })
        .collect()
}

/// `nativeParseToolCall(String text)`: read one local
/// model reply as a tool call envelope. "" when the text
/// is not a call; `{"call": {"name": ..., "arguments":
/// ...}}` for a call; `{"error": reason}` for a malformed
/// call, with the reason in plain words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeParseToolCall<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let reply = jstring_to_string(&mut env, &text);
    let json = match pa_tools_chat::grammar::parse_call_envelope(&reply) {
        pa_tools_chat::grammar::EnvelopeParse::NotACall => String::new(),
        pa_tools_chat::grammar::EnvelopeParse::Call { name, arguments } => {
            serde_json::json!({ "call": { "name": name, "arguments": arguments } }).to_string()
        }
        pa_tools_chat::grammar::EnvelopeParse::Malformed(reason) => {
            serde_json::json!({ "error": reason }).to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}
