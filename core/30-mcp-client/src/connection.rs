//! One MCP connection: a JSON-RPC 2.0 client over any
//! transport, a port of the original's McpConnection.kt.
//! The surface is the minimal one the harness needs:
//! initialize, then tools/list, then tools/call.
//! Server-initiated requests and notifications are
//! ignored, exactly like the original.
//!
//! State is honest by construction: the connection is
//! READY only after the initialize handshake answered
//! and the tools/list round trip returned, and `tools`
//! holds exactly what that round trip said. A server
//! that has not answered has no tools here, so nothing
//! downstream can claim them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::McpConfig;
use crate::fail::Fail;
use crate::models::{McpServerConfig, McpToolInfo};
use crate::rpc::{build_notification, build_request, content_to_text, error_message, parse_tools};
use crate::transport::{build_transport, Transport};

/// Where one connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// The handshake is in flight.
    Connecting,
    /// Initialize answered and tools are discovered.
    Ready,
    /// Closed, crashed, or never finished connecting.
    Dead,
}

/// One live connection to one MCP server.
pub struct Connection {
    /// The configured server's name.
    pub server_name: String,
    config: McpServerConfig,
    mcp_config: McpConfig,
    transport: Arc<Mutex<Box<dyn Transport>>>,
    pending: Arc<Mutex<HashMap<i64, Sender<Value>>>>,
    next_id: AtomicI64,
    state: Arc<Mutex<ConnectionState>>,
    /// The tools the discovery round trip returned.
    pub tools: Vec<McpToolInfo>,
}

impl Connection {
    /// Establish the transport, complete the initialize
    /// handshake, and discover tools. Any failure closes
    /// what was started and returns the failure; a
    /// connection that comes back from here is READY and
    /// its `tools` are real.
    pub fn connect(server: &McpServerConfig, mcp_config: &McpConfig) -> Result<Connection, Fail> {
        let (tx, rx): (Sender<String>, Receiver<String>) = channel();
        let transport: Arc<Mutex<Box<dyn Transport>>> =
            Arc::new(Mutex::new(build_transport(server, mcp_config, tx)?));
        let state = Arc::new(Mutex::new(ConnectionState::Connecting));
        let pending: Arc<Mutex<HashMap<i64, Sender<Value>>>> = Arc::new(Mutex::new(HashMap::new()));
        let reader_state = Arc::clone(&state);
        let reader_pending = Arc::clone(&pending);
        std::thread::spawn(move || {
            route_incoming(rx, reader_pending);
            if let Ok(mut guard) = reader_state.lock() {
                if *guard == ConnectionState::Ready || *guard == ConnectionState::Connecting {
                    *guard = ConnectionState::Dead;
                }
            }
        });
        let mut connection = Connection {
            server_name: server.name.clone(),
            config: server.clone(),
            mcp_config: mcp_config.clone(),
            transport,
            pending,
            next_id: AtomicI64::new(1),
            state,
            tools: Vec::new(),
        };
        // Start through the shared handle so the reader
        // and the writer see the one transport instance.
        let started = connection
            .transport
            .lock()
            .map_err(|_| Fail::new("The MCP transport lock is poisoned"))
            .and_then(|mut guard| guard.start(&mcp_config.cwd));
        if let Err(fail) = started {
            connection.close();
            return Err(fail);
        }
        let handshake = Duration::from_millis(mcp_config.handshake_timeout_ms);
        let protocol = if server.is_remote() {
            mcp_config.remote_protocol_version.clone()
        } else {
            mcp_config.stdio_protocol_version.clone()
        };
        let init = connection.rpc(
            "initialize",
            &json!({
                "protocolVersion": protocol,
                "capabilities": {},
                "clientInfo": {
                    "name": mcp_config.client_name,
                    "version": mcp_config.client_version,
                },
            }),
            handshake,
        );
        let init = match init {
            Ok(value) => value,
            Err(mut fail) => {
                if fail.message.contains("timed out") {
                    fail = Fail::new(format!(
                        "MCP server '{}' did not finish the initialize handshake within {}ms. Check that the command or endpoint is a working MCP server.",
                        server.name, mcp_config.handshake_timeout_ms
                    ));
                }
                connection.close();
                return Err(fail);
            }
        };
        if let Some(message) = error_message(&init) {
            connection.close();
            return Err(Fail::new(format!("MCP initialize failed: {message}")));
        }
        let _ = connection.notify("notifications/initialized");
        let listed = match connection.rpc("tools/list", &json!({}), handshake) {
            Ok(value) => value,
            Err(fail) => {
                connection.close();
                return Err(fail);
            }
        };
        if let Some(message) = error_message(&listed) {
            connection.close();
            return Err(Fail::new(format!("MCP tools/list failed: {message}")));
        }
        connection.tools = parse_tools(listed.get("result"));
        if let Ok(mut guard) = connection.state.lock() {
            *guard = ConnectionState::Ready;
        }
        Ok(connection)
    }

    /// The connection's state word.
    pub fn state(&self) -> ConnectionState {
        self.state
            .lock()
            .map(|guard| *guard)
            .unwrap_or(ConnectionState::Dead)
    }

    /// True only while READY and the carrier is alive.
    pub fn is_alive(&self) -> bool {
        if self.state() != ConnectionState::Ready {
            return false;
        }
        if self.config.is_remote() {
            return true;
        }
        self.transport
            .lock()
            .map(|guard| guard.is_alive())
            .unwrap_or(false)
    }

    /// Call one tool by its original (wire) name. Returns
    /// the concatenated text content and the server's
    /// isError flag; transport and protocol failures come
    /// back as a Fail.
    pub fn call_tool(&self, tool_name: &str, args: &Value) -> Result<(String, bool), Fail> {
        let timeout = Duration::from_millis(self.mcp_config.call_timeout_ms);
        let resp = self.rpc(
            "tools/call",
            &json!({"name": tool_name, "arguments": args}),
            timeout,
        );
        let resp = match resp {
            Ok(value) => value,
            Err(mut fail) => {
                if fail.message.contains("timed out") {
                    fail = Fail::new(format!(
                        "MCP tool '{tool_name}' on '{}' timed out after {}ms",
                        self.server_name, self.mcp_config.call_timeout_ms
                    ));
                }
                return Err(fail);
            }
        };
        if let Some(message) = error_message(&resp) {
            return Err(Fail::new(format!("MCP tools/call failed: {message}")));
        }
        let result = resp.get("result").ok_or_else(|| {
            Fail::new(format!(
                "MCP server '{}' returned no result for '{tool_name}'",
                self.server_name
            ))
        })?;
        let is_error = result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut text = content_to_text(result.get("content"));
        let cap = self.mcp_config.result_max_chars;
        if text.chars().count() > cap {
            let kept: String = text.chars().take(cap).collect();
            text = format!("{kept}\n[Result cut at {cap} chars by the MCP result cap setting.]");
        }
        Ok((text, is_error))
    }

    /// Close the connection and its transport.
    pub fn close(&mut self) {
        if let Ok(mut guard) = self.state.lock() {
            *guard = ConnectionState::Dead;
        }
        if let Ok(mut guard) = self.transport.lock() {
            guard.close();
        }
    }

    fn rpc(&self, method: &str, params: &Value, timeout: Duration) -> Result<Value, Fail> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel::<Value>();
        if let Ok(mut guard) = self.pending.lock() {
            guard.insert(id, tx);
        }
        let line = build_request(id, method, params);
        let sent = self
            .transport
            .lock()
            .map_err(|_| Fail::new("The MCP transport lock is poisoned"))
            .and_then(|mut guard| guard.send(&line));
        if let Err(fail) = sent {
            if let Ok(mut guard) = self.pending.lock() {
                guard.remove(&id);
            }
            return Err(fail);
        }
        match rx.recv_timeout(timeout) {
            Ok(value) => Ok(value),
            Err(error) => {
                if let Ok(mut guard) = self.pending.lock() {
                    guard.remove(&id);
                }
                if matches!(error, std::sync::mpsc::RecvTimeoutError::Disconnected) {
                    Err(Fail::new(format!(
                        "MCP server '{}' closed the connection during {method}",
                        self.server_name
                    )))
                } else {
                    Err(Fail::new(format!(
                        "MCP {method} timed out after {}ms",
                        timeout.as_millis()
                    )))
                }
            }
        }
    }

    fn notify(&self, method: &str) -> Result<(), Fail> {
        let line = build_notification(method);
        self.transport
            .lock()
            .map_err(|_| Fail::new("The MCP transport lock is poisoned"))
            .and_then(|mut guard| guard.send(&line))
    }
}

/// Route raw inbound lines to the pending calls they
/// answer. Server-initiated requests and notifications
/// carry a method and are ignored; only responses (id
/// plus result or error) complete a pending call.
fn route_incoming(rx: Receiver<String>, pending: Arc<Mutex<HashMap<i64, Sender<Value>>>>) {
    while let Ok(line) = rx.recv() {
        let Ok(obj) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if obj.get("method").is_some() {
            continue;
        }
        let Some(id) = obj.get("id").and_then(|v| v.as_i64()) else {
            continue;
        };
        let sender = pending.lock().ok().and_then(|mut guard| guard.remove(&id));
        if let Some(sender) = sender {
            let _ = sender.send(obj);
        }
    }
    // The channel closed: fail every pending call by
    // dropping its sender, so a waiter wakes with a
    // disconnect instead of waiting out its timeout.
    if let Ok(mut guard) = pending.lock() {
        guard.clear();
    }
}
