//! Persistence for the MCP family: the configured
//! server list and the per-server outcome records
//! (connected-once markers plus the last attempt's
//! failure or auth state), both plain JSON files
//! under the app files dir, written atomically (tmp
//! file, then rename) like the original's stores.
//!
//! The reconnect policy is the original's, pure: at
//! startup, reconnect exactly the enabled app-side
//! servers that connected successfully before. A past
//! failure never disqualifies a server; networks come
//! up after the app does, and a fresh attempt each
//! launch is the whole point.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::models::McpServerConfig;

/// The persisted record of a server's last connection
/// outcome. A successful connection leaves a marker
/// (connected_at_ms set) that the reconnect policy
/// reads; a failed or auth-blocked attempt leaves its
/// state and error here too, so the settings screen
/// can show what the last attempt actually did after
/// the process that ran it is gone. A failure record
/// alone (connected_at_ms 0) is NOT a connected-once
/// marker and never makes a server a reconnect
/// candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredStatus {
    /// How many tools discovery returned at that
    /// connection (0 when the last attempt failed).
    pub tool_count: usize,
    /// When it last connected, in unix milliseconds;
    /// 0 when it has never connected.
    pub connected_at_ms: i64,
    /// The state the last attempt ended in:
    /// "connected", "failed", or "auth". Empty in
    /// records written before outcomes were kept,
    /// which were all successful connections.
    #[serde(default)]
    pub state: String,
    /// The last attempt's error text, when it failed.
    #[serde(default)]
    pub error: Option<String>,
}

impl StoredStatus {
    /// A record for a successful connection.
    pub fn connected(tool_count: usize, at_ms: i64) -> StoredStatus {
        StoredStatus {
            tool_count,
            connected_at_ms: at_ms,
            state: "connected".to_string(),
            error: None,
        }
    }

    /// True when this record marks a past successful
    /// connection (the reconnect policy's test).
    pub fn was_connected(&self) -> bool {
        self.connected_at_ms > 0
    }
}

/// The servers to reconnect at startup: enabled and
/// previously connected.
pub fn reconnect_candidates(
    servers: &[McpServerConfig],
    stored: &HashMap<String, StoredStatus>,
) -> Vec<McpServerConfig> {
    servers
        .iter()
        .filter(|server| {
            server.enabled
                && stored
                    .get(&server.name)
                    .map(|record| record.was_connected())
                    .unwrap_or(false)
        })
        .cloned()
        .collect()
}

/// Load the server list. A missing or unreadable file
/// reads as an empty list, never a guess.
pub fn load_servers(path: &Path) -> Vec<McpServerConfig> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Save the server list atomically.
pub fn save_servers(path: &Path, servers: &[McpServerConfig]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(servers)
        .map_err(|e| format!("Encoding the MCP server list failed: {e}"))?;
    write_atomic(path, &text)
}

/// Load the per-server outcome records.
pub fn load_stored(path: &Path) -> HashMap<String, StoredStatus> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Save the per-server outcome records atomically.
pub fn save_stored(path: &Path, stored: &HashMap<String, StoredStatus>) -> Result<(), String> {
    let text = serde_json::to_string(stored)
        .map_err(|e| format!("Encoding the MCP status markers failed: {e}"))?;
    write_atomic(path, &text)
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Creating the MCP store folder failed: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("Writing the MCP store failed: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Saving the MCP store failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, enabled: bool) -> McpServerConfig {
        McpServerConfig {
            name: name.to_string(),
            command: "run".to_string(),
            args: Vec::new(),
            env: Vec::new(),
            enabled,
            kind: "stdio".to_string(),
            url: None,
            headers: Vec::new(),
        }
    }

    #[test]
    fn candidates_are_enabled_and_previously_connected() {
        let servers = vec![server("a", true), server("b", true), server("c", false)];
        let mut stored = HashMap::new();
        stored.insert("a".to_string(), StoredStatus::connected(2, 5));
        stored.insert("c".to_string(), StoredStatus::connected(1, 6));
        // A failure record alone never makes a server
        // a candidate: it never connected.
        stored.insert(
            "b".to_string(),
            StoredStatus {
                tool_count: 0,
                connected_at_ms: 0,
                state: "failed".to_string(),
                error: Some("nope".to_string()),
            },
        );
        let picked = reconnect_candidates(&servers, &stored);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].name, "a");
    }

    #[test]
    fn old_status_records_load_as_connections() {
        // Records written before outcomes were kept
        // carry no state field; they were all
        // successful connections.
        let text = r#"{"a": {"tool_count": 3, "connected_at_ms": 9}}"#;
        let stored: HashMap<String, StoredStatus> = serde_json::from_str(text).expect("parse");
        assert!(stored["a"].was_connected());
        assert_eq!(stored["a"].tool_count, 3);
    }

    #[test]
    fn round_trip_through_a_temp_folder() {
        let dir = std::env::temp_dir().join(format!("pa-mcp-store-test-{}", std::process::id()));
        let path = dir.join("mcp-servers.json");
        let servers = vec![server("a", true)];
        save_servers(&path, &servers).expect("save");
        assert_eq!(load_servers(&path), servers);
        let missing = dir.join("nope.json");
        assert!(load_servers(&missing).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
