//! The privilege bridge `Core` JNI exports
//! (0.36.60): thin wires over pa-privilege-bridge
//! (module 29-privilege-bridge, which owns the start
//! flow policy for Alpha83's own privileged server).
//!
//! Three exports:
//! - `nativePrivilegeStep(String stateWord, String
//!   eventWord, String factsJson)`: step the flow
//!   policy once and hand the step back as JSON.
//! - `nativePrivilegeConfigJson()`: the flow config
//!   the surface renders from, read out of the
//!   01-config named settings.
//! - `nativePrivilegeStarterJson(String roadWord,
//!   String apkPath)`: the starter command for one
//!   road, as a JSON argv with its timeout.
//!
//! Secret handling, stated once for the whole file:
//! the pairing code never crosses this wire. It is
//! not a fact, no export takes it, and no line
//! logged here can carry it. The only line logged
//! is the policy's own diag line, which by that
//! crate's contract carries state and event words
//! and nothing else.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_config::Settings;
use pa_privilege_bridge::contract::PrivilegeLevel;
use pa_privilege_bridge::flow::starter::{self, StartRoad};
use pa_privilege_bridge::{step_policy, BridgeFacts, BridgeState, FlowEvent, PrivilegeConfig};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Map the current settings into the privilege
/// bridge crate's own config shape. The crate never
/// reads 01-config itself; this is the one place
/// the two meet.
fn privilege_config(settings: &Settings) -> PrivilegeConfig {
    PrivilegeConfig {
        server_process_name: settings.privilege_server_process_name.clone(),
        server_entry: settings.privilege_server_entry.clone(),
        provider_authority: settings.privilege_provider_authority.clone(),
        permission_name: settings.privilege_permission_name.clone(),
        binder_descriptor: settings.privilege_binder_descriptor.clone(),
        package_name: settings.privilege_package_name.clone(),
        transport: settings.privilege_transport.clone(),
        command_timeout_ms: settings.privilege_command_timeout_ms,
        ping_timeout_ms: settings.privilege_ping_timeout_ms,
        max_output_chars: settings.privilege_max_output_chars,
        enabled: settings.privilege_bridge_enabled,
        connect_timeout_ms: settings.privilege_connect_timeout_ms,
        pairing_timeout_ms: settings.privilege_pairing_timeout_ms,
        starter_timeout_ms: settings.privilege_starter_timeout_ms,
        adb_default_port: settings.privilege_adb_default_port,
        server_main_class: settings.privilege_server_main_class.clone(),
        fixed_port_enabled: settings.privilege_fixed_port_enabled,
        fixed_port: settings.privilege_fixed_port,
        recheck_interval_ms: settings.privilege_recheck_interval_ms,
        sweep_threads: settings.privilege_sweep_threads,
        sweep_timeout_ms: settings.privilege_sweep_timeout_ms,
    }
}

/// Read the shell's measured facts out of one JSON
/// string, tolerantly, the same shape as the
/// virtual display wire: a missing or misshapen
/// field takes its default, and a body that does
/// not parse yields the default facts.
fn parse_facts(text: &str) -> BridgeFacts {
    let mut facts = BridgeFacts::default();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return facts;
    };
    if !value.is_object() {
        return facts;
    }
    let bool_field = |name: &str| value.get(name).and_then(|field| field.as_bool());
    if let Some(flag) = bool_field("server_alive") {
        facts.server_alive = flag;
    }
    if let Some(flag) = bool_field("pairing_stored") {
        facts.pairing_stored = flag;
    }
    if let Some(flag) = bool_field("root_available") {
        facts.root_available = flag;
    }
    if let Some(flag) = bool_field("wireless_debugging_on") {
        facts.wireless_debugging_on = flag;
    }
    let count_field = |name: &str| {
        value
            .get(name)
            .and_then(|field| field.as_u64())
            .and_then(|count| u32::try_from(count).ok())
    };
    if let Some(count) = count_field("boot_count") {
        facts.boot_count = count;
    }
    facts.paired_boot_count = count_field("paired_boot_count");
    if let Some(port) = count_field("reported_port") {
        facts.reported_port = port;
    }
    if let Some(level) = value.get("reported_level").and_then(|field| field.as_str()) {
        facts.reported_level = PrivilegeLevel::from_word(level);
    }
    facts
}

/// The answer handed back when a state or event
/// word names nothing the policy knows: the shell's
/// own state word comes back unchanged.
fn refused_json(state_word: &str) -> String {
    serde_json::json!({
        "state": state_word,
        "user_line": "",
        "diag_line": "",
        "level": "none",
        "offer_restart": false,
        "event_name": "",
    })
    .to_string()
}

/// `nativePrivilegeStep(String stateWord, String
/// eventWord, String factsJson)`: step the
/// privilege bridge start flow policy once.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePrivilegeStep<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    state_word: JString<'local>,
    event_word: JString<'local>,
    facts_json: JString<'local>,
) -> JString<'local> {
    let state_word = jstring_to_string(&mut env, &state_word);
    let event_word = jstring_to_string(&mut env, &event_word);
    let facts_text = jstring_to_string(&mut env, &facts_json);
    let Some(flow_state) = BridgeState::from_word(&state_word) else {
        state::diag_log("privilege bridge: step refused, the state word was not recognized");
        return string_to_jstring(&mut env, &refused_json(&state_word));
    };
    let Some(event) = FlowEvent::from_word(&event_word) else {
        state::diag_log("privilege bridge: step refused, the event word was not recognized");
        return string_to_jstring(&mut env, &refused_json(&state_word));
    };
    let facts = parse_facts(&facts_text);
    let settings = state::settings_or_default();
    let step = step_policy(&privilege_config(&settings), flow_state, event, &facts);
    state::diag_log(&step.diag_line);
    // The step's telemetry event name rides the JSON
    // back; the shell sends it through Core.nativePulse,
    // the one pulse road, so the opt-out switch governs
    // these events like every other.
    let json = serde_json::json!({
        "state": step.state.word(),
        "user_line": step.user_line,
        "diag_line": step.diag_line,
        "level": step.level.word(),
        "level_line": step.level.plain_line(),
        "offer_restart": step.offer_restart,
        "event_name": step.event_name.unwrap_or(""),
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativePrivilegeConfigJson()`: the flow config
/// the surface renders from (timeouts, fallback
/// port, and the server seam class), read out of
/// the named settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePrivilegeConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = privilege_config(&settings);
    let json = serde_json::json!({
        "enabled": config.enabled,
        "connect_timeout_ms": config.connect_timeout_ms,
        "pairing_timeout_ms": config.pairing_timeout_ms,
        "starter_timeout_ms": config.starter_timeout_ms,
        "adb_default_port": config.adb_default_port,
        "server_main_class": config.server_main_class,
        "server_process_name": config.server_process_name,
        "fixed_port_enabled": config.fixed_port_enabled,
        "fixed_port": config.fixed_port,
        "recheck_interval_ms": config.recheck_interval_ms,
        "sweep_threads": config.sweep_threads,
        "sweep_timeout_ms": config.sweep_timeout_ms,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Apply one privilege bridge setting change and
/// persist the settings through the same save path
/// the run checks use (`state::with_state` and
/// `settings.save` to `files_dir/settings.json`). The
/// apply step returns false to refuse the value; a
/// refusal or a failed save returns false with a diag
/// line and leaves the persisted settings untouched.
fn save_privilege_setting(
    what: &str,
    apply: impl FnOnce(&mut pa_config::Settings) -> bool,
) -> jboolean {
    let saved = state::with_state(|state| {
        if !apply(&mut state.settings) {
            return None;
        }
        Some(
            state
                .settings
                .save(&state.files_dir.join("settings.json"))
                .is_ok(),
        )
    });
    match saved {
        Some(Some(true)) => {
            state::diag_log(&format!("privilege bridge: {what} saved"));
            JNI_TRUE
        }
        Some(Some(false)) => {
            state::diag_log(&format!(
                "privilege bridge: {what} could not be saved"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!("privilege bridge: {what} refused"));
            JNI_FALSE
        }
    }
}

/// `nativeSetPrivilegeFixedPortEnabled(boolean)`:
/// the bridge screen's fixed-port switch (0.36.127).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetPrivilegeFixedPortEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let value = enabled == JNI_TRUE;
    save_privilege_setting("fixed port switch", |settings| {
        settings.privilege_fixed_port_enabled = value;
        true
    })
}

/// `nativeSetPrivilegeFixedPort(int)`: the bridge
/// screen's fixed-port field (0.36.127). Refuses a
/// port outside 1 to 65535.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetPrivilegeFixedPort(
    _env: JNIEnv,
    _class: JClass,
    port: jni::sys::jint,
) -> jboolean {
    save_privilege_setting("fixed port", |settings| {
        if !(1..=65535).contains(&port) {
            return false;
        }
        settings.privilege_fixed_port = port as u32;
        true
    })
}

/// `nativePrivilegeStarterJson(String roadWord,
/// String apkPath, String token)`: the starter
/// command for one road ("wireless" or "root"), as
/// a JSON argv with its timeout. The token is the
/// shell-generated start token for this one start
/// (the 0.36.59 starter seam). The command carries
/// no pairing code; the starter builder cannot name
/// one.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePrivilegeStarterJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    road_word: JString<'local>,
    apk_path: JString<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let road_word = jstring_to_string(&mut env, &road_word);
    let apk_path = jstring_to_string(&mut env, &apk_path);
    let token = jstring_to_string(&mut env, &token);
    let settings = state::settings_or_default();
    let config = privilege_config(&settings);
    let command = match road_word.as_str() {
        "root" => starter::root_command(&config, &apk_path, &token),
        _ => starter::wireless_command(&config, &apk_path, &token),
    };
    let road = match command.road {
        StartRoad::Root => "root",
        StartRoad::WirelessDebugging => "wireless",
    };
    let json = serde_json::json!({
        "road": road,
        "argv": command.argv,
        "shell_line": starter::shell_line(&command),
        "timeout_ms": command.timeout_ms,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_parse_tolerantly() {
        let facts = parse_facts(
            "{\"server_alive\":true,\"pairing_stored\":true,\"boot_count\":9,\
             \"paired_boot_count\":8,\"reported_level\":\"shell\",\"reported_port\":40217}",
        );
        assert!(facts.server_alive);
        assert!(facts.pairing_stored);
        assert_eq!(facts.boot_count, 9);
        assert_eq!(facts.paired_boot_count, Some(8));
        assert_eq!(facts.reported_level, PrivilegeLevel::Shell);
        assert_eq!(facts.reported_port, 40217);
        assert_eq!(parse_facts("not json"), BridgeFacts::default());
        assert_eq!(parse_facts("[1,2]"), BridgeFacts::default());
    }

    #[test]
    fn an_unknown_level_word_in_facts_reads_as_none() {
        let facts = parse_facts("{\"reported_level\":\"system\"}");
        assert_eq!(facts.reported_level, PrivilegeLevel::None);
    }
}
