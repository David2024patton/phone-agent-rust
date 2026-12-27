//! The MCP manager: the configured server list, the
//! live connections, and the statuses Settings shows.
//! A port of the original's McpManager, minus the OAuth
//! flow and the workspace-file servers (both recorded
//! as remainders in DRIFT-0.36.81).
//!
//! The honesty rule lives here: a server's tools enter
//! the discovered set only through a connection that
//! finished discovery, and they leave it the moment the
//! connection dies or the server is removed, disabled,
//! or reconfigured. A server that fails to connect is
//! skipped with a recorded status; it never blocks a
//! run and never contributes a tool.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::McpConfig;
use crate::connection::Connection;
use crate::models::{McpServerConfig, McpServerStatus, McpToolInfo};
use crate::store::{self, StoredStatus};

/// The manager over one store folder.
pub struct Manager {
    config: McpConfig,
    servers: Vec<McpServerConfig>,
    statuses: HashMap<String, McpServerStatus>,
    stored: HashMap<String, StoredStatus>,
    connections: HashMap<String, Connection>,
    notices: Vec<String>,
}

impl Manager {
    /// Open the manager on the config's store files.
    /// A persisted failed or auth-blocked outcome seeds
    /// the status map: the last attempt's result stays
    /// on the record until a new attempt replaces it.
    /// A persisted connection does NOT seed: that
    /// connection is gone with its process, and nothing
    /// here claims it.
    pub fn open(config: McpConfig) -> Manager {
        let servers = store::load_servers(&config.servers_file);
        let stored = store::load_stored(&config.status_file);
        let mut statuses = HashMap::new();
        for (name, record) in &stored {
            let seeded = match record.state.as_str() {
                "failed" => Some(McpServerStatus::failed(
                    record.error.clone().unwrap_or_default(),
                )),
                "auth" => Some(McpServerStatus::auth(
                    record.error.clone().unwrap_or_default(),
                )),
                _ => None,
            };
            if let Some(status) = seeded {
                statuses.insert(name.clone(), status);
            }
        }
        Manager {
            config,
            servers,
            statuses,
            stored,
            connections: HashMap::new(),
            notices: Vec::new(),
        }
    }

    /// Record a connection attempt's outcome: the live
    /// status map, plus the persisted record the next
    /// process reads. A failure keeps any earlier
    /// connected-once marker (its timestamp survives);
    /// a success refreshes it.
    fn record_outcome(&mut self, name: &str, status: McpServerStatus) {
        let previous = self.stored.get(name);
        let record = if status.state == "connected" {
            StoredStatus::connected(status.tool_count, now_ms())
        } else {
            StoredStatus {
                tool_count: 0,
                connected_at_ms: previous.map(|p| p.connected_at_ms).unwrap_or(0),
                state: status.state.clone(),
                error: status.error.clone(),
            }
        };
        self.stored.insert(name.to_string(), record);
        let _ = store::save_stored(&self.config.status_file, &self.stored);
        self.statuses.insert(name.to_string(), status);
    }

    /// Drain the notice lines raised since the last
    /// drain: event name and status word only, for the
    /// shell's diag log and Beacon pulse.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    fn note(&mut self, event: &str, status: &str) {
        self.notices.push(format!("mcp: {event} {status}"));
    }

    /// The configured servers, in stored order.
    pub fn servers(&self) -> &[McpServerConfig] {
        &self.servers
    }

    /// One server by name.
    pub fn server(&self, name: &str) -> Option<&McpServerConfig> {
        self.servers.iter().find(|s| s.name == name)
    }

    /// The status Settings shows for one server: the
    /// live one when a connect was attempted in this
    /// manager, otherwise the not_connected status.
    pub fn status_for(&self, name: &str) -> McpServerStatus {
        self.statuses
            .get(name)
            .cloned()
            .unwrap_or_else(McpServerStatus::not_connected)
    }

    /// Add or replace one server by name, persist, and
    /// drop any live connection the old definition had:
    /// a changed definition has not been discovered, so
    /// its old tools stop being claimed at once.
    pub fn add_server(&mut self, server: McpServerConfig) -> Result<(), String> {
        if !self.servers.iter().any(|s| s.name == server.name)
            && self.servers.len() >= self.config.max_servers
        {
            return Err(format!(
                "The MCP server list is full at {} servers (the mcp_max_servers setting). Remove one before adding another.",
                self.config.max_servers
            ));
        }
        self.disconnect(&server.name);
        self.servers.retain(|s| s.name != server.name);
        self.servers.push(server);
        self.persist()
    }

    /// Remove one server, its connection, its status,
    /// and its connected-once marker.
    pub fn remove_server(&mut self, name: &str) -> Result<(), String> {
        self.disconnect(name);
        self.servers.retain(|s| s.name != name);
        self.statuses.remove(name);
        self.stored.remove(name);
        let _ = store::save_stored(&self.config.status_file, &self.stored);
        self.persist()
    }

    /// Flip one server's enabled switch. Disabling drops
    /// its connection and its discovered tools.
    pub fn set_enabled(&mut self, name: &str, enabled: bool) -> Result<(), String> {
        if !enabled {
            self.disconnect(name);
        }
        for server in self.servers.iter_mut() {
            if server.name == name {
                server.enabled = enabled;
            }
        }
        self.persist()
    }

    fn persist(&mut self) -> Result<(), String> {
        store::save_servers(&self.config.servers_file, &self.servers)
    }

    /// Connect one server and run discovery. On success
    /// the connection stays live, the status records the
    /// tool count, and the connected-once marker is
    /// saved. On failure the status records the plain
    /// reason and no tools are claimed.
    pub fn connect_server(&mut self, name: &str) -> Result<usize, String> {
        let Some(server) = self.server(name).cloned() else {
            return Err(format!("No MCP server named '{name}' is configured"));
        };
        if !server.enabled {
            self.statuses.insert(
                name.to_string(),
                McpServerStatus::failed(format!(
                    "MCP server '{name}' is turned off. Turn it on before connecting."
                )),
            );
            return Err(format!("MCP server '{name}' is turned off"));
        }
        if let Some(existing) = self.connections.get(name) {
            if existing.is_alive() {
                return Ok(existing.tools.len());
            }
        }
        self.connections.remove(name);
        self.statuses.insert(
            name.to_string(),
            McpServerStatus {
                state: "connecting".to_string(),
                tool_count: 0,
                error: None,
                needs_auth: false,
            },
        );
        self.note("connect", "started");
        match Connection::connect(&server, &self.config) {
            Ok(connection) => {
                let count = connection.tools.len();
                self.record_outcome(
                    name,
                    McpServerStatus {
                        state: "connected".to_string(),
                        tool_count: count,
                        error: None,
                        needs_auth: false,
                    },
                );
                self.connections.insert(name.to_string(), connection);
                self.note("connect", "connected");
                Ok(count)
            }
            Err(fail) => {
                let status = if fail.needs_auth {
                    McpServerStatus::auth(fail.message.clone())
                } else {
                    McpServerStatus::failed(fail.message.clone())
                };
                self.record_outcome(name, status);
                self.note("connect", if fail.needs_auth { "auth" } else { "failed" });
                Err(fail.message)
            }
        }
    }

    /// Test one server: connect, discover, report, and
    /// disconnect again, so a Test never leaves a stray
    /// process or session behind. Returns the status the
    /// attempt ended in.
    pub fn test_server(&mut self, name: &str) -> McpServerStatus {
        let _ = self.connect_server(name);
        let status = self.status_for(name);
        self.disconnect(name);
        // The recorded status survives the disconnect:
        // it is the answer the Test produced.
        self.statuses.insert(name.to_string(), status.clone());
        status
    }

    /// Connect every enabled server, skipping failures
    /// with a recorded status. Returns how many servers
    /// connected. This is the run-start discovery pass
    /// and the startup reconnect pass alike; the
    /// reconnect policy decides the candidate list for
    /// the startup one.
    pub fn connect_enabled(&mut self) -> usize {
        let names: Vec<String> = self
            .servers
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.name.clone())
            .collect();
        self.connect_named(&names)
    }

    /// Reconnect the stored policy's candidates (enabled
    /// servers that connected successfully before).
    pub fn auto_reconnect(&mut self) -> usize {
        let names: Vec<String> = store::reconnect_candidates(&self.servers, &self.stored)
            .iter()
            .map(|s| s.name.clone())
            .collect();
        self.connect_named(&names)
    }

    fn connect_named(&mut self, names: &[String]) -> usize {
        let mut connected = 0;
        for name in names {
            if self.connect_server(name).is_ok() {
                connected += 1;
            }
        }
        connected
    }

    /// Drop one server's connection and its discovered
    /// tools. The recorded status goes with it, like the
    /// original's disconnect.
    pub fn disconnect(&mut self, name: &str) {
        if let Some(mut connection) = self.connections.remove(name) {
            connection.close();
        }
        self.statuses.remove(name);
    }

    /// Drop every connection.
    pub fn disconnect_all(&mut self) {
        let names: Vec<String> = self.connections.keys().cloned().collect();
        for name in names {
            self.disconnect(&name);
        }
    }

    /// Every discovered tool, as (server name, tool)
    /// pairs, from live connections only. A connection
    /// found dead is dropped first, so its tools stop
    /// being claimed in the same pass that notices.
    pub fn discovered_tools(&mut self) -> Vec<(String, McpToolInfo)> {
        let dead: Vec<String> = self
            .connections
            .iter()
            .filter(|(_, conn)| !conn.is_alive())
            .map(|(name, _)| name.clone())
            .collect();
        for name in &dead {
            self.disconnect(name);
            self.statuses.insert(
                name.clone(),
                McpServerStatus::failed(format!(
                    "MCP server '{name}' is not connected (it exited or crashed). It will be restarted before the next run."
                )),
            );
            self.note("connection", "dead");
        }
        let mut out = Vec::new();
        for (name, conn) in self.connections.iter() {
            for tool in &conn.tools {
                out.push((name.clone(), tool.clone()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.name.cmp(&b.1.name)));
        out
    }

    /// Call one discovered tool on its server's live
    /// connection. Returns (text, is_error). A dead
    /// connection answers with the original's plain
    /// not-connected text and drops the server's tools,
    /// so the model is told to retry on a later run
    /// instead of being handed a fake result.
    pub fn call_tool(
        &mut self,
        server_name: &str,
        tool_name: &str,
        args: &serde_json::Value,
    ) -> (String, bool) {
        let alive = self
            .connections
            .get(server_name)
            .map(|conn| conn.is_alive())
            .unwrap_or(false);
        if !alive {
            self.disconnect(server_name);
            self.statuses.insert(
                server_name.to_string(),
                McpServerStatus::failed(format!(
                    "MCP server '{server_name}' is not connected (it exited or crashed). It will be restarted before the next run."
                )),
            );
            self.note("call", "refused");
            return (
                format!(
                    "MCP server '{server_name}' is not connected (it exited or crashed). It will be restarted before the next run; retry then, or tell the user to check the server configuration in Settings, Connected tools."
                ),
                true,
            );
        }
        self.note("call", "started");
        let result = {
            let conn = self
                .connections
                .get(server_name)
                .expect("checked alive above");
            conn.call_tool(tool_name, args)
        };
        match result {
            Ok((text, is_error)) => {
                self.note("call", if is_error { "error" } else { "ok" });
                (text, is_error)
            }
            Err(fail) => {
                let alive_after = self
                    .connections
                    .get(server_name)
                    .map(|conn| conn.is_alive())
                    .unwrap_or(false);
                if !alive_after {
                    self.disconnect(server_name);
                }
                self.note("call", "failed");
                (fail.message, true)
            }
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_in(dir: &std::path::Path) -> McpConfig {
        McpConfig {
            servers_file: dir.join("mcp-servers.json"),
            status_file: dir.join("mcp-status.json"),
            ..McpConfig::default()
        }
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-mcp-manager-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn unreachable_server_claims_nothing() {
        let dir = temp_dir("unreachable");
        let mut manager = Manager::open(config_in(&dir));
        manager
            .add_server(McpServerConfig {
                name: "gone".to_string(),
                command: String::new(),
                args: Vec::new(),
                env: Vec::new(),
                enabled: true,
                kind: "http".to_string(),
                url: Some("http://127.0.0.1:9/mcp".to_string()),
                headers: Vec::new(),
            })
            .expect("add");
        let result = manager.connect_server("gone");
        assert!(result.is_err());
        let status = manager.status_for("gone");
        assert_eq!(status.state, "failed");
        assert_eq!(status.tool_count, 0);
        assert!(manager.discovered_tools().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_replace_remove_and_disable_persist() {
        let dir = temp_dir("persist");
        let mut manager = Manager::open(config_in(&dir));
        let mut server = McpServerConfig {
            name: "files".to_string(),
            command: "one".to_string(),
            args: Vec::new(),
            env: Vec::new(),
            enabled: true,
            kind: "stdio".to_string(),
            url: None,
            headers: Vec::new(),
        };
        manager.add_server(server.clone()).expect("add");
        server.command = "two".to_string();
        manager.add_server(server).expect("replace");
        assert_eq!(manager.servers().len(), 1);
        assert_eq!(manager.servers()[0].command, "two");
        manager.set_enabled("files", false).expect("disable");
        let reopened = Manager::open(config_in(&dir));
        assert!(!reopened.servers()[0].enabled);
        let mut reopened = reopened;
        reopened.remove_server("files").expect("remove");
        assert!(reopened.servers().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_on_never_connected_server_is_a_plain_refusal() {
        let dir = temp_dir("refusal");
        let mut manager = Manager::open(config_in(&dir));
        let (text, is_error) = manager.call_tool("ghost", "read", &serde_json::json!({}));
        assert!(is_error);
        assert!(text.contains("is not connected"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
