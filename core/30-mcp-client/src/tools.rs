//! The family surface for the agent loop: the tool
//! definitions built from the manager's discovered set,
//! and the one run_tool entry the loop calls. A port of
//! the original's McpToolAdapter shape.
//!
//! Every MCP tool is world-acting, never read-only, so
//! every call rides the approvals ladder like every
//! other world-acting tool. The definitions array is
//! built from discovery results only: a server that has
//! not answered contributes nothing, so the model is
//! never offered a tool that does not exist.

use serde_json::{json, Value};

use crate::config::McpConfig;
use crate::manager::Manager;
use crate::models::tool_name;
use crate::rpc::normalize_schema;

/// The tool family name the registry loads this crate
/// under.
pub const TOOL_FAMILY: &str = "mcp";

/// The tool class word every MCP tool carries: MCP
/// tools act on the world through a third-party server,
/// so they are always world-acting, like the original's
/// adapter (isReadOnly is always false there).
pub const TOOL_CLASS: &str = "world_acting";

/// The outcome of running one MCP tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct McpToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
    /// Plain diag lines raised while the call ran, event
    /// names and status words only.
    pub notices: Vec<String>,
}

/// The exposed name for one discovered tool under this
/// config's caps.
pub fn exposed_name(config: &McpConfig, server: &str, tool: &str) -> String {
    tool_name(
        server,
        tool,
        config.server_name_max_chars,
        config.tool_name_max_chars,
    )
}

/// True when `name` is one of the manager's currently
/// discovered tools, under its exposed name. This is
/// the only existence test the registry uses: shape
/// alone never counts.
pub fn is_discovered_tool(manager: &mut Manager, config: &McpConfig, name: &str) -> bool {
    manager
        .discovered_tools()
        .iter()
        .any(|(server, tool)| exposed_name(config, server, &tool.name) == name)
}

/// The OpenAI style tool definitions for the discovered
/// set, in server then tool order. Empty when nothing
/// is connected, which is the honest answer for a run
/// whose servers have not answered.
pub fn tool_definitions(manager: &mut Manager, config: &McpConfig) -> Value {
    let rows: Vec<Value> = manager
        .discovered_tools()
        .iter()
        .map(|(server, tool)| {
            let description = if tool.description.is_empty() {
                format!("Tool provided by the '{server}' MCP server.")
            } else {
                tool.description.clone()
            };
            json!({
                "type": "function",
                "function": {
                    "name": exposed_name(config, server, &tool.name),
                    "description": format!("[MCP server: {server}] {description}"),
                    "parameters": normalize_schema(&tool.input_schema),
                },
            })
        })
        .collect();
    Value::Array(rows)
}

/// Run one MCP tool call by its exposed name. A name
/// outside the discovered set is refused in plain words;
/// a discovered name goes to its server's connection,
/// and the wire carries the tool's original name, never
/// the exposed one.
pub fn run_tool(
    manager: &mut Manager,
    config: &McpConfig,
    name: &str,
    arguments: &Value,
) -> McpToolOutcome {
    if !config.master_enabled {
        return McpToolOutcome {
            text: "MCP tools are turned off in Settings (the tools_mcp_enabled setting), so this call did not run.".to_string(),
            is_error: true,
            proof: "refused",
            notices: manager.take_notices(),
        };
    }
    let found = manager
        .discovered_tools()
        .into_iter()
        .find(|(server, tool)| exposed_name(config, server, &tool.name) == name);
    let Some((server, tool)) = found else {
        return McpToolOutcome {
            text: format!(
                "The tool {name} did not run: no connected MCP server offers it. A server's tools appear only after it answers a discovery round trip; check Settings, Connected tools for each server's state."
            ),
            is_error: true,
            proof: "refused",
            notices: manager.take_notices(),
        };
    };
    let (text, is_error) = manager.call_tool(&server, &tool.name, arguments);
    McpToolOutcome {
        text,
        is_error,
        proof: if is_error { "error" } else { "executed" },
        notices: manager.take_notices(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager_in(tag: &str) -> (Manager, McpConfig, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("pa-mcp-tools-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let config = McpConfig {
            servers_file: dir.join("mcp-servers.json"),
            status_file: dir.join("mcp-status.json"),
            ..McpConfig::default()
        };
        (Manager::open(config.clone()), config, dir)
    }

    #[test]
    fn no_discovery_no_definitions() {
        let (mut manager, config, dir) = manager_in("empty");
        assert_eq!(tool_definitions(&mut manager, &config), json!([]));
        let out = run_tool(&mut manager, &config, "mcp__ghost__read", &json!({}));
        assert!(out.is_error);
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("no connected MCP server offers it"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn master_switch_off_refuses() {
        let (mut manager, mut config, dir) = manager_in("off");
        config.master_enabled = false;
        let out = run_tool(&mut manager, &config, "mcp__a__b", &json!({}));
        assert!(out.is_error);
        assert!(out.text.contains("turned off"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
