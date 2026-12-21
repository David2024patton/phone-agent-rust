//! Live proof driver for the Phase 5 agent loop.
//!
//! Drives a real `AgentSession` against the Kilo free door
//! (keyless) from this machine: the session decides, this
//! driver only carries out its actions over HTTP and reports
//! outcomes back, the same split the phone shell uses through
//! the JNI surface. The prompt asks the model to use a
//! `device_status` tool. The tool is offered in the request
//! body so the model can call it, but the session's registry
//! is the honest empty one, so the call comes back with the
//! "no tools are connected yet" result and the model must
//! answer without it. That is the Phase 5 contract, exercised
//! end to end against a live door.
//!
//! Run with: cargo run -p pa-agent-loop --example kilo_live
//! Prints every action and report so the run trail is visible.

use std::io::Read;
use std::time::{Duration, Instant};

use pa_agent_loop::AgentSession;
use pa_cloud_brain::StreamSession;
use pa_config::Settings;
use serde_json::{json, Value};

const DOOR: &str = "https://api.kilo.ai/api/gateway/chat/completions";
const MODEL: &str = "kilo-auto/free";
const STEP_MAX_TOKENS: u32 = 1024;
const HTTP_TIMEOUT_SECS: u64 = 180;

fn tool_defs() -> Value {
    json!([{
        "type": "function",
        "function": {
            "name": "device_status",
            "description": "Report the current battery level and free storage of this device.",
            "parameters": {"type": "object", "properties": {}}
        }
    }])
}

/// One streamed call to the door. Returns the report JSON the
/// session expects: ok, text, tool calls, finish reason,
/// usage when the door sent it, and the wall-clock duration.
fn call_door(messages: &Value, max_tokens: u32, with_tools: bool) -> Value {
    let mut body = json!({
        "model": MODEL,
        "messages": messages,
        "stream": true,
        "max_tokens": max_tokens,
    });
    if with_tools {
        body["tools"] = tool_defs();
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build();
    let started = Instant::now();
    let response = agent
        .post(DOOR)
        .set("Content-Type", "application/json")
        .send_string(&body.to_string());
    let mut session = StreamSession::new();
    let mut text = String::new();
    match response {
        Ok(resp) => {
            let mut reader = resp.into_reader();
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => text.push_str(&session.feed(&buf[..n])),
                    Err(e) => {
                        return json!({
                            "ok": false,
                            "text": text,
                            "error_code": "network",
                            "error_message": format!("stream read failed: {e}"),
                            "duration_ms": started.elapsed().as_millis() as u64,
                        });
                    }
                }
            }
            text.push_str(&session.finish());
            let calls: Vec<Value> = session
                .tool_calls()
                .iter()
                .map(|c| json!({"id": c.id, "name": c.name, "arguments": c.arguments}))
                .collect();
            let mut report = json!({
                "ok": true,
                "text": text,
                "thought": session.thought(),
                "tool_calls": calls,
                "finish_reason": session.finish_reason().unwrap_or("stop"),
                "duration_ms": started.elapsed().as_millis() as u64,
            });
            if let Some((prompt, completion, total)) = session.usage() {
                report["usage"] = json!({
                    "prompt": prompt, "completion": completion, "total": total
                });
            }
            report
        }
        Err(ureq::Error::Status(code, resp)) => {
            let detail = resp.into_string().unwrap_or_default();
            json!({
                "ok": false,
                "text": "",
                "error_code": if code == 429 { "limit" } else { "http" },
                "error_message": format!("the door answered HTTP {code}: {detail}"),
                "duration_ms": started.elapsed().as_millis() as u64,
            })
        }
        Err(e) => json!({
            "ok": false,
            "text": "",
            "error_code": "network",
            "error_message": format!("the call failed: {e}"),
            "duration_ms": started.elapsed().as_millis() as u64,
        }),
    }
}

fn print_trail(action: &Value) {
    if let Some(trail) = action.get("trail").and_then(Value::as_array) {
        for line in trail {
            if let Some(text) = line.as_str() {
                println!("  trail: {text}");
            }
        }
    }
}

fn print_tool_results(action: &Value) {
    if let Some(messages) = action.get("messages").and_then(Value::as_array) {
        for message in messages {
            if message.get("role").and_then(Value::as_str) == Some("tool") {
                if let Some(content) = message.get("content").and_then(Value::as_str) {
                    println!("  tool result fed back: {content}");
                }
            }
        }
    }
}

fn main() {
    let begin = json!({
        "mode": "act",
        "brain_class": "free",
        "window_tokens": 256_000,
        "messages": [{
            "role": "user",
            "content": "Use the device_status tool to check this device, then tell me in one or two sentences what the tool reported."
        }],
        "identity": "",
        "environment": "Sun, Dec 20, 2026 · Code · live proof driver on the build VM · kilo-auto/free",
        "skills_index": "",
        "tool_families": [{"name": "device", "tokens": 40}],
        "memory_recall_tokens": 0,
        "perception_tokens": 0,
        "plan_auto_approved": false
    });
    let settings = Settings::default();
    let (mut session, first) = AgentSession::begin(&begin.to_string(), &settings);
    let mut action: Value = serde_json::from_str(&first).expect("begin action parses");
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(
            guard <= 24,
            "driver guard tripped; the session did not settle"
        );
        let kind = action
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        println!("ACTION {kind}");
        print_trail(&action);
        match kind.as_str() {
            "call_model" => {
                print_tool_results(&action);
                let step = action.get("step").and_then(Value::as_u64).unwrap_or(0);
                let messages = action.get("messages").cloned().unwrap_or(json!([]));
                let report = call_door(&messages, STEP_MAX_TOKENS, true);
                println!(
                    "  step {step} report: ok={} tool_calls={} finish={} text={:?}",
                    report["ok"],
                    report
                        .get("tool_calls")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len),
                    report["finish_reason"],
                    report["text"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(160)
                        .collect::<String>()
                );
                let next = session.report(&report.to_string());
                action = serde_json::from_str(&next).expect("report action parses");
            }
            "compact" => {
                let messages = action.get("messages").cloned().unwrap_or(json!([]));
                let cap = action
                    .get("max_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(512) as u32;
                let report = call_door(&messages, cap, false);
                let outcome = json!({
                    "ok": report["ok"],
                    "summary_text": report["text"],
                    "finish_reason": report["finish_reason"]
                });
                let next = session.report_compaction(&outcome.to_string());
                action = serde_json::from_str(&next).expect("compaction action parses");
            }
            "reroute" => {
                println!(
                    "  reroute ({}): {}",
                    action["class"],
                    action["message"].as_str().unwrap_or("")
                );
                let messages = action.get("messages").cloned().unwrap_or(json!([]));
                let report = call_door(&messages, STEP_MAX_TOKENS, false);
                let next = session.report(&report.to_string());
                action = serde_json::from_str(&next).expect("reroute report parses");
            }
            "await_plan_approval" => {
                println!("  plan offered:\n{}", action["plan_text"]);
                let next = session.command(&json!({"command": "approve_plan"}).to_string());
                action = serde_json::from_str(&next).expect("approve answer parses");
            }
            "finished" => {
                println!("FINISHED state={}", action["state"]);
                println!("report: {}", action["report"]);
                println!("final text: {}", action["text"]);
                println!("steps used: {}", action["steps_used"]);
                println!("verification: {}", action["verification"]);
                break;
            }
            "failed" => {
                println!(
                    "FAILED class={} message={}",
                    action["class"], action["message"]
                );
                break;
            }
            other => {
                println!("driver does not know action {other}; stopping");
                break;
            }
        }
    }
}
