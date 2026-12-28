//! Module 30-mcp-client: the MCP client family.
//!
//! MCP (Model Context Protocol) servers the user
//! configures, in Settings under Connected tools, lend
//! their tools to agent runs: this crate owns the server
//! configuration (the ecosystem-standard mcpServers
//! shape, plus `claude mcp add` paste), the connections
//! (stdio child processes, Streamable HTTP, and the
//! legacy HTTP+SSE transport), the discovery round trip
//! (initialize, then tools/list), and the tool calls
//! (tools/call) that ride the same approvals ladder as
//! every other tool family, because every MCP tool is
//! world-acting by construction.
//!
//! The honesty rule, stated once for the whole crate: a
//! configured server's tools appear only after a real
//! discovery round trip has answered. A server that has
//! not answered, is turned off, or has died claims no
//! tools anywhere: not in the definitions the model is
//! offered, not in the Settings list, not in a status.
//!
//! The crate is config free: the shell reads the named
//! settings in core/01-config and hands plain values in
//! through [`McpConfig`]. Server endpoints and commands
//! are user configuration, never literals in this code.
//!
//! Debugging and telemetry from birth: runners return
//! notice lines carrying only an event name and a status
//! word (never a server argument, a tool argument, or a
//! result body), which the shell writes to its diag log
//! and pulses to the Beacon collector. Lint gates cover
//! every file like every other module.

pub mod config;
pub mod connection;
pub mod fail;
pub mod manager;
pub mod models;
pub mod parse;
pub mod rpc;
pub mod sse;
pub mod store;
pub mod tools;
pub mod transport;

pub use config::McpConfig;
pub use connection::{Connection, ConnectionState};
pub use fail::Fail;
pub use manager::Manager;
pub use models::{
    is_mcp_tool_name, sanitize_component, tool_name, McpServerConfig, McpServerStatus, McpToolInfo,
};
pub use parse::{parse_config, parse_paste};
pub use store::StoredStatus;
pub use tools::{
    exposed_name, is_discovered_tool, run_tool, tool_definitions, McpToolOutcome, TOOL_CLASS,
    TOOL_FAMILY,
};
