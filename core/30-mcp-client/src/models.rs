//! The MCP client's data shapes: one configured server,
//! one discovered tool, one server status, and the tool
//! naming rule. A port of the original's McpModels.kt.
//!
//! A server's tools exist in this crate only as
//! [`McpToolInfo`] values a real discovery round trip
//! returned. Nothing here mints a tool from a config
//! alone, so an unconfigured or unanswered server claims
//! no capability anywhere downstream.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One configured MCP server, stdio or remote:
/// - stdio: a local executable launched as a child
///   process.
/// - http: the Streamable HTTP transport (spec
///   2025-03-26 and later), one POST endpoint.
/// - sse: the deprecated 2024-11-05 HTTP+SSE transport,
///   still served by many remote servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// Unique, user-chosen identifier; tool names derive
    /// from it.
    pub name: String,
    /// Executable launched for stdio servers (resolved
    /// via PATH by the shell that runs it).
    #[serde(default)]
    pub command: String,
    /// Arguments for the stdio executable.
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables for the stdio child.
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// Whether this server takes part at all.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// stdio | http | sse.
    #[serde(default = "default_kind")]
    pub kind: String,
    /// Remote endpoint for http and sse servers.
    #[serde(default)]
    pub url: Option<String>,
    /// Static request headers for http and sse servers
    /// (for example a manually supplied API key).
    #[serde(default)]
    pub headers: Vec<(String, String)>,
}

fn default_true() -> bool {
    true
}

fn default_kind() -> String {
    "stdio".to_string()
}

impl McpServerConfig {
    /// True for the two remote transports.
    pub fn is_remote(&self) -> bool {
        self.kind == "http" || self.kind == "sse"
    }

    /// The target a settings row shows: the URL for a
    /// remote server, the command line for a stdio one.
    /// Never carries header or env values.
    pub fn target_line(&self) -> String {
        if self.is_remote() {
            self.url.clone().unwrap_or_default()
        } else if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        }
    }
}

/// A tool advertised by a connected MCP server, exactly
/// as the discovery round trip returned it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpToolInfo {
    /// The tool's own name, the one that goes on the wire.
    pub name: String,
    /// The server's description of the tool.
    pub description: String,
    /// The tool's input schema, as a JSON object.
    pub input_schema: Value,
}

/// Connection state reported in Settings, the original's
/// four state words plus ours for a server that was never
/// tried.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpServerStatus {
    /// connecting | connected | failed | auth |
    /// not_connected.
    pub state: String,
    /// How many tools discovery returned. Zero until a
    /// server has answered, and zero is what an
    /// unreachable server keeps.
    pub tool_count: usize,
    /// A plain-words reason when the state is failed or
    /// auth. Never carries a header or env value.
    pub error: Option<String>,
    /// True when the server answered with a 401/OAuth
    /// challenge.
    pub needs_auth: bool,
}

impl McpServerStatus {
    /// The status of a server nobody has tried yet.
    pub fn not_connected() -> Self {
        Self {
            state: "not_connected".to_string(),
            tool_count: 0,
            error: None,
            needs_auth: false,
        }
    }

    /// A failed status with a plain reason.
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            state: "failed".to_string(),
            tool_count: 0,
            error: Some(error.into()),
            needs_auth: false,
        }
    }

    /// The status for a 401 challenge: the server is
    /// there, it wants authorization this build cannot
    /// complete, and it claims no tools.
    pub fn auth(error: impl Into<String>) -> Self {
        Self {
            state: "auth".to_string(),
            tool_count: 0,
            error: Some(error.into()),
            needs_auth: true,
        }
    }
}

/// One component of an exposed tool name, reduced to the
/// original's rule: trimmed, lowercased, every run of
/// characters outside [a-z0-9_] folded to one underscore,
/// edge underscores trimmed, and "x" when nothing
/// survives.
pub fn sanitize_component(raw: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            last_underscore = false;
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "x".to_string()
    } else {
        trimmed
    }
}

/// The exposed tool name for one server tool:
/// `mcp__<server>__<tool>`, each component sanitized and
/// capped, matching the convention the original and the
/// other harnesses use.
pub fn tool_name(server: &str, tool: &str, server_max: usize, tool_max: usize) -> String {
    let server_part: String = sanitize_component(server)
        .chars()
        .take(server_max)
        .collect();
    let tool_part: String = sanitize_component(tool).chars().take(tool_max).collect();
    format!("mcp__{server_part}__{tool_part}")
}

/// True when `name` has the exposed MCP tool name shape.
/// This is only a shape check: whether the tool exists
/// is a question for the manager's discovered set, never
/// for this function.
pub fn is_mcp_tool_name(name: &str) -> bool {
    name.starts_with("mcp__") && name.matches("__").count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_matches_the_originals_rule() {
        assert_eq!(sanitize_component("My Server!"), "my_server");
        assert_eq!(sanitize_component("  tools/list  "), "tools_list");
        assert_eq!(sanitize_component("---"), "x");
        assert_eq!(sanitize_component("a__b"), "a__b");
        assert_eq!(sanitize_component(""), "x");
    }

    #[test]
    fn tool_name_caps_each_component() {
        let name = tool_name("a".repeat(40).as_str(), "b".repeat(80).as_str(), 32, 64);
        assert_eq!(name, format!("mcp__{}__{}", "a".repeat(32), "b".repeat(64)));
        assert_eq!(
            tool_name("Files", "read-file", 32, 64),
            "mcp__files__read_file"
        );
    }

    #[test]
    fn shape_check_accepts_only_exposed_names() {
        assert!(is_mcp_tool_name("mcp__files__read_file"));
        assert!(!is_mcp_tool_name("Read"));
        assert!(!is_mcp_tool_name("mcp__files"));
    }

    #[test]
    fn remote_and_target_lines_follow_the_kind() {
        let mut server = McpServerConfig {
            name: "docs".to_string(),
            command: String::new(),
            args: Vec::new(),
            env: Vec::new(),
            enabled: true,
            kind: "http".to_string(),
            url: Some("https://example.invalid/mcp".to_string()),
            headers: Vec::new(),
        };
        assert!(server.is_remote());
        assert_eq!(server.target_line(), "https://example.invalid/mcp");
        server.kind = "stdio".to_string();
        server.command = "mcp-files".to_string();
        server.args = vec!["--root".to_string(), "/tmp".to_string()];
        assert!(!server.is_remote());
        assert_eq!(server.target_line(), "mcp-files --root /tmp");
    }
}
