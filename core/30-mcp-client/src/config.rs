//! Plain values the shell passes in for the MCP client.
//!
//! This crate is transport owning but config free: it
//! never reads 01-config itself. The shell reads the named
//! settings there and hands this struct in, so the defaults
//! here mirror the 01-config defaults for the same values.
//!
//! Debugging and telemetry from birth: every runner in
//! this crate returns notice lines carrying only an event
//! name and a status word (never a server argument, a tool
//! argument, or a result body), which the shell writes to
//! its diag log and pulses to the Beacon collector. Lint
//! gates cover this file like every other module.

use std::path::PathBuf;

/// The settings the MCP client runs under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct McpConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// The file the configured server list persists to,
    /// under the app files dir. The original's file name.
    pub servers_file: PathBuf,
    /// The file the connected-once markers persist to,
    /// under the app files dir. The original's file name.
    pub status_file: PathBuf,
    /// Working directory stdio servers start in: the
    /// workspace root, like the original's shell root.
    pub cwd: PathBuf,
    /// How long the initialize handshake and the tool
    /// discovery may take, in milliseconds. The original's
    /// handshake timeout is 15,000.
    pub handshake_timeout_ms: u64,
    /// How long one tool call may take, in milliseconds.
    /// The original's call timeout is 60,000.
    pub call_timeout_ms: u64,
    /// How long connecting to a remote endpoint may take,
    /// in milliseconds. The original's connect timeout is
    /// 15,000.
    pub http_connect_timeout_ms: u64,
    /// How long reading one remote reply may take, in
    /// milliseconds. The original's read timeout is five
    /// minutes, because MCP tools can be slow.
    pub http_read_timeout_ms: u64,
    /// The client name sent in the initialize handshake.
    pub client_name: String,
    /// The client version sent in the initialize
    /// handshake.
    pub client_version: String,
    /// The protocol version negotiated with remote
    /// servers and sent as the MCP-Protocol-Version
    /// header. The original's remote version.
    pub remote_protocol_version: String,
    /// The protocol version negotiated with stdio
    /// servers. The original keeps the proven 2024-11-05
    /// on stdio.
    pub stdio_protocol_version: String,
    /// Cap on the server part of an exposed tool name, in
    /// chars. The original takes 32.
    pub server_name_max_chars: usize,
    /// Cap on the tool part of an exposed tool name, in
    /// chars. The original takes 64.
    pub tool_name_max_chars: usize,
    /// The most servers the store may hold. Adds past the
    /// cap are refused in plain words.
    pub max_servers: usize,
    /// Cap on the chars of result text one tool call hands
    /// back to the model. Longer results are cut with a
    /// plain note saying so, never silently.
    pub result_max_chars: usize,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            master_enabled: true,
            servers_file: PathBuf::from("mcp-servers.json"),
            status_file: PathBuf::from("mcp-status.json"),
            cwd: PathBuf::from("workspace"),
            handshake_timeout_ms: 15_000,
            call_timeout_ms: 60_000,
            http_connect_timeout_ms: 15_000,
            http_read_timeout_ms: 300_000,
            client_name: "Alpha83".to_string(),
            client_version: "0.36.81".to_string(),
            remote_protocol_version: "2025-06-18".to_string(),
            stdio_protocol_version: "2024-11-05".to_string(),
            server_name_max_chars: 32,
            tool_name_max_chars: 64,
            max_servers: 32,
            result_max_chars: 65_536,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_originals_numbers() {
        let config = McpConfig::default();
        assert!(config.master_enabled);
        assert_eq!(config.handshake_timeout_ms, 15_000);
        assert_eq!(config.call_timeout_ms, 60_000);
        assert_eq!(config.http_connect_timeout_ms, 15_000);
        assert_eq!(config.http_read_timeout_ms, 300_000);
        assert_eq!(config.remote_protocol_version, "2025-06-18");
        assert_eq!(config.stdio_protocol_version, "2024-11-05");
        assert_eq!(config.server_name_max_chars, 32);
        assert_eq!(config.tool_name_max_chars, 64);
    }
}
