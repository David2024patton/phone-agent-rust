//! The MCP `Core` JNI exports: the native MCP methods
//! declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::workspace_jni`: gather the arguments, call
//! pa-mcp-client (module 30-mcp-client, which owns the
//! behavior), and hand the result back as JSON. The
//! logic that lives here is only what this crate owns by
//! design: the mapping from 01-config settings into the
//! crate's `McpConfig`, the store paths under the app
//! files dir, and the per-run tool registry the agent
//! loop installs.
//!
//! Secret handling, stated once for the whole file: a
//! server's headers and env values are configuration the
//! user typed, and they are never written to a diagnostic
//! line, a pulse, or any JSON this file returns. The
//! servers JSON below carries names, kinds, targets, and
//! counts only. Diagnostics carry only a tool name, a
//! status word, or a plain-words sentence with no values
//! from a call in it.

use std::path::PathBuf;
use std::sync::Mutex;

use jni::objects::{JClass, JString};
use jni::sys::jboolean;
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::TierBook;
use pa_config::Settings;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

// ----------------------------------------------------------------
// Settings mapping
// ----------------------------------------------------------------

/// Map the current settings into the MCP crate's own
/// config shape. The crate never reads 01-config itself;
/// this is the one place the two meet.
pub(crate) fn mcp_config(settings: &Settings) -> pa_mcp_client::McpConfig {
    let files_dir =
        state::with_state(|state| state.files_dir.clone()).unwrap_or_else(|| PathBuf::from("."));
    pa_mcp_client::McpConfig {
        master_enabled: settings.tools_mcp_enabled,
        servers_file: files_dir.join(&settings.mcp_servers_file),
        status_file: files_dir.join(&settings.mcp_status_file),
        cwd: crate::workspace_jni::workspace_root(),
        handshake_timeout_ms: settings.mcp_handshake_timeout_ms,
        call_timeout_ms: settings.mcp_call_timeout_ms,
        http_connect_timeout_ms: settings.mcp_http_connect_timeout_ms,
        http_read_timeout_ms: settings.mcp_http_read_timeout_ms,
        client_name: settings.mcp_client_name.clone(),
        client_version: settings.mcp_client_version.clone(),
        remote_protocol_version: settings.mcp_remote_protocol_version.clone(),
        stdio_protocol_version: settings.mcp_stdio_protocol_version.clone(),
        server_name_max_chars: settings.mcp_server_name_max_chars as usize,
        tool_name_max_chars: settings.mcp_tool_name_max_chars as usize,
        max_servers: settings.mcp_max_servers as usize,
        result_max_chars: settings.mcp_result_max_chars as usize,
    }
}

/// Open a manager on the current settings.
fn open_manager(settings: &Settings) -> pa_mcp_client::Manager {
    pa_mcp_client::Manager::open(mcp_config(settings))
}

/// Write a manager's drained notices to the diag log.
fn log_notices(manager: &mut pa_mcp_client::Manager) {
    for notice in manager.take_notices() {
        state::diag_log(&notice);
    }
}

/// One server's settings JSON row: identity, kind,
/// target, the enabled switch, and the live status. No
/// header or env values, ever.
fn server_row(
    manager: &pa_mcp_client::Manager,
    server: &pa_mcp_client::McpServerConfig,
) -> serde_json::Value {
    let status = manager.status_for(&server.name);
    serde_json::json!({
        "name": server.name,
        "kind": server.kind,
        "target": server.target_line(),
        "enabled": server.enabled,
        "state": status.state,
        "tool_count": status.tool_count,
        "error": status.error,
        "needs_auth": status.needs_auth,
    })
}

/// The full servers JSON: every configured server row,
/// plus the discovered tools of any live connection the
/// asking manager holds (the settings Test path lists
/// them from its own probe below instead).
fn servers_json(manager: &mut pa_mcp_client::Manager) -> String {
    let rows: Vec<serde_json::Value> = manager
        .servers()
        .iter()
        .map(|server| server_row(manager, server))
        .collect();
    let tools: Vec<serde_json::Value> = manager
        .discovered_tools()
        .iter()
        .map(|(server, tool)| {
            serde_json::json!({
                "server": server,
                "name": tool.name,
                "exposed_name": pa_mcp_client::exposed_name(
                    &mcp_config(&state::settings_or_default()),
                    server,
                    &tool.name,
                ),
                "description": tool.description,
            })
        })
        .collect();
    serde_json::json!({ "servers": rows, "tools": tools }).to_string()
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The MCP registry installed on an agent run that asked
/// for this family. It owns the run's manager: discovery
/// ran when the registry was built (see agent_jni), so
/// the schemas it offers are exactly the tools the
/// configured servers answered with, and a call goes to
/// the live connection that discovered it. The tier book
/// rides beside it in the neighboring families' shape;
/// the approvals fence reads the class from tool_info,
/// and every MCP tool is world-acting.
pub struct McpRegistry {
    manager: Mutex<pa_mcp_client::Manager>,
    config: pa_mcp_client::McpConfig,
    tiers: TierBook,
}

impl McpRegistry {
    /// Build the registry from a manager whose discovery
    /// pass already ran, the mapped config, and the
    /// approvals stores' current tier book.
    pub(crate) fn new(
        manager: pa_mcp_client::Manager,
        config: pa_mcp_client::McpConfig,
        tiers: TierBook,
    ) -> Self {
        Self {
            manager: Mutex::new(manager),
            config,
            tiers,
        }
    }

    /// Lock the manager, recovering a poisoned lock: one
    /// bad call must not wedge the family.
    fn manager(&self) -> std::sync::MutexGuard<'_, pa_mcp_client::Manager> {
        self.manager
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl ToolRegistry for McpRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_mcp_client::is_mcp_tool_name(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let _ = &self.tiers;
        let mut manager = self.manager();
        let outcome = pa_mcp_client::run_tool(&mut manager, &self.config, name, arguments);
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
        let mut manager = self.manager();
        pa_mcp_client::tool_definitions(&mut manager, &self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if !pa_mcp_client::is_mcp_tool_name(name) {
            return None;
        }
        let mut manager = self.manager();
        if pa_mcp_client::is_discovered_tool(&mut manager, &self.config, name) {
            Some(ToolInfo {
                family: pa_mcp_client::TOOL_FAMILY.to_owned(),
                class: ToolClass::WorldActing,
            })
        } else {
            None
        }
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeMcpServersJson()`: the Connected tools sheet
/// as one JSON object: one row per configured server
/// with its live status, and the tools of any server
/// this call's own discovery pass connected. The pass
/// connects the reconnect policy's candidates only
/// (enabled servers that connected successfully
/// before), so opening the sheet never spawns a fresh
/// stdio command on its own; the Test export is the
/// explicit probe.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpServersJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_mcp_enabled {
        return string_to_jstring(&mut env, "{\"servers\":[],\"tools\":[],\"enabled\":false}");
    }
    let mut manager = open_manager(&settings);
    manager.auto_reconnect();
    let json = servers_json(&mut manager);
    log_notices(&mut manager);
    string_to_jstring(&mut env, &json)
}

/// `nativeMcpAddJson(String paste)`: parse pasted config
/// (the mcpServers wrapper, a single server object or
/// array, or a `claude mcp add` line) and add or replace
/// each server it names. Returns a JSON object with the
/// added names or a plain error. The paste itself is
/// never logged: it can carry header values.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpAddJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    paste: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let text = jstring_to_string(&mut env, &paste);
    let parsed = pa_mcp_client::parse_paste(&text);
    if parsed.is_empty() {
        return string_to_jstring(
            &mut env,
            &serde_json::json!({
                "ok": false,
                "error": "That text did not parse as an MCP server. Paste the mcpServers JSON, one server object, or a claude mcp add line.",
            })
            .to_string(),
        );
    }
    let mut manager = open_manager(&settings);
    let mut added: Vec<String> = Vec::new();
    for server in parsed {
        let name = server.name.clone();
        match manager.add_server(server) {
            Ok(()) => added.push(name),
            Err(error) => {
                return string_to_jstring(
                    &mut env,
                    &serde_json::json!({ "ok": false, "error": error }).to_string(),
                );
            }
        }
    }
    log_notices(&mut manager);
    string_to_jstring(
        &mut env,
        &serde_json::json!({ "ok": true, "added": added }).to_string(),
    )
}

/// `nativeMcpRemoveJson(String name)`: remove one
/// configured server and drop its connection.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpRemoveJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let name = jstring_to_string(&mut env, &name);
    let mut manager = open_manager(&settings);
    let result = manager.remove_server(&name);
    log_notices(&mut manager);
    let json = match result {
        Ok(()) => serde_json::json!({ "ok": true }),
        Err(error) => serde_json::json!({ "ok": false, "error": error }),
    };
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeMcpSetEnabled(String name, boolean enabled)`:
/// flip one server's switch. Disabling drops its
/// connection and its discovered tools at once.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpSetEnabled<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    enabled: jboolean,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let name = jstring_to_string(&mut env, &name);
    let mut manager = open_manager(&settings);
    let result = manager.set_enabled(&name, enabled != 0);
    log_notices(&mut manager);
    let json = match result {
        Ok(()) => serde_json::json!({ "ok": true }),
        Err(error) => serde_json::json!({ "ok": false, "error": error }),
    };
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeMcpTestJson(String name)`: the explicit probe:
/// connect one server, run discovery, report the status
/// and the tools it answered with, and disconnect again.
/// A server that does not answer reports its failure
/// state and an empty tool list, never a claim.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpTestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let name = jstring_to_string(&mut env, &name);
    let mut manager = open_manager(&settings);
    let connected = manager.connect_server(&name);
    let tools: Vec<serde_json::Value> = if connected.is_ok() {
        manager
            .discovered_tools()
            .iter()
            .filter(|(server, _)| *server == name)
            .map(|(_, tool)| {
                serde_json::json!({
                    "name": tool.name,
                    "description": tool.description,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let status = manager.status_for(&name);
    manager.disconnect(&name);
    // The Test's verdict stays on the sheet after the
    // disconnect, like the manager's own test path.
    log_notices(&mut manager);
    let json = serde_json::json!({
        "name": name,
        "state": status.state,
        "tool_count": status.tool_count,
        "error": status.error,
        "needs_auth": status.needs_auth,
        "tools": tools,
    });
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeMcpToolsJson()`: the tool definitions of the
/// currently discovered set, from a fresh discovery pass
/// over the enabled servers. "[]" when no server
/// answered, which is the honest shape of that state.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMcpToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_mcp_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let config = mcp_config(&settings);
    let mut manager = open_manager(&settings);
    manager.connect_enabled();
    let json = pa_mcp_client::tool_definitions(&mut manager, &config).to_string();
    log_notices(&mut manager);
    string_to_jstring(&mut env, &json)
}
