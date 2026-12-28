//! End-to-end proof against a local stub MCP server:
//! a real socket, a real initialize handshake, a real
//! tools/list discovery, and a real tools/call round
//! trip, plus the honesty checks (an unreachable server
//! claims nothing, and a 401 server claims nothing).
//! The stub speaks just enough Streamable HTTP MCP to
//! answer those three methods.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use pa_mcp_client::{Manager, McpConfig, McpServerConfig};
use serde_json::{json, Value};

fn read_request(stream: &mut std::net::TcpStream) -> (String, String) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone"));
    let mut content_length = 0usize;
    let mut first_line = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("header line");
        if first_line.is_empty() {
            first_line = line.clone();
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(value) = trimmed.to_lowercase().strip_prefix("content-length:") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).expect("body");
    (first_line, String::from_utf8_lossy(&body).to_string())
}

fn respond(stream: &mut std::net::TcpStream, status: &str, body: &str, extra: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).expect("write reply");
    stream.flush().expect("flush");
}

/// Start the stub. `mode` is "ok" or "auth".
fn start_stub(mode: &'static str) -> (String, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    std::thread::spawn(move || {
        listener.set_nonblocking(true).expect("nonblocking");
        while !stop_thread.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                    let (_, body) = read_request(&mut stream);
                    if mode == "auth" {
                        respond(
                            &mut stream,
                            "401 Unauthorized",
                            "",
                            "WWW-Authenticate: Bearer resource_metadata=\"https://stub.invalid/meta\"\r\n",
                        );
                        continue;
                    }
                    let request: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    let id = request.get("id").cloned().unwrap_or(Value::Null);
                    let method = request
                        .get("method")
                        .and_then(|m| m.as_str())
                        .unwrap_or("")
                        .to_string();
                    match method.as_str() {
                        "initialize" => {
                            let reply = json!({
                                "jsonrpc": "2.0", "id": id,
                                "result": {"protocolVersion": "2025-06-18", "capabilities": {}, "serverInfo": {"name": "stub", "version": "1"}}
                            });
                            respond(
                                &mut stream,
                                "200 OK",
                                &reply.to_string(),
                                "Mcp-Session-Id: stub-session\r\n",
                            );
                        }
                        "notifications/initialized" => {
                            respond(&mut stream, "202 Accepted", "", "");
                        }
                        "tools/list" => {
                            let reply = json!({
                                "jsonrpc": "2.0", "id": id,
                                "result": {"tools": [
                                    {"name": "echo", "description": "Echoes its text argument", "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}},
                                    {"name": "failer", "description": "Always errors", "inputSchema": {"type": "object", "properties": {}}}
                                ]}
                            });
                            respond(&mut stream, "200 OK", &reply.to_string(), "");
                        }
                        "tools/call" => {
                            let name = request
                                .get("params")
                                .and_then(|p| p.get("name"))
                                .and_then(|n| n.as_str())
                                .unwrap_or("")
                                .to_string();
                            let (text, is_error) = if name == "echo" {
                                let text = request
                                    .get("params")
                                    .and_then(|p| p.get("arguments"))
                                    .and_then(|a| a.get("text"))
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                (format!("echo: {text}"), false)
                            } else {
                                ("the stub refused".to_string(), true)
                            };
                            let reply = json!({
                                "jsonrpc": "2.0", "id": id,
                                "result": {"content": [{"type": "text", "text": text}], "isError": is_error}
                            });
                            respond(&mut stream, "200 OK", &reply.to_string(), "");
                        }
                        _ => {
                            respond(&mut stream, "200 OK", "{}", "");
                        }
                    }
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    });
    (format!("http://127.0.0.1:{port}/mcp"), stop)
}

fn manager_with(url: &str, tag: &str) -> (Manager, McpConfig, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("pa-mcp-stub-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let config = McpConfig {
        servers_file: dir.join("mcp-servers.json"),
        status_file: dir.join("mcp-status.json"),
        handshake_timeout_ms: 5_000,
        call_timeout_ms: 5_000,
        http_connect_timeout_ms: 2_000,
        http_read_timeout_ms: 5_000,
        ..McpConfig::default()
    };
    let mut manager = Manager::open(config.clone());
    manager
        .add_server(McpServerConfig {
            name: "stub".to_string(),
            command: String::new(),
            args: Vec::new(),
            env: Vec::new(),
            enabled: true,
            kind: "http".to_string(),
            url: Some(url.to_string()),
            headers: Vec::new(),
        })
        .expect("add server");
    (manager, config, dir)
}

#[test]
fn discovery_lists_tools_and_a_call_round_trips() {
    let (url, stop) = start_stub("ok");
    let (mut manager, config, dir) = manager_with(&url, "roundtrip");
    let count = manager.connect_server("stub").expect("connect");
    assert_eq!(count, 2);
    let status = manager.status_for("stub");
    assert_eq!(status.state, "connected");
    assert_eq!(status.tool_count, 2);

    let definitions = pa_mcp_client::tool_definitions(&mut manager, &config);
    let names: Vec<String> = definitions
        .as_array()
        .expect("array")
        .iter()
        .map(|row| row["function"]["name"].as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(names, vec!["mcp__stub__echo", "mcp__stub__failer"]);

    let ok = pa_mcp_client::run_tool(
        &mut manager,
        &config,
        "mcp__stub__echo",
        &json!({"text": "hello"}),
    );
    assert!(!ok.is_error, "echo call failed: {}", ok.text);
    assert_eq!(ok.text, "echo: hello");
    assert_eq!(ok.proof, "executed");

    let err = pa_mcp_client::run_tool(&mut manager, &config, "mcp__stub__failer", &json!({}));
    assert!(err.is_error);
    assert_eq!(err.text, "the stub refused");

    let unknown =
        pa_mcp_client::run_tool(&mut manager, &config, "mcp__stub__not_a_tool", &json!({}));
    assert!(unknown.is_error);
    assert_eq!(unknown.proof, "refused");

    stop.store(true, Ordering::Relaxed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auth_server_claims_nothing() {
    let (url, stop) = start_stub("auth");
    let (mut manager, _config, dir) = manager_with(&url, "auth");
    let result = manager.connect_server("stub");
    assert!(result.is_err());
    let status = manager.status_for("stub");
    assert_eq!(status.state, "auth");
    assert!(status.needs_auth);
    assert_eq!(status.tool_count, 0);
    assert!(manager.discovered_tools().is_empty());
    stop.store(true, Ordering::Relaxed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_test_outcome_survives_a_fresh_manager() {
    // Nothing listens on this port: the Test fails, and
    // a manager opened later on the same store files
    // (the settings screen's shape) still reports the
    // failure instead of "not connected yet", while
    // claiming no tools and no reconnect candidacy.
    let (mut manager, config, dir) = manager_with("http://127.0.0.1:1/x", "gone");
    let status = manager.test_server("stub");
    assert_eq!(status.state, "failed");
    assert_eq!(status.tool_count, 0);

    let mut fresh = Manager::open(config);
    let status = fresh.status_for("stub");
    assert_eq!(status.state, "failed");
    assert!(status.error.is_some());
    assert!(fresh.discovered_tools().is_empty());
    // A failure record is not a connected-once marker:
    // the startup reconnect pass leaves it alone and
    // the recorded failure stands.
    assert_eq!(fresh.auto_reconnect(), 0);
    assert_eq!(fresh.status_for("stub").state, "failed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_server_reports_and_disconnects() {
    let (url, stop) = start_stub("ok");
    let (mut manager, _config, dir) = manager_with(&url, "test");
    let status = manager.test_server("stub");
    assert_eq!(status.state, "connected");
    assert_eq!(status.tool_count, 2);
    // The Test leaves nothing connected behind it.
    assert!(manager.discovered_tools().is_empty());
    stop.store(true, Ordering::Relaxed);
    let _ = std::fs::remove_dir_all(&dir);
}
