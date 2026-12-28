//! The transports: what carries JSON-RPC lines in both
//! directions for one MCP server. Three implementations
//! of the original's McpTransport, one per server kind:
//! stdio (a child process), Streamable HTTP (one POST
//! per message), and legacy HTTP+SSE (a persistent GET
//! stream in, POSTs out).
//!
//! Every implementation pushes each raw server message
//! into the incoming channel the connection hands it at
//! construction; `send` writes one client message. When
//! the inbound side dies, the channel closes, which is
//! how the connection learns the path is dead.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::config::McpConfig;
use crate::fail::Fail;
use crate::models::McpServerConfig;
use crate::rpc::resource_metadata_from_challenge;
use crate::sse::sse_events;

/// The header that carries the negotiated protocol
/// version on remote requests.
pub const PROTOCOL_VERSION_HEADER: &str = "MCP-Protocol-Version";

/// One transport for one server.
pub trait Transport: Send {
    /// Establish the connection. May fail with an auth
    /// failure for the HTTP transports.
    fn start(&mut self, cwd: &Path) -> Result<(), Fail>;
    /// Write one JSON-RPC message.
    fn send(&mut self, message: &str) -> Result<(), Fail>;
    /// Close the transport. The incoming channel closes
    /// with it or soon after.
    fn close(&mut self);
    /// True while the underlying carrier is alive: the
    /// child process for stdio, always true for the
    /// remote transports once started (their death is
    /// learned from a failed send), like the original.
    fn is_alive(&self) -> bool;
}

/// Build the transport a server config names. The
/// returned transport owns the receiving end the caller
/// drains; construct the connection around it.
pub fn build_transport(
    server: &McpServerConfig,
    config: &McpConfig,
    incoming: Sender<String>,
) -> Result<Box<dyn Transport>, Fail> {
    match server.kind.as_str() {
        "http" => {
            let url = server.url.clone().ok_or_else(|| {
                Fail::new(format!(
                    "MCP server '{}' has no URL configured",
                    server.name
                ))
            })?;
            Ok(Box::new(StreamableHttpTransport::new(
                url,
                server.headers.clone(),
                config,
                incoming,
            )))
        }
        "sse" => {
            let url = server.url.clone().ok_or_else(|| {
                Fail::new(format!(
                    "MCP server '{}' has no URL configured",
                    server.name
                ))
            })?;
            Ok(Box::new(SseLegacyTransport::new(
                url,
                server.headers.clone(),
                config,
                incoming,
            )))
        }
        _ => Ok(Box::new(StdioTransport::new(server.clone(), incoming))),
    }
}

fn http_agent(config: &McpConfig) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(config.http_connect_timeout_ms))
        .timeout_read(Duration::from_millis(config.http_read_timeout_ms))
        .build()
}

// ---------------------------------------------------------------------------
// stdio
// ---------------------------------------------------------------------------

/// Newline-delimited JSON-RPC over a child process's
/// stdin and stdout.
pub struct StdioTransport {
    server_name: String,
    command: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    incoming: Sender<String>,
    child: Option<Arc<Mutex<Child>>>,
    writer: Option<std::io::BufWriter<std::process::ChildStdin>>,
}

impl StdioTransport {
    fn new(server: McpServerConfig, incoming: Sender<String>) -> Self {
        Self {
            server_name: server.name,
            command: server.command,
            args: server.args,
            env: server.env,
            incoming,
            child: None,
            writer: None,
        }
    }

    /// True while the child process runs.
    pub fn process_alive(&self) -> bool {
        match &self.child {
            Some(child) => match child.lock() {
                Ok(mut guard) => matches!(guard.try_wait(), Ok(None)),
                Err(_) => false,
            },
            None => false,
        }
    }
}

impl Transport for StdioTransport {
    fn start(&mut self, cwd: &Path) -> Result<(), Fail> {
        if self.command.is_empty() {
            return Err(Fail::new(format!(
                "MCP server '{}' has no command configured",
                self.server_name
            )));
        }
        let mut cmd = Command::new(&self.command);
        cmd.args(&self.args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (key, value) in &self.env {
            cmd.env(key, value);
        }
        let mut child = cmd.spawn().map_err(|e| {
            Fail::new(format!(
                "Could not start MCP server '{}': {e}. Check the command and that the environment it needs is installed.",
                self.server_name
            ))
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Fail::new("The MCP server child has no stdout"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Fail::new("The MCP server child has no stdin"))?;
        self.writer = Some(std::io::BufWriter::new(stdin));
        let incoming = self.incoming.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if !line.trim().is_empty() && incoming.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            // Dropping the sender closes the channel:
            // the connection learns the path is dead.
        });
        self.child = Some(Arc::new(Mutex::new(child)));
        Ok(())
    }

    fn send(&mut self, message: &str) -> Result<(), Fail> {
        let writer = self.writer.as_mut().ok_or_else(|| {
            Fail::new(format!("MCP server '{}' is not running", self.server_name))
        })?;
        writer
            .write_all(message.as_bytes())
            .and_then(|_| writer.write_all(b"\n"))
            .and_then(|_| writer.flush())
            .map_err(|e| {
                Fail::new(format!(
                    "Writing to MCP server '{}' failed: {e}",
                    self.server_name
                ))
            })
    }

    fn close(&mut self) {
        if let Some(child) = self.child.take() {
            if let Ok(mut guard) = child.lock() {
                let _ = guard.kill();
                let _ = guard.wait();
            }
        }
        self.writer = None;
    }

    fn is_alive(&self) -> bool {
        self.process_alive()
    }
}

// ---------------------------------------------------------------------------
// Streamable HTTP (spec 2025-03-26 and later)
// ---------------------------------------------------------------------------

/// One HTTP POST per JSON-RPC message to the MCP
/// endpoint; replies come back either as a single
/// application/json body or as an SSE stream, both read
/// here. The Mcp-Session-Id issued at initialize is
/// replayed on every later request. Server-initiated
/// messages outside a POST response would need the
/// optional GET SSE stream, which the original does not
/// use either.
pub struct StreamableHttpTransport {
    url: String,
    headers: Vec<(String, String)>,
    protocol_version: String,
    agent: ureq::Agent,
    incoming: Sender<String>,
    session_id: Option<String>,
}

impl StreamableHttpTransport {
    fn new(
        url: String,
        headers: Vec<(String, String)>,
        config: &McpConfig,
        incoming: Sender<String>,
    ) -> Self {
        Self {
            url,
            headers,
            protocol_version: config.remote_protocol_version.clone(),
            agent: http_agent(config),
            incoming,
            session_id: None,
        }
    }
}

impl Transport for StreamableHttpTransport {
    fn start(&mut self, _cwd: &Path) -> Result<(), Fail> {
        Ok(())
    }

    fn send(&mut self, message: &str) -> Result<(), Fail> {
        let mut request = self
            .agent
            .post(&self.url)
            .set("Accept", "application/json, text/event-stream")
            .set(PROTOCOL_VERSION_HEADER, &self.protocol_version)
            .set("Content-Type", "application/json");
        if let Some(session) = &self.session_id {
            request = request.set("Mcp-Session-Id", session);
        }
        for (key, value) in &self.headers {
            request = request.set(key, value);
        }
        let response = match request.send_string(message) {
            Ok(response) => response,
            Err(ureq::Error::Status(401, response)) => {
                let challenge = response.header("WWW-Authenticate").map(str::to_string);
                return Err(Fail::auth(
                    resource_metadata_from_challenge(challenge.as_deref()),
                    "The MCP server requires authorization (HTTP 401).",
                ));
            }
            Err(ureq::Error::Status(code, _)) => {
                return Err(Fail::new(format!("MCP endpoint returned HTTP {code}")));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(Fail::new(format!("MCP endpoint unreachable: {error}")));
            }
        };
        if let Some(session) = response.header("Mcp-Session-Id") {
            self.session_id = Some(session.to_string());
        }
        let content_type = response.header("Content-Type").unwrap_or("").to_string();
        let mut body = String::new();
        if response.into_reader().read_to_string(&mut body).is_err() {
            return Err(Fail::new("Reading the MCP endpoint reply failed"));
        }
        if body.trim().is_empty() {
            // 202 Accepted for notifications: no reply.
            return Ok(());
        }
        if content_type.contains("text/event-stream") {
            for (_, data) in sse_events(&body) {
                let _ = self.incoming.send(data);
            }
        } else {
            let _ = self.incoming.send(body.trim().to_string());
        }
        Ok(())
    }

    fn close(&mut self) {}

    fn is_alive(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------
// HTTP+SSE (the deprecated 2024-11-05 transport)
// ---------------------------------------------------------------------------

/// A persistent GET SSE stream delivers server messages;
/// the first `endpoint` event names the URL client
/// messages are POSTed to.
pub struct SseLegacyTransport {
    url: String,
    headers: Vec<(String, String)>,
    protocol_version: String,
    agent: ureq::Agent,
    incoming: Sender<String>,
    post_url: Arc<Mutex<Option<String>>>,
    closed: Arc<AtomicBool>,
    endpoint_wait_ms: u64,
}

impl SseLegacyTransport {
    fn new(
        url: String,
        headers: Vec<(String, String)>,
        config: &McpConfig,
        incoming: Sender<String>,
    ) -> Self {
        Self {
            url,
            headers,
            protocol_version: config.remote_protocol_version.clone(),
            agent: http_agent(config),
            incoming,
            post_url: Arc::new(Mutex::new(None)),
            closed: Arc::new(AtomicBool::new(false)),
            endpoint_wait_ms: config.handshake_timeout_ms,
        }
    }
}

impl Transport for SseLegacyTransport {
    fn start(&mut self, _cwd: &Path) -> Result<(), Fail> {
        let mut request = self.agent.get(&self.url).set("Accept", "text/event-stream");
        for (key, value) in &self.headers {
            request = request.set(key, value);
        }
        let response = match request.call() {
            Ok(response) => response,
            Err(ureq::Error::Status(401, response)) => {
                let challenge = response.header("WWW-Authenticate").map(str::to_string);
                return Err(Fail::auth(
                    resource_metadata_from_challenge(challenge.as_deref()),
                    "The MCP server requires authorization (HTTP 401).",
                ));
            }
            Err(ureq::Error::Status(code, _)) => {
                return Err(Fail::new(format!("MCP SSE endpoint returned HTTP {code}")));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(Fail::new(format!("MCP endpoint unreachable: {error}")));
            }
        };
        let incoming = self.incoming.clone();
        let post_url = Arc::clone(&self.post_url);
        let closed = Arc::clone(&self.closed);
        let base_url = self.url.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(response.into_reader());
            let mut event: Option<String> = None;
            let mut data = String::new();
            for line in reader.lines() {
                if closed.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                if line.is_empty() {
                    if !data.is_empty() {
                        if event.as_deref() == Some("endpoint") {
                            let resolved = resolve_url(&base_url, data.trim());
                            if let Ok(mut slot) = post_url.lock() {
                                *slot = Some(resolved);
                            }
                        } else {
                            let _ = incoming.send(std::mem::take(&mut data));
                            continue;
                        }
                    }
                    event = None;
                    data = String::new();
                } else if let Some(rest) = line.strip_prefix("event:") {
                    event = Some(rest.trim().to_string());
                } else if let Some(rest) = line.strip_prefix("data:") {
                    if !data.is_empty() {
                        data.push('\n');
                    }
                    data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
                }
            }
        });
        // initialize must not race the endpoint
        // announcement.
        let deadline = std::time::Instant::now() + Duration::from_millis(self.endpoint_wait_ms);
        loop {
            if self
                .post_url
                .lock()
                .map(|slot| slot.is_some())
                .unwrap_or(false)
            {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(Fail::new(
                    "The MCP SSE endpoint did not announce its message endpoint in time",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn send(&mut self, message: &str) -> Result<(), Fail> {
        let target = self
            .post_url
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .ok_or_else(|| Fail::new("MCP server has not announced its message endpoint yet"))?;
        let mut request = self
            .agent
            .post(&target)
            .set(PROTOCOL_VERSION_HEADER, &self.protocol_version)
            .set("Content-Type", "application/json");
        for (key, value) in &self.headers {
            request = request.set(key, value);
        }
        match request.send_string(message) {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(401, response)) => {
                let challenge = response.header("WWW-Authenticate").map(str::to_string);
                Err(Fail::auth(
                    resource_metadata_from_challenge(challenge.as_deref()),
                    "The MCP server requires authorization (HTTP 401).",
                ))
            }
            Err(ureq::Error::Status(code, _)) => {
                Err(Fail::new(format!("MCP endpoint returned HTTP {code}")))
            }
            Err(ureq::Error::Transport(error)) => {
                Err(Fail::new(format!("MCP endpoint unreachable: {error}")))
            }
        }
        // The reply, if any, arrives on the SSE stream.
    }

    fn close(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
    }

    fn is_alive(&self) -> bool {
        !self.closed.load(Ordering::Relaxed)
    }
}

/// Resolve a possibly relative endpoint reference
/// against the SSE stream's URL, the original's
/// URI.resolve rule in plain string terms.
fn resolve_url(base: &str, reference: &str) -> String {
    if reference.starts_with("http://") || reference.starts_with("https://") {
        return reference.to_string();
    }
    let Some(scheme_end) = base.find("://") else {
        return reference.to_string();
    };
    let after_scheme = &base[scheme_end + 3..];
    if let Some(path_start) = after_scheme.find('/') {
        let origin = &base[..scheme_end + 3 + path_start];
        if reference.starts_with('/') {
            return format!("{origin}{reference}");
        }
        let path = &after_scheme[path_start..];
        let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        return format!("{origin}{dir}/{reference}");
    }
    format!("{base}/{reference}")
}

/// The receiving end type every transport writes into,
/// named once so the connection and the transports agree.
pub type Incoming = Receiver<String>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_url_handles_absolute_root_and_relative() {
        assert_eq!(
            resolve_url("https://e.invalid/sse", "https://x.invalid/m"),
            "https://x.invalid/m"
        );
        assert_eq!(
            resolve_url("https://e.invalid/sse", "/messages?session=1"),
            "https://e.invalid/messages?session=1"
        );
        assert_eq!(
            resolve_url("https://e.invalid/a/sse", "messages"),
            "https://e.invalid/a/messages"
        );
    }
}
