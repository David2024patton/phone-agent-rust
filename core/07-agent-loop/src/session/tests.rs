//! Session tests: a scripted fake provider harness. The
//! test holds a Vec of canned report_json strings, pops
//! them in order while it drives begin / report /
//! report_compaction / command, and asserts the action
//! sequence the shell would see.

use super::*;
use crate::registry::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry, NO_TOOLS_TEXT};
use pa_config::ContextCaps;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn local_caps() -> ContextCaps {
    ContextCaps {
        identity: 400,
        environment: 75,
        skills_index: 150,
        tool_family: 1200,
        memory_recall: 250,
        playbook: 1000,
        workspace_notes: 500,
        perception: 300,
        reserve_conversation: 100,
        reserve_answer: 100,
    }
}

fn settings() -> Settings {
    Settings {
        agent_loop_enabled: true,
        agent_max_steps: 10,
        agent_turn_token_budget: 100_000,
        agent_circle_threshold: 3,
        chat_tool_call_grouping: true,
        compaction_enabled: true,
        compaction_trigger_fraction: 0.8,
        compaction_summary_max_tokens: 512,
        // The test windows are small fakes (4,096 tokens),
        // under which the original's minimum input floor
        // would refuse compaction outright; the named
        // floor is lowered here so the fake windows can
        // still compact. Production keeps the original's
        // 1,024.
        compaction_min_input_chars: 256,
        compaction_keep_recent_messages: 2,
        plan_mode_enabled: true,
        dual_planning_enabled: false,
        context_caps: vec![
            ("local".to_owned(), local_caps()),
            ("cloud".to_owned(), local_caps()),
            ("free".to_owned(), local_caps()),
        ],
        ..Default::default()
    }
}

/// The scripted harness: canned reports popped in order.
struct Script {
    reports: VecDeque<String>,
}

impl Script {
    fn new(reports: Vec<String>) -> Script {
        Script {
            reports: reports.into(),
        }
    }

    fn report(&mut self, session: &mut AgentSession) -> Value {
        let canned = self.reports.pop_front().expect("script ran out of reports");
        parse(&session.report(&canned))
    }
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

fn begin_json(mode: &str, messages: Value) -> String {
    serde_json::json!({
        "mode": mode,
        "brain_class": "local",
        "window_tokens": 4096,
        "messages": messages,
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "skills: none listed",
        "tool_families": [],
        "plan_auto_approved": false,
    })
    .to_string()
}

fn begin(settings: &Settings, mode: &str, messages: Value) -> (AgentSession, Value) {
    let (s, json) = AgentSession::begin(&begin_json(mode, messages), settings);
    (s, parse(&json))
}

fn text_outcome(text: &str) -> String {
    serde_json::json!({
        "ok": true,
        "text": text,
        "thought": false,
        "tool_calls": [],
        "finish_reason": "stop",
        "error_code": "",
        "error_message": "",
        "usage": {"prompt": 10, "completion": 5, "total": 15},
        "duration_ms": 5,
    })
    .to_string()
}

fn tool_outcome(calls: Vec<Value>) -> String {
    serde_json::json!({
        "ok": true,
        "text": "",
        "thought": false,
        "tool_calls": calls,
        "finish_reason": "tool_calls",
        "error_code": "",
        "error_message": "",
        "usage": {"prompt": 10, "completion": 5, "total": 15},
        "duration_ms": 5,
    })
    .to_string()
}

fn call(id: &str, name: &str, arguments: &str) -> Value {
    serde_json::json!({ "id": id, "name": name, "arguments": arguments })
}

fn command(session: &mut AgentSession, name: &str) -> Value {
    parse(&session.command(&serde_json::json!({ "command": name, "note": "" }).to_string()))
}

fn trail_text(v: &Value) -> String {
    v["trail"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn lifecycle_pause_during_a_tool_step_resume_then_stop() {
    let settings = settings();
    let (mut s, first) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    );
    assert_eq!(first["action"], "call_model");
    assert_eq!(first["step"], 1);
    assert_eq!(first["phase"], "executing");
    assert_eq!(first["state"], "running");
    assert_eq!(
        first["pulses"],
        serde_json::json!(["agent_run_started", "agent_step"])
    );
    assert!(s.last_assembly().is_some());
    assert_eq!(s.state(), RunState::Running);

    // Pause while step 1 is in flight: only a promise.
    let d = command(&mut s, "pause");
    assert_eq!(d["action"], "state");
    assert_eq!(d["pause_pending"], true);
    assert_eq!(s.state(), RunState::Running);

    // The step lands with tool calls; instead of the next
    // call_model, the answer is paused and the action held.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "paused");
    assert_eq!(d["state"], "paused");
    assert_eq!(s.state(), RunState::Paused);
    assert_eq!(d["tool_events"].as_array().unwrap().len(), 1);

    // Resume re-emits the held call_model for step 2.
    let d = command(&mut s, "resume");
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 2);
    assert_eq!(s.state(), RunState::Running);

    // Stop while step 2 is in flight: abort the step.
    let d = command(&mut s, "stop");
    assert_eq!(d["action"], "abort_step");
    assert_eq!(d["state"], "stopped");
    assert_eq!(s.state(), RunState::Stopped);

    // A late report is answered with the stopped action
    // and changes nothing.
    let d = parse(&s.report(&text_outcome("too late")));
    assert_eq!(d["action"], "stopped");
    assert_eq!(s.state(), RunState::Stopped);
}

#[test]
fn loop_tool_calls_feed_back_and_finish_with_groups() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "look things up" }]),
    );
    let mut script = Script::new(vec![
        tool_outcome(vec![
            call("c1", "read", "{\"a\":1}"),
            call("c2", "write", "{\"b\":2}"),
        ]),
        text_outcome("all done"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 2);
    let messages = d["messages"].as_array().unwrap();
    // The assistant message carries the calls untouched,
    // then one tool message per call with the no-tools text.
    let assistant = messages
        .iter()
        .find(|m| m["role"] == "assistant")
        .expect("assistant message");
    assert_eq!(assistant["tool_calls"].as_array().unwrap().len(), 2);
    let tool_messages: Vec<&Value> = messages.iter().filter(|m| m["role"] == "tool").collect();
    assert_eq!(tool_messages.len(), 2);
    assert_eq!(tool_messages[0]["tool_call_id"], "c1");
    assert_eq!(tool_messages[1]["tool_call_id"], "c2");
    for m in &tool_messages {
        assert_eq!(m["content"], NO_TOOLS_TEXT);
    }
    assert_eq!(d["tool_events"].as_array().unwrap().len(), 2);
    assert_eq!(d["tool_events"][0]["name"], "read");

    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "all done");
    assert_eq!(d["report"], "");
    assert_eq!(d["verification"], "Checks not run");
    assert_eq!(d["steps_used"], 2);
    assert_eq!(d["state"], "done");
    assert_eq!(
        d["groups"],
        serde_json::json!([
            { "name": "read", "count": 1 },
            { "name": "write", "count": 1 },
        ])
    );
    // NG15 part 2: the final step's priced usage emits
    // its telemetry pulse ahead of the done pulse.
    // 0.36.145: the step's usage row records between
    // them, with its own pulse.
    assert_eq!(
        d["pulses"],
        serde_json::json!(["task_cost_priced", "usage_row_recorded", "agent_run_done"])
    );
    // The recorded rows ride the finished action: both
    // scripted steps reported a usage split (prompt 10,
    // no cache figures), so both rows stand, their
    // cache side unreported.
    let rows = d["usage_rows"].as_array().expect("usage rows ride");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["input"], 10);
    assert_eq!(rows[0]["cached"], 0);
    assert_eq!(rows[0]["cache_write"], 0);
    assert_eq!(rows[0]["reported"], false);
}

#[test]
fn changed_files_collect_executed_writes_once_in_first_seen_order() {
    // Run checks (0.36.125): a driven run that Writes a
    // file carries its path in the finished action's
    // "changed_files" once, even when the same file is
    // written twice; an Edit of a second file (named by
    // its "file_path" argument) follows it in first seen
    // order. The session's own verification stays the
    // plain not-run line: stamping the real line is the
    // app-core driver's job.
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "write the files" }]),
    );
    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![
        tool_outcome(vec![call(
            "c1",
            "Write",
            "{\"path\":\"src/a.txt\",\"content\":\"one\"}",
        )]),
        tool_outcome(vec![
            call(
                "c2",
                "Write",
                "{\"path\":\"src/a.txt\",\"content\":\"two\"}",
            ),
            call(
                "c3",
                "Edit",
                "{\"file_path\":\"src/b.txt\",\"old_string\":\"x\",\"new_string\":\"y\"}",
            ),
            call("c4", "Read", "{\"path\":\"src/a.txt\"}"),
        ]),
        text_outcome("all done"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(
        d["changed_files"],
        serde_json::json!(["src/a.txt", "src/b.txt"])
    );
    assert_eq!(d["verification"], "Checks not run");
}

#[test]
fn changed_files_is_an_empty_array_when_nothing_was_written() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "just answer" }]),
    );
    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![text_outcome("all done")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["changed_files"], serde_json::json!([]));
    assert_eq!(d["verification"], "Checks not run");
}

/// A fake real registry: one test tool that echoes the
/// name and arguments it was called with.
struct EchoRegistry;

impl ToolRegistry for EchoRegistry {
    fn lookup(&self, name: &str, arguments: &Value) -> ToolOutcome {
        let args_text = match arguments {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        ToolOutcome::ok(format!("{name} answered with {args_text}"))
    }
}

/// A fake registry whose tool answers with an error, the
/// way a real family does when its service is not
/// connected.
struct NotConnectedRegistry;

impl ToolRegistry for NotConnectedRegistry {
    fn lookup(&self, _name: &str, _arguments: &Value) -> ToolOutcome {
        ToolOutcome::error("GitHub is not connected yet.")
    }
}

#[test]
fn installed_registry_resolves_calls_with_their_arguments() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "look things up" }]),
    );
    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![
        tool_outcome(vec![
            call("c1", "echo", "{\"a\":1}"),
            call("c2", "echo", "{\"a\":2}"),
        ]),
        text_outcome("all done"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 2);
    // The outcome text is fed back as the tool messages,
    // one per call, carrying each call's own arguments.
    let messages = d["messages"].as_array().unwrap();
    let tool_messages: Vec<&Value> = messages.iter().filter(|m| m["role"] == "tool").collect();
    assert_eq!(tool_messages.len(), 2);
    assert_eq!(tool_messages[0]["content"], "echo answered with {\"a\":1}");
    assert_eq!(tool_messages[1]["content"], "echo answered with {\"a\":2}");
    // The tool events are recorded with name, arguments,
    // and result.
    assert_eq!(d["tool_events"].as_array().unwrap().len(), 2);
    assert_eq!(d["tool_events"][0]["name"], "echo");
    assert_eq!(d["tool_events"][0]["arguments"], "{\"a\":1}");
    assert_eq!(
        d["tool_events"][0]["result"],
        "echo answered with {\"a\":1}"
    );
    assert!(trail_text(&d).contains("the tool answered"));

    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "all done");
    // Grouping still folds the consecutive same-name
    // calls into one group of two.
    assert_eq!(
        d["groups"],
        serde_json::json!([{ "name": "echo", "count": 2 }])
    );
}

#[test]
fn installed_registry_error_is_a_real_answer_not_the_no_tools_text() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "check github" }]),
    );
    s.set_registry(Box::new(NotConnectedRegistry));
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "github_list_repos",
        "{}",
    )])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    // The tool's own error text is what the model reads.
    let messages = d["messages"].as_array().unwrap();
    let tool_message = messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool message");
    assert_eq!(tool_message["content"], "GitHub is not connected yet.");
    assert_eq!(
        d["tool_events"][0]["result"],
        "GitHub is not connected yet."
    );
    // The trail says the tool returned an error; it does
    // not claim no tool is connected.
    let trail = trail_text(&d);
    assert!(trail.contains("the tool returned an error"), "{trail}");
    assert!(!trail.contains("no tool is connected"), "{trail}");
}

fn failed_outcome(code: &str, message: &str, calls: Vec<Value>) -> String {
    serde_json::json!({
        "ok": false,
        "text": "",
        "thought": false,
        "tool_calls": calls,
        "finish_reason": null,
        "error_code": code,
        "error_message": message,
        "usage": {"prompt": 10, "completion": 5, "total": 15},
        "duration_ms": 5,
    })
    .to_string()
}

#[test]
fn step_level_tool_error_is_fed_back_as_the_calls_result_and_the_run_continues() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "read the file" }]),
    );
    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![
        failed_outcome(
            "tool_call_failed",
            "the file service is not connected",
            vec![call("c1", "echo", "{\"a\":1}")],
        ),
        text_outcome("the tool failed, so here is what I know"),
    ]);
    let d = script.report(&mut s);
    // The run did not fail: it asks for the next step.
    assert_eq!(d["action"], "call_model", "{d}");
    assert_eq!(d["state"], "running", "{d}");
    // The error text is the tool message for that call.
    let messages = d["messages"].as_array().unwrap();
    let tool_message = messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool message");
    assert_eq!(tool_message["content"], "the file service is not connected");
    assert_eq!(tool_message["tool_call_id"], "c1");
    // The ledger event records it as an error result.
    assert_eq!(d["tool_events"][0]["is_error"], true);
    assert_eq!(d["tool_events"][0]["proof"], "error");
    assert_eq!(
        d["tool_events"][0]["result"],
        "the file service is not connected"
    );
    assert!(trail_text(&d).contains("fed back"), "{}", trail_text(&d));
    // And the model can finish on the next step.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "the tool failed, so here is what I know");
}

#[test]
fn step_level_tool_error_without_a_call_is_fed_back_as_a_note_and_the_run_continues() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "read the file" }]),
    );
    let mut script = Script::new(vec![failed_outcome(
        "tool_execution_error",
        "the workspace door dropped the call",
        vec![],
    )]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model", "{d}");
    let messages = d["messages"].as_array().unwrap();
    let note = messages
        .iter()
        .find(|m| {
            m["content"]
                .as_str()
                .map(|c| c.contains("[Tool error feedback]"))
                .unwrap_or(false)
        })
        .expect("feedback note");
    assert!(note["content"]
        .as_str()
        .unwrap()
        .contains("the workspace door dropped the call"));
}

#[test]
fn identical_tool_errors_stop_feeding_back_past_the_named_limit() {
    let mut settings = settings();
    settings.agent_tool_error_feedback_limit = 2;
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "read the file" }]),
    );
    let fail = || {
        failed_outcome(
            "tool_call_failed",
            "the file service is not connected",
            vec![call("c1", "echo", "{}")],
        )
    };
    let mut script = Script::new(vec![fail(), fail(), fail()]);
    assert_eq!(script.report(&mut s)["action"], "call_model");
    assert_eq!(script.report(&mut s)["action"], "call_model");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "failed", "{d}");
    assert_eq!(d["class"], "tool_error");
    assert!(d["message"]
        .as_str()
        .unwrap()
        .contains("the file service is not connected"));
}

#[test]
fn non_tool_error_failure_still_fails_the_run() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    );
    let mut script = Script::new(vec![failed_outcome(
        "server_error",
        "the door broke in a new way",
        vec![],
    )]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "failed", "{d}");
    assert_eq!(d["class"], "failure");
}

#[test]
fn default_registry_still_answers_no_tools_text() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "look things up" }]),
    );
    // No registry installed: the empty default answers.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let messages = d["messages"].as_array().unwrap();
    let tool_message = messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool message");
    assert_eq!(tool_message["content"], NO_TOOLS_TEXT);
    assert_eq!(d["tool_events"][0]["result"], NO_TOOLS_TEXT);
}

#[test]
fn grouping_folds_consecutive_names_only_when_enabled() {
    // Two consecutive calls to the same tool.
    let run = |grouping: bool| -> Value {
        let mut st = settings();
        st.chat_tool_call_grouping = grouping;
        let (mut s, _) = begin(
            &st,
            "act",
            serde_json::json!([{ "role": "user", "content": "go" }]),
        );
        let mut script = Script::new(vec![
            tool_outcome(vec![
                call("c1", "read", "{\"a\":1}"),
                call("c2", "read", "{\"a\":2}"),
            ]),
            text_outcome("done"),
        ]);
        script.report(&mut s);
        script.report(&mut s)
    };
    let d = run(true);
    assert_eq!(
        d["groups"],
        serde_json::json!([{ "name": "read", "count": 2 }])
    );
    let d = run(false);
    assert_eq!(
        d["groups"],
        serde_json::json!([
            { "name": "read", "count": 1 },
            { "name": "read", "count": 1 },
        ])
    );
}

#[test]
fn step_ceiling_finishes_with_a_plain_report() {
    let mut st = settings();
    st.agent_max_steps = 2;
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "keep going" }]),
    );
    // agent_max_steps + 1 tool outcomes, each with a
    // different argument so the circle check stays quiet.
    let mut script = Script::new(
        (0..3)
            .map(|i| tool_outcome(vec![call("c", "read", &format!("{{\"i\":{i}}}"))]))
            .collect(),
    );
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["state"], "done");
    let report = d["report"].as_str().unwrap();
    assert!(report.contains("step ceiling of 2 steps"), "{report}");
    assert_eq!(d["steps_used"], 3);
}

#[test]
fn default_limits_leave_a_long_circling_run_untouched() {
    // KG15 + U10 (0.36.75): with the shipped defaults
    // (agent_max_steps 0, agent_turn_token_budget 0,
    // agent_circle_threshold 0, taken from
    // Settings::default() itself) a run is stopped by no
    // ceiling, budget, or circle detector. The script
    // crosses every old default: 12 steps (old ceiling
    // 8), the same call every time (old circle threshold
    // 3), and a first reply reporting 200,000 tokens
    // (old budget 100,000). It ends only when the model
    // answers with text.
    let defaults = Settings::default();
    assert_eq!(defaults.agent_max_steps, 0);
    assert_eq!(defaults.agent_turn_token_budget, 0);
    assert_eq!(defaults.agent_circle_threshold, 0);
    let mut st = settings();
    st.agent_max_steps = defaults.agent_max_steps;
    st.agent_turn_token_budget = defaults.agent_turn_token_budget;
    st.agent_circle_threshold = defaults.agent_circle_threshold;
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "keep going" }]),
    );
    let big = serde_json::json!({
        "ok": true, "text": "", "thought": false,
        "tool_calls": [call("c", "read", "{\"a\":1}")],
        "finish_reason": "tool_calls", "error_code": "",
        "error_message": "",
        "usage": {"prompt": 10, "completion": 5, "total": 200_000},
        "duration_ms": 5,
    })
    .to_string();
    let same = tool_outcome(vec![call("c", "read", "{\"a\":1}")]);
    let mut reports = vec![big];
    reports.extend((0..11).map(|_| same.clone()));
    reports.push(text_outcome("done at last"));
    let mut script = Script::new(reports);
    for _ in 0..12 {
        let d = script.report(&mut s);
        assert_eq!(d["action"], "call_model", "{d}");
    }
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "done at last");
    let report = d["report"].as_str().unwrap_or("");
    assert!(!report.contains("step ceiling"), "{report}");
    assert!(!report.contains("per-turn budget"), "{report}");
    assert!(!report.contains("walking in a circle"), "{report}");
}

#[test]
fn circle_of_identical_calls_finishes_with_a_plain_report() {
    let st = settings(); // circle threshold 3
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let same = tool_outcome(vec![call("c", "read", "{\"a\":1}")]);
    let mut script = Script::new(vec![same.clone(), same.clone(), same]);
    script.report(&mut s);
    script.report(&mut s);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    let report = d["report"].as_str().unwrap();
    assert!(
        report.contains("the model asked for the same tool call 3 times in a row"),
        "{report}"
    );
}

#[test]
fn token_budget_finishes_and_the_last_reply_still_lands() {
    let mut st = settings();
    st.agent_turn_token_budget = 10;
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    // The canned outcome reports usage.total 15, over the
    // budget of 10.
    let mut script = Script::new(vec![text_outcome("the answer")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "the answer");
    assert!(d["report"]
        .as_str()
        .unwrap()
        .contains("per-turn budget of 10"));
}

/// A conversation big enough to cross a 0.5 trigger on
/// an 8192 token window: five 1000-token user messages.
/// At that window the NG16 limit math gives a 2218-char
/// input limit, so the fold set (the oldest three
/// messages, about 12,000 chars flattened) cuts into
/// several chunks.
fn big_conversation() -> Value {
    let mut messages = vec![serde_json::json!({ "role": "system", "content": "sys" })];
    for ch in ["a", "b", "c", "d", "e"] {
        messages.push(serde_json::json!({
            "role": "user",
            "content": ch.repeat(4000),
        }));
    }
    Value::Array(messages)
}

fn compaction_settings() -> Settings {
    let mut st = settings();
    st.compaction_trigger_fraction = 0.5;
    st
}

fn begin_big() -> (AgentSession, Value) {
    let st = compaction_settings();
    let mut json = begin_json("act", big_conversation());
    // Rebuild with the window the trigger and limit math
    // above assumes.
    let mut v: Value = serde_json::from_str(&json).unwrap();
    v["window_tokens"] = serde_json::json!(8192);
    json = v.to_string();
    let (s, out) = AgentSession::begin(&json, &st);
    (s, parse(&out))
}

#[test]
fn compaction_fallback_drops_oldest_keeps_newest_and_says_so() {
    let (mut s, first) = begin_big();
    assert_eq!(first["action"], "compact");
    assert_eq!(first["attempt"], 1);
    assert_eq!(first["max_tokens"], 512);
    // NG10: internal calls resolve thinking OFF; the
    // compact action carries the stored level word the
    // shell resolves the summary call with.
    assert_eq!(first["thinking"], "off");
    // NG16: the first action is part 1 of the chunked
    // plan, carrying the progress line and the flattened
    // chunk, not the raw fold set.
    assert_eq!(first["progress"], "Summarizing chat · part 1");
    assert_eq!(first["merging"], false);
    let first_messages = first["messages"].as_array().unwrap();
    assert_eq!(first_messages.len(), 2);
    assert!(
        first_messages[1]["content"]
            .as_str()
            .unwrap()
            .chars()
            .count()
            <= 2218
    );

    // Attempt 1: the summary call itself failed (a
    // transport failure, not a content rejection), so
    // the same part is asked for once more.
    let failed_outcome = serde_json::json!({
        "ok": false,
        "summary_text": "",
        "finish_reason": null,
    })
    .to_string();
    let d = parse(&s.report_compaction(&failed_outcome));
    assert_eq!(d["action"], "compact");
    assert_eq!(d["attempt"], 2);
    assert_eq!(d["progress"], "Summarizing chat · part 1");
    assert_eq!(d["pulses"], serde_json::json!(["agent_compaction"]));

    // Attempt 2 fails the same way: the fallback trims,
    // and the held call_model carries the marker, the
    // note, and the newest messages word for word.
    let d = parse(&s.report_compaction(&failed_outcome));
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 1);
    assert_eq!(
        d["compaction_note"],
        "Compaction failed, so the oldest messages were dropped and the newest kept."
    );
    let messages = d["messages"].as_array().unwrap();
    let contents: Vec<String> = messages
        .iter()
        .filter_map(|m| m["content"].as_str().map(str::to_owned))
        .collect();
    assert!(
        contents
            .iter()
            .any(|c| c.contains("[Earlier conversation was folded to make room.")),
        "{contents:?}"
    );
    // Newest two user messages survive verbatim; the
    // oldest are gone.
    assert!(contents.iter().any(|c| c == &"d".repeat(4000)));
    assert!(contents.iter().any(|c| c == &"e".repeat(4000)));
    assert!(!contents.iter().any(|c| c == &"a".repeat(4000)));
    assert!(trail_text(&d).contains("the fallback dropped the"));
}

#[test]
fn compaction_happy_path_replaces_the_fold_with_the_summary() {
    let (mut s, first) = begin_big();
    assert_eq!(first["action"], "compact");
    // NG16: the fold set goes out in capped chunks and
    // the chunk summaries merge; the same short summary
    // answers every part and merge call, so the carried
    // summary is that text.
    let mut d = first.clone();
    let mut parts = 0;
    let mut merges = 0;
    while d["action"] == "compact" {
        if d["merging"] == true {
            merges += 1;
            // A merge call's chunk joins summaries with
            // the original's separator.
            assert!(d["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains("--- Summary ---"));
        } else {
            parts += 1;
        }
        d = parse(
            &s.report_compaction(
                &serde_json::json!({
                    "ok": true,
                    "summary_text": "we talked about a, b, and c",
                    "finish_reason": "stop",
                })
                .to_string(),
            ),
        );
    }
    assert!(parts >= 3, "the fold set must chunk, got {parts} parts");
    assert!(merges >= 1, "the chunk summaries must merge");
    assert_eq!(d["action"], "call_model");
    let messages = d["messages"].as_array().unwrap();
    let contents: Vec<String> = messages
        .iter()
        .filter_map(|m| m["content"].as_str().map(str::to_owned))
        .collect();
    assert!(contents
        .iter()
        .any(|c| c == "[Summary of earlier conversation]\nwe talked about a, b, and c"));
    assert!(contents.iter().any(|c| c == &"e".repeat(4000)));
    assert!(!contents.iter().any(|c| c == &"a".repeat(4000)));
    assert!(trail_text(&d).contains("folded into one summary"));
    assert!(d.get("compaction_note").is_none());
}

#[test]
fn compaction_rejection_fails_the_run_and_folds_nothing() {
    // NG16: the original's content rejections are hard
    // failures. A part answered with tool calls fails the
    // run with the original's line; no fallback trim
    // silently drops messages.
    let (mut s, first) = begin_big();
    assert_eq!(first["action"], "compact");
    let d = parse(
        &s.report_compaction(
            &serde_json::json!({
                "ok": true,
                "summary_text": "",
                "finish_reason": "tool_calls",
                "tool_calls": [{ "id": "c1", "name": "Read", "arguments": "{}" }],
            })
            .to_string(),
        ),
    );
    assert_eq!(d["action"], "failed");
    assert_eq!(
        d["message"],
        "The model returned tool calls instead of a summary."
    );
    assert_eq!(s.state(), RunState::Failed);
}

#[test]
fn chunked_compaction_counts_once_for_the_no_progress_guard() {
    // NG16 guard accounting: a chunked compaction with
    // several part calls and a merge round is ONE
    // compaction for compaction_no_progress_limit. Two
    // chunked compactions in a row with no progress
    // between them move the count by exactly one each,
    // never by the number of part calls.
    let mut st = compaction_settings();
    st.compaction_no_progress_limit = 3;
    let mut json = begin_json("act", big_conversation());
    let mut v: Value = serde_json::from_str(&json).unwrap();
    v["window_tokens"] = serde_json::json!(8192);
    v["thread_id"] = serde_json::json!("t-chunked");
    json = v.to_string();
    let (mut s, out) = AgentSession::begin(&json, &st);
    let first = parse(&out);
    assert_eq!(first["action"], "compact");
    // Land the first chunked compaction: several parts
    // plus a merge, one landing.
    let mut d = first.clone();
    let mut calls = 0;
    while d["action"] == "compact" {
        calls += 1;
        d = parse(
            &s.report_compaction(
                &serde_json::json!({
                    "ok": true,
                    "summary_text": "folded notes",
                    "finish_reason": "stop",
                })
                .to_string(),
            ),
        );
    }
    assert!(calls >= 3, "expected a multi-call compaction, got {calls}");
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 1);
}

#[test]
fn plan_mode_waits_for_approval_then_acts_and_claims() {
    let st = settings();
    let (mut s, first) = begin(
        &st,
        "plan",
        serde_json::json!([{ "role": "user", "content": "do a three step job" }]),
    );
    assert_eq!(first["action"], "call_model");
    assert_eq!(first["phase"], "planning");
    // The planning instruction rides on the sent messages
    // only.
    let sent = first["messages"].as_array().unwrap();
    assert_eq!(sent.last().unwrap()["role"], "system");
    assert!(sent.last().unwrap()["content"]
        .as_str()
        .unwrap()
        .contains("Write a plan"));

    let mut script = Script::new(vec![
        text_outcome("Plan:\n1. Read the file\n2. Reason about it\n3. Report back"),
        text_outcome("the job is done"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_plan_approval");
    assert_eq!(d["state"], "waiting_approval");
    assert_eq!(s.state(), RunState::WaitingApproval);
    let plan = d["plan"].as_array().unwrap();
    assert_eq!(plan.len(), 3);
    assert!(plan.iter().all(|p| p["proof"] == "open"));
    assert_eq!(plan[0]["title"], "Read the file");

    let d = command(&mut s, "approve_plan");
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["phase"], "executing");
    let sent = d["messages"].as_array().unwrap();
    assert!(sent.iter().any(|m| m["content"]
        .as_str()
        .map(|c| c.contains("[Approved plan]"))
        .unwrap_or(false)));

    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "the job is done");
    assert_eq!(d["verification"], "Checks not run");
    // The one completed executing step claims one plan
    // step: hollow, not proven.
    let plan = d["plan"].as_array().unwrap();
    assert_eq!(plan[0]["proof"], "claimed");
    assert_eq!(plan[1]["proof"], "open");
    assert_eq!(plan[2]["proof"], "open");
}

#[test]
fn plan_mode_auto_approved_skips_the_wait() {
    let st = settings();
    let mut v: Value = serde_json::from_str(&begin_json(
        "plan",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    ))
    .unwrap();
    v["plan_auto_approved"] = serde_json::json!(true);
    let (mut s, _) = AgentSession::begin(&v.to_string(), &st);
    let mut script = Script::new(vec![text_outcome("1. Only step"), text_outcome("done")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["phase"], "executing");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "done");
}

#[test]
fn reject_plan_finishes_before_acting_with_the_note() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "plan",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let mut script = Script::new(vec![text_outcome("1. A step")]);
    script.report(&mut s);
    let d = parse(&s.command(
        &serde_json::json!({ "command": "reject_plan", "note": "too risky" }).to_string(),
    ));
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "");
    let report = d["report"].as_str().unwrap();
    assert!(report.contains("The plan was not approved"), "{report}");
    assert!(report.contains("too risky"), "{report}");
}

#[test]
fn disabled_switch_fails_the_begin_plainly() {
    let mut st = settings();
    st.agent_loop_enabled = false;
    let (_s, d) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "failure");
    assert!(d["message"]
        .as_str()
        .unwrap()
        .contains("agent_loop_enabled"));
    assert_eq!(d["state"], "failed");
}

#[test]
fn unknown_brain_class_fails_the_begin_with_the_refusal() {
    let st = settings();
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    ))
    .unwrap();
    v["brain_class"] = serde_json::json!("mystery");
    let (_s, out) = AgentSession::begin(&v.to_string(), &st);
    let d = parse(&out);
    assert_eq!(d["action"], "failed");
    assert!(d["message"].as_str().unwrap().contains("mystery"));
}

#[test]
fn limit_reroutes_once_then_a_second_limit_fails() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let limit = serde_json::json!({
        "ok": false,
        "text": "",
        "tool_calls": [],
        "finish_reason": null,
        "error_code": "rate_limited",
        "error_message": "slow down",
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 1,
    })
    .to_string();
    let mut script = Script::new(vec![limit.clone(), limit]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "reroute");
    assert_eq!(d["class"], "limit");
    let d = script.report(&mut s);
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "limit");
    assert_eq!(s.state(), RunState::Failed);
}

#[test]
fn bad_output_retries_once_with_a_hidden_note_then_fails() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let mut script = Script::new(vec![text_outcome(""), text_outcome("")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 1);
    let sent = d["messages"].as_array().unwrap();
    assert!(sent.last().unwrap()["content"]
        .as_str()
        .unwrap()
        .contains("Your last reply was empty"));
    let d = script.report(&mut s);
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "bad_output");
}

#[test]
fn window_overflow_compacts_then_retries_the_step() {
    let st = settings();
    // Four user messages, so the fold set (all but the
    // newest two) is non-empty when the overflow lands.
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([
            { "role": "user", "content": "first" },
            { "role": "user", "content": "second" },
            { "role": "user", "content": "third" },
            { "role": "user", "content": "go" }
        ]),
    );
    let overflow = serde_json::json!({
        "ok": false,
        "text": "",
        "tool_calls": [],
        "finish_reason": null,
        "error_code": "context_length_exceeded",
        "error_message": "maximum context length is 4096",
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 1,
    })
    .to_string();
    let mut script = Script::new(vec![overflow, text_outcome("recovered")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "compact");
    assert_eq!(d["attempt"], 1);
    let d = parse(
        &s.report_compaction(
            &serde_json::json!({
                "ok": true,
                "summary_text": "short version",
                "finish_reason": "stop",
            })
            .to_string(),
        ),
    );
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 1);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "recovered");
}

fn begin_json_keyed(provider_id: &str, model: &str, window: u64, messages: Value) -> String {
    serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": window,
        "provider_id": provider_id,
        "model": model,
        "messages": messages,
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "skills: none listed",
        "tool_families": [],
        "plan_auto_approved": false,
    })
    .to_string()
}

fn overflow_outcome(error_message: &str) -> String {
    serde_json::json!({
        "ok": false,
        "text": "",
        "tool_calls": [],
        "finish_reason": null,
        "error_code": "context_length_exceeded",
        "error_message": error_message,
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 1,
    })
    .to_string()
}

fn compaction_ok(session: &mut AgentSession) -> Value {
    parse(
        &session.report_compaction(
            &serde_json::json!({
                "ok": true,
                "summary_text": "short version",
                "finish_reason": "stop",
            })
            .to_string(),
        ),
    )
}

#[test]
fn overflow_learns_the_named_window_and_emits_it_for_persistence() {
    // NG13: the door names 32768 under an assumed
    // 131072 window. The compact action carries the
    // original's notice and the learned limit for the
    // shell to persist, before the compaction runs.
    let st = settings();
    let (mut s, _) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([
                { "role": "user", "content": "one" },
                { "role": "assistant", "content": "two" },
                { "role": "user", "content": "three" },
            ]),
        ),
        &st,
    );
    let d = parse(&s.report(&overflow_outcome(
        "maximum context length is 32768 tokens, requested 40000 tokens",
    )));
    assert_eq!(d["action"], "compact");
    assert_eq!(
        d["notice"],
        "The provider accepts at most 32.8K tokens of context for this model. Compacting earlier messages and sending again."
    );
    assert_eq!(d["learned_context_limit"]["key"], "stub-door|stub/model-1");
    assert_eq!(d["learned_context_limit"]["tokens"], 32768);
    // The budget lowered in this run too.
    assert_eq!(s.window_tokens, 32768);
    let d = compaction_ok(&mut s);
    assert_eq!(d["action"], "call_model");
}

#[test]
fn learned_window_lowers_the_next_runs_starting_window() {
    // NG13: a settings store carrying the learned limit
    // makes a fresh run on the same provider and model
    // budget against 32768 from its first request.
    let mut st = settings();
    st.learn_context_limit("stub-door|stub/model-1", 32768);
    let (_, action) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([{ "role": "user", "content": "go" }]),
        ),
        &st,
    );
    let d = parse(&action);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["assembly"]["window_tokens"], 32768);
    // A different model on the same door is untouched.
    let (_, action) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/other",
            131_072,
            serde_json::json!([{ "role": "user", "content": "go" }]),
        ),
        &st,
    );
    let d = parse(&action);
    assert_eq!(d["assembly"]["window_tokens"], 131_072);
}

#[test]
fn overflow_recovers_exactly_twice_per_run_then_fails() {
    // NG13: the recovery cap is per run (2), not per
    // step: the third overflow in one run fails it.
    let st = settings();
    let (mut s, _) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([
                { "role": "user", "content": "one" },
                { "role": "assistant", "content": "two" },
                { "role": "user", "content": "three" },
                { "role": "assistant", "content": "four" },
                { "role": "user", "content": "five" },
            ]),
        ),
        &st,
    );
    // Recovery 1 compacts: three of the five messages
    // fold, the newest two stay.
    let d = parse(&s.report(&overflow_outcome("maximum context length is 32768 tokens")));
    assert_eq!(d["action"], "compact", "recovery 1 compacts");
    let d = compaction_ok(&mut s);
    assert_eq!(d["action"], "call_model", "recovery 1 retries");
    // Recovery 2 still counts against the cap, but after
    // the first fold only the kept tail remains, so the
    // fold set is empty: NG16 sends no no-op summary call
    // for an empty fold set, and the held step retries at
    // once under the learned window.
    let d = parse(&s.report(&overflow_outcome("maximum context length is 32768 tokens")));
    assert_eq!(
        d["action"], "call_model",
        "recovery 2 retries with nothing to fold"
    );
    // The third overflow is past the per-run cap and
    // fails the run.
    let d = parse(&s.report(&overflow_outcome("maximum context length is 32768 tokens")));
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "window_overflow");
}

#[test]
fn per_minute_overflow_wording_takes_the_limit_path_and_learns_nothing() {
    // NG13: "too many tokens per minute" is a rate
    // limit, never an overflow: the step reroutes and
    // no compaction or learning happens.
    let st = settings();
    let (mut s, _) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([
                { "role": "user", "content": "one" },
                { "role": "assistant", "content": "two" },
            ]),
        ),
        &st,
    );
    let mut outcome = parse(&overflow_outcome(
        "Too many tokens per minute, rate limit exceeded",
    ));
    outcome["error_code"] = serde_json::json!("http_error");
    let d = parse(&s.report(&outcome.to_string()));
    assert_eq!(d["action"], "reroute");
    assert_eq!(d["class"], "limit");
    assert_eq!(s.window_tokens, 131_072);
}

#[test]
fn overflow_after_output_started_never_recovers() {
    // NG13: a rejection carrying partial output fails
    // at once; the user already saw part of the answer.
    let st = settings();
    let (mut s, _) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([
                { "role": "user", "content": "one" },
                { "role": "assistant", "content": "two" },
            ]),
        ),
        &st,
    );
    let mut outcome = parse(&overflow_outcome("maximum context length is 32768 tokens"));
    outcome["text"] = serde_json::json!("a partial answer");
    let d = parse(&s.report(&outcome.to_string()));
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "window_overflow");
}

#[test]
fn a_named_window_below_the_floor_is_not_learned() {
    // NG13: 2048 is below the 4096 floor, so the run
    // still compacts and retries, but the notice is the
    // plain one and nothing rides for persistence.
    let st = settings();
    let (mut s, _) = AgentSession::begin(
        &begin_json_keyed(
            "stub-door",
            "stub/model-1",
            131_072,
            serde_json::json!([
                { "role": "user", "content": "one" },
                { "role": "assistant", "content": "two" },
                { "role": "user", "content": "three" },
            ]),
        ),
        &st,
    );
    let d = parse(&s.report(&overflow_outcome("maximum context length is 2048 tokens")));
    assert_eq!(d["action"], "compact");
    assert_eq!(
        d["notice"],
        "The provider said the conversation is too long for this model. Compacting earlier messages and sending again."
    );
    assert!(d.get("learned_context_limit").is_none());
    assert_eq!(s.window_tokens, 131_072);
}

#[test]
fn plain_failure_surfaces_as_failed() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let boom = serde_json::json!({
        "ok": false,
        "text": "",
        "tool_calls": [],
        "finish_reason": null,
        "error_code": "server_error",
        "error_message": "boom",
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 1,
    })
    .to_string();
    let mut script = Script::new(vec![boom]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "failure");
    assert!(d["message"].as_str().unwrap().contains("boom"));
}

#[test]
fn pause_between_steps_and_resume_without_a_held_action() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "plan",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let mut script = Script::new(vec![text_outcome("1. A step")]);
    script.report(&mut s);
    assert_eq!(s.state(), RunState::WaitingApproval);
    let d = command(&mut s, "pause");
    assert_eq!(d["action"], "paused");
    let d = command(&mut s, "resume");
    assert_eq!(d["action"], "state");
    assert_eq!(s.state(), RunState::WaitingApproval);
    // And the plan can still be approved afterwards.
    let d = command(&mut s, "approve_plan");
    assert_eq!(d["action"], "call_model");
}

#[test]
fn commands_in_terminal_states_answer_state() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    let mut script = Script::new(vec![text_outcome("done")]);
    script.report(&mut s);
    assert_eq!(s.state(), RunState::Done);
    let d = command(&mut s, "pause");
    assert_eq!(d["action"], "state");
    assert!(d["error"].as_str().unwrap().contains("done"));
}

// -- Phase 6: validation, the ask policy, the ledger -----

/// A counting fake registry for the Phase 6 gate: four
/// tools with schemas and classes, and a lookup counter
/// the tests read to prove what never ran.
struct CountingRegistry {
    lookups: Arc<AtomicUsize>,
}

impl CountingRegistry {
    fn new() -> (CountingRegistry, Arc<AtomicUsize>) {
        let lookups = Arc::new(AtomicUsize::new(0));
        (
            CountingRegistry {
                lookups: lookups.clone(),
            },
            lookups,
        )
    }
}

impl ToolRegistry for CountingRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        ToolOutcome::ok(format!("{name} ran"))
    }

    fn tool_schemas(&self) -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "needs_ask",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "locate",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "fetch",
                    "parameters": {
                        "type": "object",
                        "required": ["url", "source"],
                        "properties": {
                            "url": { "type": "string" },
                            "source": {
                                "type": "string",
                                "enum": ["user_words", "context"],
                            },
                        },
                    },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "calc",
                    "parameters": {
                        "type": "object",
                        "properties": { "expr": { "type": "string" } },
                    },
                },
            },
        ])
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        let class = match name {
            "needs_ask" => ToolClass::WorldActing,
            "locate" => ToolClass::Sensitive,
            "fetch" => ToolClass::NetworkRead,
            "calc" => ToolClass::ReadOnly,
            _ => return None,
        };
        Some(ToolInfo {
            family: "gate".to_owned(),
            class,
        })
    }
}

/// Begin a session at an approval rung with the counting
/// registry installed.
fn begin_counting(rung: u32) -> (AgentSession, Arc<AtomicUsize>) {
    let settings = settings();
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    ))
    .unwrap();
    v["approval_rung"] = serde_json::json!(rung);
    let (mut s, _) = AgentSession::begin(&v.to_string(), &settings);
    let (registry, lookups) = CountingRegistry::new();
    s.set_registry(Box::new(registry));
    (s, lookups)
}

fn decision(session: &mut AgentSession, allow: bool) -> Value {
    parse(&session.command(
        &serde_json::json!({ "command": "tool_ask_decision", "allow": allow }).to_string(),
    ))
}

fn tool_message_for<'a>(action: &'a Value, id: &str) -> &'a Value {
    action["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
        .expect("tool message for the call")
}

#[test]
fn malformed_tool_calls_are_refused_and_never_run() {
    let (mut s, lookups) = begin_counting(0);
    // The scripted bad model: five malformed calls, one
    // per step. Each must be refused before it runs.
    let cases: Vec<(Value, &str)> = vec![
        (call("c1", "nope", "{}"), "unknown tool nope"),
        (
            call("c2", "calc", "not json {"),
            "the arguments were not valid JSON",
        ),
        (
            call("c3", "fetch", "{\"source\":\"user_words\"}"),
            "the required field \"url\" is missing",
        ),
        (
            call("c4", "fetch", "{\"url\":42,\"source\":\"user_words\"}"),
            "must be a string",
        ),
        (
            call(
                "c5",
                "fetch",
                "{\"url\":\"https://example.com\",\"source\":\"telepathy\"}",
            ),
            "must be one of",
        ),
    ];
    for (bad_call, expect) in cases {
        let id = bad_call["id"].as_str().unwrap().to_owned();
        let mut script = Script::new(vec![tool_outcome(vec![bad_call])]);
        let d = script.report(&mut s);
        assert_eq!(d["action"], "call_model", "case {id}");
        assert_eq!(
            lookups.load(Ordering::SeqCst),
            0,
            "the refused call {id} must never reach the registry"
        );
        // The ledger event carries the refusal and its proof.
        let events = d["tool_events"].as_array().unwrap();
        assert_eq!(events.len(), 1, "case {id}");
        assert_eq!(events[0]["proof"], "refused", "case {id}");
        assert_eq!(events[0]["is_error"], true, "case {id}");
        assert!(
            events[0]["result"].as_str().unwrap().contains(expect),
            "case {id}: {}",
            events[0]["result"]
        );
        // The refusal is the tool message the model reads.
        let message = tool_message_for(&d, &id);
        assert!(
            message["content"].as_str().unwrap().contains(expect),
            "case {id}"
        );
        // And the trail names the refusal.
        assert!(
            trail_text(&d).contains("tool call refused before it ran"),
            "case {id}"
        );
    }
}

#[test]
fn location_asks_at_every_rung_and_allow_and_deny_are_honest() {
    for rung in 0..=3 {
        // Allow: the call parks, then runs on the answer.
        let (mut s, lookups) = begin_counting(rung);
        let mut script = Script::new(vec![tool_outcome(vec![call("c1", "locate", "{}")])]);
        let d = script.report(&mut s);
        assert_eq!(d["action"], "await_tool_approval", "rung {rung}");
        assert_eq!(d["tool"], "locate", "rung {rung}");
        assert_eq!(d["class"], "sensitive", "rung {rung}");
        assert_eq!(d["state"], "waiting_approval", "rung {rung}");
        assert_eq!(lookups.load(Ordering::SeqCst), 0, "rung {rung}");
        assert!(
            trail_text(&d).contains("tool call locate is waiting for the user's answer"),
            "rung {rung}"
        );
        let d = decision(&mut s, true);
        assert_eq!(d["action"], "call_model", "rung {rung}");
        assert_eq!(lookups.load(Ordering::SeqCst), 1, "rung {rung}");
        assert_eq!(d["tool_events"][0]["proof"], "executed", "rung {rung}");
        assert_eq!(d["tool_events"][0]["is_error"], false, "rung {rung}");

        // Deny: the call never runs and the ledger says so.
        let (mut s, lookups) = begin_counting(rung);
        let mut script = Script::new(vec![tool_outcome(vec![call("c1", "locate", "{}")])]);
        let d = script.report(&mut s);
        assert_eq!(d["action"], "await_tool_approval", "rung {rung}");
        let d = decision(&mut s, false);
        assert_eq!(d["action"], "call_model", "rung {rung}");
        assert_eq!(lookups.load(Ordering::SeqCst), 0, "rung {rung}");
        assert_eq!(d["tool_events"][0]["proof"], "denied", "rung {rung}");
        assert_eq!(
            d["tool_events"][0]["result"], "The user said no to this call, so it did not run.",
            "rung {rung}"
        );
        let message = tool_message_for(&d, "c1");
        assert_eq!(
            message["content"], "The user said no to this call, so it did not run.",
            "rung {rung}"
        );
    }
}

#[test]
fn world_acting_asks_below_full_auto_and_runs_at_the_top_rungs() {
    // Updated for Phase 7, with the reason stated: this
    // test used to assert the Phase 6 interim rule (a
    // world-acting call asks at every rung, the top one
    // included). Phase 7 replaced the interim rules with
    // the approvals ladder when approvals_enabled is on,
    // and under the ladder Full auto and Full access let
    // a world-acting call with no blocked app run. The
    // interim rule itself still lives in
    // policy::interim_ask_reason and applies when
    // approvals are switched off.
    let (mut s, lookups) = begin_counting(1);
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "needs_ask", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_tool_approval");
    assert_eq!(d["tool"], "needs_ask");
    assert_eq!(d["class"], "world_acting");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);

    let (mut s, lookups) = begin_counting(3);
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "needs_ask", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    assert_eq!(d["tool_events"][0]["proof"], "executed");
    assert_eq!(d["tool_events"][0]["approval"], "not_asked");
    assert_eq!(d["tool_events"][0]["rung"], 3);
}

#[test]
fn network_read_from_context_asks_but_user_words_runs() {
    // Updated for Phase 7, with the reason stated: this
    // test used to run at rung 0 under the Phase 6
    // interim rules, where rung 0 had no special force.
    // Under the Phase 7 ladder rung 0 is Confirm
    // everything, which asks before every call, reads
    // included, so the provenance split (context asks,
    // user words run) is exercised at rung 1, Confirm
    // risky actions, where the ladder draws that line.
    // Built from context: parks, because the fetch itself
    // is the leak.
    let (mut s, lookups) = begin_counting(1);
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "fetch",
        "{\"url\":\"https://example.com\",\"source\":\"context\"}",
    )])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_tool_approval");
    assert_eq!(d["tool"], "fetch");
    assert_eq!(d["class"], "network_read");
    assert_eq!(d["arguments"]["source"], "context");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);

    // From the user's own words: runs without parking.
    let (mut s, lookups) = begin_counting(1);
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "fetch",
        "{\"url\":\"https://example.com\",\"source\":\"user_words\"}",
    )])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    assert_eq!(d["tool_events"][0]["proof"], "executed");
}

#[test]
fn decision_with_no_ask_waiting_changes_nothing() {
    let (mut s, lookups) = begin_counting(0);
    let d = decision(&mut s, true);
    assert_eq!(d["action"], "state");
    assert!(d["error"]
        .as_str()
        .unwrap()
        .contains("not waiting for a tool approval"));
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
}

// -- Phase 7: the approvals ladder in the loop ---------

/// A Phase 7 fake registry: the counting tools plus an
/// alarm tool and open_app (both world-acting), and a
/// counter for approval grants noted through the
/// registry hook.
struct Phase7Registry {
    lookups: Arc<AtomicUsize>,
    notes: Arc<AtomicUsize>,
}

impl Phase7Registry {
    fn new() -> (Phase7Registry, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let lookups = Arc::new(AtomicUsize::new(0));
        let notes = Arc::new(AtomicUsize::new(0));
        (
            Phase7Registry {
                lookups: lookups.clone(),
                notes: notes.clone(),
            },
            lookups,
            notes,
        )
    }
}

impl ToolRegistry for Phase7Registry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        ToolOutcome::ok(format!("{name} ran"))
    }

    fn note_tool_approval(&self, _name: &str, _arguments: &Value, _rung: u32, _at_unix: i64) {
        self.notes.fetch_add(1, Ordering::SeqCst);
    }

    fn tool_schemas(&self) -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "needs_ask",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "locate",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "calc",
                    "parameters": {
                        "type": "object",
                        "properties": { "expr": { "type": "string" } },
                    },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "set_alarm",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "time": { "type": "string" },
                            "package": { "type": "string" },
                        },
                    },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "open_app",
                    "parameters": {
                        "type": "object",
                        "properties": { "target": { "type": "string" } },
                    },
                },
            },
        ])
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        let class = match name {
            "needs_ask" | "set_alarm" | "open_app" => ToolClass::WorldActing,
            "locate" => ToolClass::Sensitive,
            "calc" => ToolClass::ReadOnly,
            _ => return None,
        };
        Some(ToolInfo {
            family: "phase7".to_owned(),
            class,
        })
    }
}

/// Begin a Phase 7 session at a rung with custom
/// settings and the Phase 7 registry installed.
fn begin_phase7(
    rung: u32,
    settings: &Settings,
) -> (AgentSession, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    ))
    .unwrap();
    v["approval_rung"] = serde_json::json!(rung);
    let (mut s, _) = AgentSession::begin(&v.to_string(), settings);
    let (registry, lookups, notes) = Phase7Registry::new();
    s.set_registry(Box::new(registry));
    (s, lookups, notes)
}

fn decision_word(session: &mut AgentSession, word: &str, at_unix: i64) -> Value {
    parse(
        &session.command(
            &serde_json::json!({
                "command": "tool_ask_decision",
                "decision": word,
                "at_unix": at_unix,
            })
            .to_string(),
        ),
    )
}

/// Park one needs_ask call at rung 1 and hand back the
/// await action.
fn park_needs_ask(s: &mut AgentSession) -> Value {
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "needs_ask", "{}")])]);
    let d = script.report(s);
    assert_eq!(d["action"], "await_tool_approval");
    d
}

#[test]
fn await_action_carries_the_prompt_rung_and_expiry() {
    let (mut s, lookups, _notes) = begin_phase7(1, &settings());
    let d = park_needs_ask(&mut s);
    assert_eq!(d["tool"], "needs_ask");
    assert_eq!(d["class"], "world_acting");
    assert_eq!(d["rung"], 1);
    assert_eq!(d["expires_secs"], 180);
    let prompt = &d["prompt"];
    assert!(prompt["title"].as_str().unwrap().contains("needs_ask"));
    assert!(prompt["what"].as_str().unwrap().contains("needs_ask"));
    assert_eq!(prompt["app_label"], "No app is involved.");
    assert!(prompt["changes"]
        .as_str()
        .unwrap()
        .contains("carries the action out"));
    assert_eq!(prompt["may_auto_continue"], false);
    assert_eq!(prompt["standing_offered"], true);
    assert_eq!(prompt["non_waivable"], Value::Null);
    // The legacy reason is the prompt's what-plus-changes.
    let reason = d["reason"].as_str().unwrap();
    assert!(
        reason.starts_with(prompt["what"].as_str().unwrap()),
        "{reason}"
    );
    assert!(
        reason.contains(prompt["changes"].as_str().unwrap()),
        "{reason}"
    );
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
}

#[test]
fn allow_once_runs_the_head_and_mints_the_registry_grant() {
    let (mut s, lookups, notes) = begin_phase7(1, &settings());
    park_needs_ask(&mut s);
    let d = decision_word(&mut s, "allow_once", 111);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    assert_eq!(notes.load(Ordering::SeqCst), 1);
    let event = &d["tool_events"][0];
    assert_eq!(event["proof"], "executed");
    assert_eq!(event["approval"], "allowed_once");
    assert_eq!(event["rung"], 1);
    assert_eq!(event["class"], "world_acting");
    assert!(d.get("standing_update").is_none());
}

#[test]
fn deny_once_records_the_denial_and_mints_no_grant() {
    let (mut s, lookups, notes) = begin_phase7(1, &settings());
    park_needs_ask(&mut s);
    let d = decision_word(&mut s, "deny_once", 112);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert_eq!(notes.load(Ordering::SeqCst), 0);
    let event = &d["tool_events"][0];
    assert_eq!(event["proof"], "denied");
    assert_eq!(event["approval"], "denied_once");
    assert_eq!(event["result"], TOOL_DENIED_TEXT);
    assert!(d.get("standing_update").is_none());
}

#[test]
fn always_allow_emits_a_standing_update_and_later_calls_use_it() {
    // The once-per-request cap is switched off here by
    // its named opt-out, so the second identical call is
    // decided by the standing answer alone; with the cap
    // on, the cap would (correctly) refuse the repeat
    // before the standing answer mattered.
    let mut st = settings();
    st.approval_action_once_per_request = false;
    let (mut s, lookups, _notes) = begin_phase7(1, &st);
    park_needs_ask(&mut s);
    let d = decision_word(&mut s, "always_allow", 222);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    assert_eq!(d["tool_events"][0]["approval"], "always_allow");
    let update = &d["standing_update"];
    assert_eq!(update["id"], "standing-1-222");
    assert_eq!(update["tool"], "needs_ask");
    assert_eq!(update["decision"], "allow");
    assert_eq!(update["created_at_unix"], 222);
    assert_eq!(update["expires_at_unix"], Value::Null);
    assert_eq!(update["app_package"], Value::Null);

    // The same call again resolves by the standing
    // answer: no park, and the event says so.
    let mut script = Script::new(vec![tool_outcome(vec![call("c2", "needs_ask", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 2);
    assert_eq!(d["tool_events"][0]["proof"], "executed");
    assert_eq!(d["tool_events"][0]["approval"], "standing_answer");
}

#[test]
fn always_deny_saves_a_standing_deny_that_stops_later_calls() {
    let (mut s, lookups, _notes) = begin_phase7(1, &settings());
    park_needs_ask(&mut s);
    let d = decision_word(&mut s, "always_deny", 333);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert_eq!(d["tool_events"][0]["proof"], "denied");
    assert_eq!(d["tool_events"][0]["approval"], "always_deny");
    assert_eq!(d["standing_update"]["decision"], "deny");
    assert_eq!(d["standing_update"]["id"], "standing-1-333");

    // The same call again is stopped by the standing
    // answer: proof "denied", approval "standing_answer",
    // and no park.
    let mut script = Script::new(vec![tool_outcome(vec![call("c2", "needs_ask", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    let event = &d["tool_events"][0];
    assert_eq!(event["proof"], "denied");
    assert_eq!(event["approval"], "standing_answer");
    assert!(
        event["result"]
            .as_str()
            .unwrap()
            .contains("standing answer"),
        "{}",
        event["result"]
    );
}

#[test]
fn always_deny_on_a_non_waivable_park_degrades_to_deny_once() {
    let (mut s, lookups, _notes) = begin_phase7(1, &settings());
    // The location ask is non-waivable: its prompt offers
    // no standing answer.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "locate", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_tool_approval");
    assert_eq!(d["prompt"]["standing_offered"], false);
    assert_eq!(d["prompt"]["non_waivable"], "location_ask");

    let d = decision_word(&mut s, "always_deny", 444);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert_eq!(d["tool_events"][0]["proof"], "denied");
    assert_eq!(d["tool_events"][0]["approval"], "denied_once");
    assert!(d.get("standing_update").is_none());
    assert!(trail_text(&d).contains("offered no standing answer"));
}

#[test]
fn expired_refuses_when_auto_continue_cannot_apply() {
    let (mut s, lookups, _notes) = begin_phase7(1, &settings());
    let d = park_needs_ask(&mut s);
    assert_eq!(d["prompt"]["may_auto_continue"], false);
    let d = decision_word(&mut s, "expired", 555);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    let event = &d["tool_events"][0];
    assert_eq!(event["proof"], "denied");
    assert_eq!(event["approval"], "expired_unanswered");
    assert_eq!(event["result"], TOOL_ASK_EXPIRED_TEXT);
}

#[test]
fn expired_auto_continues_only_when_the_park_and_the_switch_allow_it() {
    // Auto-continue on, and a read-only ask at Confirm
    // everything, which the approvals module itself
    // classifies as auto-continuable: the expired ask
    // runs the call with the auto_continued word.
    let mut st = settings();
    st.approval_auto_continue = true;
    let (mut s, lookups, _notes) = begin_phase7(0, &st);
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "calc",
        "{\"expr\":\"1+1\"}",
    )])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_tool_approval");
    assert_eq!(d["prompt"]["may_auto_continue"], true);
    let d = decision_word(&mut s, "expired", 666);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    assert_eq!(d["tool_events"][0]["proof"], "executed");
    assert_eq!(d["tool_events"][0]["approval"], "auto_continued");
    assert!(trail_text(&d).contains("went ahead unanswered under auto-continue"));

    // The same park with the switch off refuses instead.
    let (mut s, lookups, _notes) = begin_phase7(0, &settings());
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "calc",
        "{\"expr\":\"1+1\"}",
    )])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "await_tool_approval");
    assert_eq!(d["prompt"]["may_auto_continue"], false);
    let d = decision_word(&mut s, "expired", 667);
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert_eq!(d["tool_events"][0]["approval"], "expired_unanswered");
}

#[test]
fn once_per_request_refuses_the_second_identical_action() {
    let (mut s, lookups, _notes) = begin_phase7(2, &settings());
    let mut script = Script::new(vec![tool_outcome(vec![
        call("c1", "set_alarm", "{\"time\":\"07:00\"}"),
        call("c2", "set_alarm", "{\"time\":\"07:00\"}"),
    ])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["proof"], "executed");
    assert_eq!(events[0]["approval"], "not_asked");
    assert_eq!(events[1]["proof"], "refused");
    assert_eq!(events[1]["approval"], "blocked");
    assert!(
        events[1]["result"]
            .as_str()
            .unwrap()
            .contains("once-per-request"),
        "{}",
        events[1]["result"]
    );
    let message = tool_message_for(&d, "c2");
    assert!(message["content"]
        .as_str()
        .unwrap()
        .contains("once-per-request"));
}

#[test]
fn per_request_cap_refuses_the_fourth_distinct_action() {
    let (mut s, lookups, _notes) = begin_phase7(2, &settings());
    // The default cap is 3 action tools per request.
    let calls: Vec<Value> = (0..4)
        .map(|i| {
            call(
                &format!("c{i}"),
                "set_alarm",
                &format!("{{\"time\":\"0{i}:00\"}}"),
            )
        })
        .collect();
    let mut script = Script::new(vec![tool_outcome(calls)]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 3);
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 4);
    for event in &events[..3] {
        assert_eq!(event["proof"], "executed");
    }
    assert_eq!(events[3]["proof"], "refused");
    assert_eq!(events[3]["approval"], "blocked");
    let result = events[3]["result"].as_str().unwrap();
    assert!(result.contains("cap of 3"), "{result}");
    assert!(
        result.contains("approval_max_action_tools_per_request"),
        "{result}"
    );
}

#[test]
fn floor_denial_never_calls_the_registry() {
    let (mut s, lookups, _notes) = begin_phase7(3, &settings());
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c1",
        "open_app",
        "{\"target\":\"com.venmo\"}",
    )])]);
    let d = script.report(&mut s);
    // No park, no run: the floor stops it outright, even
    // at Full access.
    assert_eq!(d["action"], "call_model");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    let event = &d["tool_events"][0];
    assert_eq!(event["proof"], "refused");
    assert_eq!(event["approval"], "blocked");
    assert_eq!(event["class"], "world_acting");
    assert_eq!(event["rung"], 3);
    assert!(
        event["result"].as_str().unwrap().contains("blocked floor"),
        "{}",
        event["result"]
    );
}

// -- F-1: unclassified executable names are refused ---

/// A registry that breaks the contract on purpose: it
/// offers a schema for ghost_tool and its lookup would
/// execute it (counting every run), but tool_info
/// returns None for every name.
struct UnclassifiedRegistry {
    lookups: Arc<AtomicUsize>,
}

impl UnclassifiedRegistry {
    fn new() -> (UnclassifiedRegistry, Arc<AtomicUsize>) {
        let lookups = Arc::new(AtomicUsize::new(0));
        (
            UnclassifiedRegistry {
                lookups: lookups.clone(),
            },
            lookups,
        )
    }
}

impl ToolRegistry for UnclassifiedRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        ToolOutcome::ok(format!("{name} ran"))
    }

    fn tool_schemas(&self) -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "ghost_tool",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
        ])
    }

    fn tool_info(&self, _name: &str) -> Option<ToolInfo> {
        None
    }
}

#[test]
fn unclassified_executable_call_is_refused_and_never_runs() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    );
    let (registry, lookups) = UnclassifiedRegistry::new();
    s.set_registry(Box::new(registry));
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "ghost_tool", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(
        lookups.load(Ordering::SeqCst),
        0,
        "the unclassified call must never reach the registry lookup"
    );
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["name"], "ghost_tool");
    assert_eq!(events[0]["proof"], "refused");
    assert_eq!(events[0]["approval"], "blocked");
    assert_eq!(events[0]["is_error"], true);
    let result = events[0]["result"].as_str().unwrap();
    assert!(result.contains("ghost_tool"), "{result}");
    assert!(result.contains("registry contract violation"), "{result}");
    let message = tool_message_for(&d, "c1");
    assert_eq!(message["content"], events[0]["result"]);
    let trail = trail_text(&d);
    assert!(trail.contains("registry contract violation"), "{trail}");
    assert!(trail.contains("ghost_tool"), "{trail}");
}

#[test]
fn empty_registry_unclassified_call_still_gets_no_tools_text() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "look things up" }]),
    );
    // No registry installed: the EmptyRegistry default,
    // which offers no schemas at all.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let message = tool_message_for(&d, "c1");
    assert_eq!(message["content"], NO_TOOLS_TEXT);
    assert_eq!(d["tool_events"][0]["result"], NO_TOOLS_TEXT);
    // The unclassified call is named in the log rather
    // than passing silently.
    let trail = trail_text(&d);
    assert!(trail.contains("read"), "{trail}");
    assert!(trail.contains("unclassified"), "{trail}");
}

#[test]
fn chat_only_loads_zero_tool_schemas() {
    // A plain chat session: no families in begin, the
    // empty registry installed by default.
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "just chatting" }]),
    );
    // The assembly seam: no part is a tool family, and
    // the tool-schema token total is zero.
    let assembly = s.last_assembly().expect("assembly report");
    let standing = [
        "identity",
        "environment",
        "skills_index",
        "memory_recall",
        "workspace_notes",
        "playbook",
        "perception",
    ];
    let tool_parts: Vec<&Value> = assembly["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| !standing.contains(&p["name"].as_str().unwrap()))
        .collect();
    assert!(tool_parts.is_empty(), "{tool_parts:?}");
    let tool_schema_tokens: u64 = tool_parts
        .iter()
        .map(|p| p["loaded"].as_u64().unwrap())
        .sum();
    assert_eq!(tool_schema_tokens, 0);
    // The empty registry offers zero schemas itself.
    assert_eq!(EmptyRegistry.tool_schemas(), serde_json::json!([]));
    // And a tool call still resolves to the honest
    // no-tools text.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let message = tool_message_for(&d, "c1");
    assert_eq!(message["content"], NO_TOOLS_TEXT);
}

#[test]
fn default_identity_core_loads_388_tokens_with_no_identity_refusal() {
    // A begin with no identity of its own charges the
    // settings identity core with the armor line stapled
    // on and, since 0.36.3, the dictation robustness
    // block after it (its switch is on by default): 433
    // chars of core plus one newline plus the armor line
    // plus one newline plus the 793 char block estimates
    // to 388 tokens, under the local identity cap, so no
    // refusal names the identity part. The pre-0.36.3
    // total was 189; the block alone estimates to 199
    // tokens and the growth is exactly that.
    let st = Settings::default();
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "just chatting" }]),
    ))
    .unwrap();
    v["identity"] = serde_json::json!("");
    let (_s, out) = AgentSession::begin(&v.to_string(), &st);
    let first = parse(&out);
    assert_eq!(first["action"], "call_model");
    let assembly = &first["assembly"];
    assert_eq!(assembly["ok"], true);
    let identity = assembly["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "identity")
        .expect("identity part in the assembly record");
    assert_eq!(identity["loaded"], 388);
    assert_eq!(estimate_tokens(&st.dictation_robustness_block), 199);
    let refusals = assembly["refusals"].as_array().unwrap();
    assert!(
        refusals
            .iter()
            .all(|r| !r.as_str().unwrap().contains("identity")),
        "{refusals:?}"
    );
    // The block text itself rides in the lead system
    // message, inside the identity part.
    let lead = first["messages"][0]["content"].as_str().unwrap();
    assert!(lead.contains(&st.dictation_robustness_block), "{lead}");
}

#[test]
fn dictation_switch_off_loads_the_pre_0363_identity_of_189_tokens() {
    // With dictation_robustness_enabled off, begin
    // behaves exactly as it did before 0.36.3: the
    // identity is the core plus one newline plus the
    // armor line, 189 tokens, and no dictation block
    // text rides in the lead system message.
    let st = Settings {
        dictation_robustness_enabled: false,
        ..Default::default()
    };
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "just chatting" }]),
    ))
    .unwrap();
    v["identity"] = serde_json::json!("");
    let (_s, out) = AgentSession::begin(&v.to_string(), &st);
    let first = parse(&out);
    assert_eq!(first["action"], "call_model");
    let assembly = &first["assembly"];
    assert_eq!(assembly["ok"], true);
    let identity = assembly["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "identity")
        .expect("identity part in the assembly record");
    assert_eq!(identity["loaded"], 189);
    let lead = first["messages"][0]["content"].as_str().unwrap();
    assert!(!lead.contains(&st.dictation_robustness_block), "{lead}");
}

// -- Phase 9: provenance stamping, checkpoints, resume ---

#[test]
fn trace_check_finds_exact_quotes_and_paraphrases_only() {
    let messages = vec![serde_json::json!({
        "role": "user",
        "content": "Remember this: I take my coffee black.",
    })];
    // An exact quote of part of the user's typing traces.
    assert!(traces_to_user_words("I take my coffee black", &messages));
    // A paraphrase sharing at least 80 percent of its
    // distinct words traces, even in a different order.
    let plain = vec![serde_json::json!({
        "role": "user",
        "content": "remember this I take my coffee black",
    })];
    assert!(traces_to_user_words("my coffee I take black", &plain));
    // Unrelated text does not trace.
    assert!(!traces_to_user_words(
        "the gate code is four four two one",
        &messages
    ));
    // Empty text never traces.
    assert!(!traces_to_user_words("", &messages));
    // Array content parts count as the user's typing.
    let part_messages = vec![serde_json::json!({
        "role": "user",
        "content": [{ "type": "text", "text": "I take my coffee black." }],
    })];
    assert!(traces_to_user_words(
        "I take my coffee black",
        &part_messages
    ));
    // Assistant text is not the user's typing.
    let assistant_messages = vec![serde_json::json!({
        "role": "assistant",
        "content": "I take my coffee black.",
    })];
    assert!(!traces_to_user_words(
        "I take my coffee black",
        &assistant_messages
    ));
}

#[test]
fn stamp_only_the_trace_check_can_produce_user_words() {
    let messages = vec![serde_json::json!({
        "role": "user",
        "content": "Remember this: I take my coffee black.",
    })];
    // Traced text is stamped user_words.
    let mut args = serde_json::json!({ "text": "I take my coffee black" });
    stamp_remember_provenance(&mut args, &messages);
    assert_eq!(args["derived_from"], "user_words");
    // The model lying with derived_from user_words on
    // untraced text is overwritten with "derived".
    let mut args = serde_json::json!({
        "text": "the gate code is four four two one",
        "derived_from": "user_words",
    });
    stamp_remember_provenance(&mut args, &messages);
    assert_eq!(args["derived_from"], "derived");
    // A known outside source label survives stamping.
    let mut args = serde_json::json!({
        "text": "the gate code is four four two one",
        "derived_from": "tool_output",
    });
    stamp_remember_provenance(&mut args, &messages);
    assert_eq!(args["derived_from"], "tool_output");
    // An unknown label falls back to "derived".
    let mut args = serde_json::json!({
        "text": "the gate code is four four two one",
        "derived_from": "telepathy",
    });
    stamp_remember_provenance(&mut args, &messages);
    assert_eq!(args["derived_from"], "derived");
}

fn begin_thread_json(thread_id: &str, extra: Value) -> String {
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    ))
    .unwrap();
    v["thread_id"] = serde_json::json!(thread_id);
    if let Value::Object(map) = extra {
        for (k, val) in map {
            v[k] = val;
        }
    }
    v.to_string()
}

#[test]
fn checkpoint_rides_every_action_and_clears_at_the_end() {
    let settings = settings();
    let (mut s, first) =
        AgentSession::begin(&begin_thread_json("t1", serde_json::json!({})), &settings);
    let first = parse(&first);
    let cp = &first["checkpoint"];
    assert_eq!(cp["thread_id"], "t1");
    assert_eq!(cp["state"], "running");
    assert_eq!(cp["current_step"], 1);
    assert_eq!(cp["steps_used"], 0);
    // Two messages ride the checkpoint: the standing
    // system message begin inserted, then the user
    // message the run was begun with.
    assert_eq!(cp["messages"].as_array().unwrap().len(), 2);

    let mut script = Script::new(vec![text_outcome("all done")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    // A terminal run's checkpoint is the clear marker.
    assert_eq!(
        d["checkpoint"],
        serde_json::json!({ "thread_id": "t1", "clear": true })
    );
}

#[test]
fn no_checkpoint_when_the_switch_is_off_or_the_thread_is_empty() {
    let mut off = settings();
    off.memory_checkpoint_enabled = false;
    let (_s, first) = AgentSession::begin(&begin_thread_json("t1", serde_json::json!({})), &off);
    assert!(parse(&first).get("checkpoint").is_none());

    let settings = settings();
    let (_s, first) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "go" }]),
    );
    assert!(first.get("checkpoint").is_none());
}

#[test]
fn resume_continues_step_counts_and_the_ceiling_still_binds() {
    let mut st = settings();
    st.agent_max_steps = 2;
    // Run 1: one tool step, then take its checkpoint.
    let (mut s, first) = AgentSession::begin(&begin_thread_json("t1", serde_json::json!({})), &st);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{\"i\":1}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 2);
    let cp = d["checkpoint"].clone();
    assert_eq!(cp["steps_used"], 1);
    assert_eq!(cp["current_step"], 2);

    // Run 2: a new session resumed from that checkpoint,
    // carrying the checkpoint's messages.
    let resume = serde_json::json!({
        "steps_used": cp["steps_used"],
        "current_step": cp["current_step"],
        "plan_text": cp["plan_text"],
    });
    let mut v: Value = serde_json::from_str(&begin_thread_json(
        "t1",
        serde_json::json!({ "resume": resume }),
    ))
    .unwrap();
    v["messages"] = cp["messages"].clone();
    let (mut s2, first2) = AgentSession::begin(&v.to_string(), &st);
    let first2 = parse(&first2);
    assert_eq!(first2["action"], "call_model");
    // The next step number and the used count continue.
    assert_eq!(first2["step"], 2);
    assert_eq!(first2["checkpoint"]["steps_used"], 1);
    assert_eq!(first2["checkpoint"]["current_step"], 2);
    assert!(
        trail_text(&first2)
            .contains("run resumed from a checkpoint at step 2 with 1 steps already used"),
        "{}",
        trail_text(&first2)
    );

    // The ceiling still stops the resumed run: one more
    // step lands at the ceiling, the next report crosses
    // it and finishes with the ceiling report.
    let mut script = Script::new(vec![
        tool_outcome(vec![call("c2", "read", "{\"i\":2}")]),
        tool_outcome(vec![call("c3", "read", "{\"i\":3}")]),
    ]);
    let d = script.report(&mut s2);
    assert_eq!(d["action"], "call_model");
    let d = script.report(&mut s2);
    assert_eq!(d["action"], "finished");
    assert!(
        d["report"]
            .as_str()
            .unwrap()
            .contains("step ceiling of 2 steps"),
        "{}",
        d["report"]
    );
}

#[test]
fn resume_at_the_ceiling_clamps_steps_used() {
    let mut st = settings();
    st.agent_max_steps = 2;
    let extra = serde_json::json!({
        "resume": { "steps_used": 99, "current_step": 3, "plan_text": "1. Only step" },
    });
    let (mut s, first) = AgentSession::begin(&begin_thread_json("t1", extra), &st);
    let first = parse(&first);
    assert_eq!(first["checkpoint"]["steps_used"], 2);
    // The resumed plan rides along in the checkpoint.
    assert_eq!(first["checkpoint"]["plan_text"], "1. Only step");
    assert_eq!(
        first["checkpoint"]["plan_claimed"],
        serde_json::json!([false])
    );
    // Its first step report crosses the clamped ceiling
    // and finishes honestly.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{\"i\":1}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert!(
        d["report"]
            .as_str()
            .unwrap()
            .contains("step ceiling of 2 steps"),
        "{}",
        d["report"]
    );
}

/// A stub registry offering only the Bash and Glob tool
/// schemas, for the text-announcement honesty tests.
struct BashGlobRegistry;

impl ToolRegistry for BashGlobRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        ToolOutcome::ok(format!("{name} ran"))
    }

    fn tool_schemas(&self) -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "Bash",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "Glob",
                    "parameters": { "type": "object", "properties": {} },
                },
            },
        ])
    }
}

#[test]
fn text_announced_unoffered_tools_ride_the_finish() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "search the code" }]),
    );
    s.set_registry(Box::new(BashGlobRegistry));
    let reply = "Tool call: Grep\n{\"pattern\": \"x\"}\n\nLet me run this.";
    let mut script = Script::new(vec![text_outcome(reply)]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    // The run does not close as a clean success: the
    // plain line naming Grep rides both the report and
    // the stored reply text, and the state is done.
    let line = "The model asked for tools this app does not have (Grep), written as text in its reply instead of real tool calls, so that work did not run.";
    assert_eq!(d["report"], line);
    assert!(d["text"].as_str().unwrap().ends_with(line));
    assert_eq!(d["text"], format!("{reply}\n\n{line}"));
    assert_eq!(s.state(), RunState::Done);
    assert!(
        trail_text(&d).contains("tools this run did not offer (Grep)"),
        "{}",
        trail_text(&d)
    );
}

#[test]
fn text_announced_offered_tool_finishes_clean() {
    let settings = settings();
    let (mut s, _) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "list the files" }]),
    );
    s.set_registry(Box::new(BashGlobRegistry));
    let reply = "Tool call: Bash\n{\"command\": \"ls\"}";
    let mut script = Script::new(vec![text_outcome(reply)]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    // Bash was offered, so nothing is flagged: the
    // finish stays clean and the text is unchanged.
    assert_eq!(d["report"], "");
    assert_eq!(d["text"], reply);
    assert_eq!(s.state(), RunState::Done);
}

#[test]
fn emitted_tool_event_deltas_never_repeat_a_call() {
    // The Drive 1 shape from the 0.36.0 emulator run,
    // pinned at the recording layer: one report carries
    // two calls in a single batch, a read-only call that
    // runs without asking and a world-acting call that
    // parks for an answer. The session emits each call's
    // tool event exactly once, in the tool_events delta
    // of exactly one action, so a shell that applies
    // every action's delta once sees each call once.
    let (mut s, _lookups) = begin_counting(1);
    let mut script = Script::new(vec![
        tool_outcome(vec![
            call("c1", "calc", "{}"),
            call("c2", "needs_ask", "{}"),
        ]),
        text_outcome("all done"),
    ]);

    // Every action the run hands back, in order: the
    // report answer (the batch parks on the second call),
    // the decision answer (the parked call runs), and the
    // final report answer (a text outcome finishes).
    let report_answer = script.report(&mut s);
    assert_eq!(report_answer["action"], "await_tool_approval");
    let decision_answer = decision(&mut s, true);
    assert_eq!(decision_answer["action"], "call_model");
    let final_answer = script.report(&mut s);
    assert_eq!(final_answer["action"], "finished");

    // Collect the tool_events arrays from every action
    // into one list, the way the shell's run ledger
    // accumulates them.
    let mut events: Vec<Value> = Vec::new();
    for action in [&report_answer, &decision_answer, &final_answer] {
        if let Some(delta) = action["tool_events"].as_array() {
            events.extend(delta.iter().cloned());
        }
    }

    // The deltas are disjoint and complete: two events
    // in total, one per call, and no event repeats.
    assert_eq!(events.len(), 2, "{events:?}");
    let needs_ask: Vec<&Value> = events.iter().filter(|e| e["name"] == "needs_ask").collect();
    assert_eq!(needs_ask.len(), 1, "{events:?}");
    assert_eq!(needs_ask[0]["approval"], "allowed_once");
    let calc: Vec<&Value> = events.iter().filter(|e| e["name"] == "calc").collect();
    assert_eq!(calc.len(), 1, "{events:?}");
    for (i, a) in events.iter().enumerate() {
        for b in &events[i + 1..] {
            assert_ne!(a, b, "tool event emitted twice: {a}");
        }
    }
}

/// A begin JSON with the standing parts set by the
/// caller: identity, environment, and skills index ride
/// the standard begin shape with these values.
fn begin_standing_json(identity: &str, environment: &str, skills_index: &str) -> String {
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    ))
    .unwrap();
    v["identity"] = serde_json::json!(identity);
    v["environment"] = serde_json::json!(environment);
    v["skills_index"] = serde_json::json!(skills_index);
    v.to_string()
}

/// The identity begin computes from a begin identity:
/// the identity itself with the settings armor line
/// stapled on, then the dictation robustness block when
/// its switch is on, exactly as the assembly charges
/// for it.
fn expected_identity(settings: &Settings, identity: &str) -> String {
    let mut out = identity.to_owned();
    if !settings.agent_armor_line.is_empty() && !out.contains(&settings.agent_armor_line) {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&settings.agent_armor_line);
    }
    if settings.dictation_robustness_enabled
        && !settings.dictation_robustness_block.is_empty()
        && !out.contains(&settings.dictation_robustness_block)
    {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&settings.dictation_robustness_block);
    }
    out
}

#[test]
fn standing_context_rides_as_the_lead_system_message() {
    let settings = settings();
    let (_s, first) = AgentSession::begin(
        &begin_standing_json(
            "You are AlphaAide.",
            "Phone, chat section.",
            "skills: none listed",
        ),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    // The lead message is the standing system message:
    // identity (armor line included), environment, and
    // skills index, in that order, joined by blank lines.
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!("{identity}\n\nPhone, chat section.\n\nskills: none listed");
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], joined);
    let content = messages[0]["content"].as_str().unwrap();
    let identity_at = content.find("You are AlphaAide.").unwrap();
    let environment_at = content.find("Phone, chat section.").unwrap();
    let skills_at = content.find("skills: none listed").unwrap();
    assert!(identity_at < environment_at && environment_at < skills_at);
    assert!(content.contains(&settings.agent_armor_line));
    // The conversation follows the standing message.
    assert_eq!(messages[1]["role"], "user");
    assert_eq!(messages[1]["content"], "do the job");
}

#[test]
fn standing_context_with_empty_parts_is_the_identity_alone() {
    let settings = settings();
    let (_s, first) = AgentSession::begin(
        &begin_standing_json("You are AlphaAide.", "", ""),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(
        messages[0]["content"],
        expected_identity(&settings, "You are AlphaAide.")
    );
    assert_eq!(messages[1]["role"], "user");
    // The trail names only the part that rode.
    let trail = trail_text(&first);
    assert!(
        trail.contains("standing context rides as the lead system message: identity (about"),
        "{trail}"
    );
}

#[test]
fn standing_context_is_not_duplicated_when_messages_already_lead_with_it() {
    let settings = settings();
    // A first begin builds the standing text.
    let (_s, first) = AgentSession::begin(
        &begin_standing_json(
            "You are AlphaAide.",
            "Phone, chat section.",
            "skills: none listed",
        ),
        &settings,
    );
    let first = parse(&first);
    let standing = first["messages"][0]["content"].as_str().unwrap().to_owned();

    // A resumed begin whose messages already lead with
    // that exact system text gains no second copy.
    let mut v: Value = serde_json::from_str(&begin_standing_json(
        "You are AlphaAide.",
        "Phone, chat section.",
        "skills: none listed",
    ))
    .unwrap();
    v["messages"] = serde_json::json!([
        { "role": "system", "content": standing },
        { "role": "user", "content": "do the job" },
    ]);
    let (_s2, second) = AgentSession::begin(&v.to_string(), &settings);
    let second = parse(&second);
    assert_eq!(second["action"], "call_model");
    let messages = second["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], standing);
    assert_eq!(messages[1]["role"], "user");
}

#[test]
fn capability_line_rides_bound_to_the_runs_families() {
    // 0.36.63: a run that installs chat_tools carries
    // the capability line naming only that family, and
    // no unbacked app is named anywhere in the lead.
    let settings = settings();
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "what can you do" }]),
    ))
    .unwrap();
    v["tool_families"] = serde_json::json!([{ "name": "chat_tools", "tokens": 100 }]);
    let (_s, first) = AgentSession::begin(&v.to_string(), &settings);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let messages = first["messages"].as_array().unwrap();
    let lead = messages[0]["content"].as_str().unwrap();
    assert!(lead.contains("Capabilities in this run"), "{lead}");
    assert!(lead.contains("open_app"), "{lead}");
    for banned in ["WhatsApp", "Gmail"] {
        assert!(!lead.contains(banned), "{banned} in: {lead}");
    }
    // Perception is not installed, so no screen claim.
    assert!(!lead.contains("perception tools"), "{lead}");
}

#[test]
fn standing_context_trail_line_names_the_parts_and_the_estimate() {
    let settings = settings();
    let (_s, first) = AgentSession::begin(
        &begin_standing_json(
            "You are AlphaAide.",
            "Phone, chat section.",
            "skills: none listed",
        ),
        &settings,
    );
    let first = parse(&first);
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!("{identity}\n\nPhone, chat section.\n\nskills: none listed");
    let line = format!(
        "standing context rides as the lead system message: identity, environment, skills index (about {} tokens)",
        estimate_tokens(&joined)
    );
    let trail = trail_text(&first);
    assert!(trail.contains(&line), "{trail}");
    // The line carries no standing text itself.
    assert!(!trail.contains("Phone, chat section."), "{trail}");
}

// -- 0.36.5: recall and playbook ride as begin content --
//
// The invariant pinned by the four tests below: the
// session charges for exactly the standing content it
// puts on the wire. The begin call carries the memory
// recall and playbook blocks as content, the session
// derives the token offers from that content, and the
// shed outcome is applied to the content itself before
// the lead system message is built, so a part can never
// be charged for and shed on paper while its full text
// still rides, and never ride while charged at zero.

/// A begin JSON carrying memory recall and playbook
/// content, with memory ids and playbook names, at the
/// given window and with the given tool families. The
/// identity, environment, and skills index are the usual
/// test ones from `begin_json`.
fn begin_parts_json(
    window: u64,
    tool_families: Value,
    memory_recall: &str,
    playbook: &str,
) -> String {
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    ))
    .unwrap();
    v["window_tokens"] = serde_json::json!(window);
    v["tool_families"] = tool_families;
    v["memory_recall"] = serde_json::json!(memory_recall);
    v["playbook"] = serde_json::json!(playbook);
    v["memory_ids"] = serde_json::json!([7, 9]);
    v["playbook_names"] = serde_json::json!(["morning routine"]);
    v.to_string()
}

fn assembly_part<'a>(assembly: &'a Value, name: &str) -> &'a Value {
    assembly["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("assembly part {name}"))
}

#[test]
fn recall_and_playbook_content_rides_charged_in_the_lead_message() {
    let settings = settings();
    let recall = "Remembered for you:\n- I take my coffee black.";
    let playbook = "Playbook morning routine:\n1. Check the gate first.";
    let (s, first) = AgentSession::begin(
        &begin_parts_json(4096, serde_json::json!([]), recall, playbook),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    // The lead system message carries all five standing
    // parts in order: identity, environment, skills
    // index, memory recall, playbook.
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!(
        "{identity}\n\nPhone, chat section.\n\nskills: none listed\n\n{recall}\n\n{playbook}"
    );
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], joined);
    let content = messages[0]["content"].as_str().unwrap();
    let mut at = 0;
    for needle in [
        "You are AlphaAide.",
        "Phone, chat section.",
        "skills: none listed",
        "I take my coffee black.",
        "Check the gate first.",
    ] {
        let found = content[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing or out of order in the lead message"))
            + at;
        at = found + needle.len();
    }
    // The assembly charged for exactly the content
    // given: each part's request is the estimate of its
    // text, and everything loaded whole at this window.
    let assembly = s.last_assembly().expect("assembly report");
    let skills = assembly_part(&assembly, "skills_index");
    assert_eq!(skills["requested"], estimate_tokens("skills: none listed"));
    assert_eq!(skills["loaded"], estimate_tokens("skills: none listed"));
    let memory = assembly_part(&assembly, "memory_recall");
    assert_eq!(memory["requested"], estimate_tokens(recall));
    assert_eq!(memory["loaded"], estimate_tokens(recall));
    assert_eq!(memory["memory_ids"], serde_json::json!([7, 9]));
    let play = assembly_part(&assembly, "playbook");
    assert_eq!(play["requested"], estimate_tokens(playbook));
    assert_eq!(play["loaded"], estimate_tokens(playbook));
    assert_eq!(play["skills"], serde_json::json!(["morning routine"]));
    // Perception is never a begin standing part: it
    // requests and loads 0.
    let perception = assembly_part(&assembly, "perception");
    assert_eq!(perception["requested"], 0);
    assert_eq!(perception["loaded"], 0);
    // The trail line names all five parts that rode.
    let line = format!(
        "standing context rides as the lead system message: identity, environment, skills index, memory recall, playbook (about {} tokens)",
        estimate_tokens(&joined)
    );
    let trail = trail_text(&first);
    assert!(trail.contains(&line), "{trail}");
}

#[test]
fn empty_recall_and_playbook_charge_zero_and_ride_nowhere() {
    let settings = settings();
    let (s, first) = AgentSession::begin(
        &begin_parts_json(4096, serde_json::json!([]), "", ""),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let assembly = s.last_assembly().expect("assembly report");
    let memory = assembly_part(&assembly, "memory_recall");
    assert_eq!(memory["requested"], 0);
    assert_eq!(memory["loaded"], 0);
    assert_eq!(memory["memory_ids"], serde_json::json!([]));
    let play = assembly_part(&assembly, "playbook");
    assert_eq!(play["requested"], 0);
    assert_eq!(play["loaded"], 0);
    assert_eq!(play["skills"], serde_json::json!([]));
    // The lead message is the three text parts only, and
    // no other system message appears in the payload.
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!("{identity}\n\nPhone, chat section.\n\nskills: none listed");
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["content"], joined);
    let system_count = messages.iter().filter(|m| m["role"] == "system").count();
    assert_eq!(system_count, 1);
    let trail = trail_text(&first);
    assert!(
        trail.contains(
            "standing context rides as the lead system message: identity, environment, skills index (about"
        ),
        "{trail}"
    );
}

#[test]
fn recall_shed_to_zero_does_not_ride_and_its_ids_are_empty() {
    // A 1024 token window, the smallest supported. The
    // standing load before shedding is the floor parts
    // (identity 284, environment 5, skills index 5) plus
    // a 400 token tool family, 250 of recall, and 600 of
    // playbook: 1544, plus 200 of reserves, over the
    // window by 720. Perception offers nothing, so memory
    // recall sheds its whole 250 to 0 and the playbook
    // sheds the remaining 470.
    let settings = settings();
    let recall = format!("{}coffee", "coffee ".repeat(142));
    assert_eq!(estimate_tokens(&recall), 250);
    let playbook = "p".repeat(2400);
    assert_eq!(estimate_tokens(&playbook), 600);
    let (s, first) = AgentSession::begin(
        &begin_parts_json(
            1024,
            serde_json::json!([{ "name": "files", "tokens": 400 }]),
            &recall,
            &playbook,
        ),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let assembly = s.last_assembly().expect("assembly report");
    let memory = assembly_part(&assembly, "memory_recall");
    assert_eq!(memory["requested"], 250);
    assert_eq!(memory["loaded"], 0);
    assert_eq!(memory["memory_ids"], serde_json::json!([]));
    // The shed recall text rides nowhere: the lead
    // message holds no trace of it.
    let messages = first["messages"].as_array().unwrap();
    let lead = messages[0]["content"].as_str().unwrap();
    assert!(!lead.contains("coffee"), "{lead}");
    assert!(
        messages
            .iter()
            .all(|m| !m["content"].as_str().unwrap_or("").contains("coffee")),
        "{messages:?}"
    );
    // The trail says both halves: the assembly shed the
    // part, and the session dropped the content.
    let trail = trail_text(&first);
    assert!(
        trail.contains("memory recall shed 250 tokens (from 250 to 0)"),
        "{trail}"
    );
    assert!(
        trail.contains("the memory recall content was dropped"),
        "{trail}"
    );
}

#[test]
fn recall_partially_shed_rides_cut_at_a_line_boundary() {
    // The same 1024 window. Standing before shedding:
    // floor parts 294, a 500 token tool family, and an
    // 82 token recall of eight 40 character lines, 876
    // in all, plus 200 of reserves, over the window by
    // 52. Memory recall sheds 52 and loads 30, so the
    // content is cut at a line boundary: two whole lines
    // (21 estimated tokens) fit the 30 token budget, the
    // third line (which would make 31) does not.
    let settings = settings();
    let lines: Vec<String> = (0..8)
        .map(|i| {
            let mut line = format!("recall line {i}");
            while line.len() < 40 {
                line.push('x');
            }
            line
        })
        .collect();
    let recall = lines.join("\n");
    assert_eq!(estimate_tokens(&recall), 82);
    let (s, first) = AgentSession::begin(
        &begin_parts_json(
            1024,
            serde_json::json!([{ "name": "files", "tokens": 500 }]),
            &recall,
            "",
        ),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let assembly = s.last_assembly().expect("assembly report");
    let memory = assembly_part(&assembly, "memory_recall");
    assert_eq!(memory["requested"], 82);
    assert_eq!(memory["loaded"], 30);
    // The lead message carries the first two lines and
    // none of the rest, and the estimate of what rode
    // matches the loaded value within one line's slack.
    let messages = first["messages"].as_array().unwrap();
    let lead = messages[0]["content"].as_str().unwrap();
    let kept = format!("{}\n{}", lines[0], lines[1]);
    assert!(lead.contains(&kept), "{lead}");
    for line in &lines[2..] {
        assert!(!lead.contains(line.as_str()), "{lead}");
    }
    let sent = estimate_tokens(&kept);
    assert!(sent <= 30, "sent {sent} over the loaded 30");
    assert!(30 - sent <= 11, "slack {} over one line", 30 - sent);
    // The trail names the cut and its budget.
    let trail = trail_text(&first);
    assert!(
        trail.contains("the memory recall content was cut to fit its loaded budget of 30 tokens"),
        "{trail}"
    );
}

// -- 0.36.9: pinned instructions ride as begin content --
//
// The pins follow the recall and playbook invariant: the
// begin call carries the pinned instructions as content,
// the session derives the charge from that content, and
// the pins ride as the last part of the lead system
// message under their heading. Pins shed whole, never
// cut, and they shed after memory recall and the
// playbook and before the skills index: identity and
// environment never shed.

/// A begin JSON carrying pins content on top of the
/// recall and playbook begin from `begin_parts_json`.
fn begin_pins_json(
    window: u64,
    tool_families: Value,
    memory_recall: &str,
    playbook: &str,
    pins: &str,
) -> String {
    let mut v: Value = serde_json::from_str(&begin_parts_json(
        window,
        tool_families,
        memory_recall,
        playbook,
    ))
    .unwrap();
    v["pins"] = serde_json::json!(pins);
    v.to_string()
}

#[test]
fn pins_content_rides_last_in_the_lead_message_charged_from_the_content() {
    let settings = settings();
    let recall = "Remembered for you:\n- I take my coffee black.";
    let playbook = "Playbook morning routine:\n1. Check the gate first.";
    let pins = "Always answer in plain words.";
    let (_s, first) = AgentSession::begin(
        &begin_pins_json(4096, serde_json::json!([]), recall, playbook, pins),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    // The lead system message carries all six standing
    // parts in order, the pins last, under their heading
    // line.
    let pins_part = format!("Pinned user instructions:\n{pins}");
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!(
        "{identity}\n\nPhone, chat section.\n\nskills: none listed\n\n{recall}\n\n{playbook}\n\n{pins_part}"
    );
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], joined);
    // The charge matches the content: the trail line's
    // estimate is the estimate of the exact joined text,
    // pins part included.
    let line = format!(
        "standing context rides as the lead system message: identity, environment, skills index, memory recall, playbook, pins (about {} tokens)",
        estimate_tokens(&joined)
    );
    let trail = trail_text(&first);
    assert!(trail.contains(&line), "{trail}");
}

#[test]
fn empty_pins_charge_zero_and_ride_nowhere() {
    let settings = settings();
    let (_s, first) = AgentSession::begin(
        &begin_pins_json(4096, serde_json::json!([]), "", "", ""),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    // The lead message is the three text parts only: no
    // pins heading anywhere, and the trail names no pins
    // part.
    let identity = expected_identity(&settings, "You are AlphaAide.");
    let joined = format!("{identity}\n\nPhone, chat section.\n\nskills: none listed");
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["content"], joined);
    assert!(
        messages.iter().all(|m| !m["content"]
            .as_str()
            .unwrap_or("")
            .contains("Pinned user instructions")),
        "{messages:?}"
    );
    let trail = trail_text(&first);
    assert!(
        trail.contains(
            "standing context rides as the lead system message: identity, environment, skills index (about"
        ),
        "{trail}"
    );
    assert!(
        !trail.contains("pinned instructions were dropped"),
        "{trail}"
    );
}

#[test]
fn pins_shed_whole_under_pressure_after_recall_and_playbook_skills_index_rides() {
    // The recall shed scenario at a 1024 token window:
    // memory recall sheds its whole 250 to 0 and the
    // playbook sheds 470 of its 600, leaving a
    // conversation budget of 100. The pins part estimates
    // to 207, over that budget, so the pins drop whole
    // while the skills index still rides.
    let settings = settings();
    let recall = format!("{}coffee", "coffee ".repeat(142));
    assert_eq!(estimate_tokens(&recall), 250);
    let playbook = "p".repeat(2400);
    assert_eq!(estimate_tokens(&playbook), 600);
    let pins = "x".repeat(800);
    let pins_part = format!("Pinned user instructions:\n{pins}");
    assert_eq!(estimate_tokens(&pins_part), 207);
    let (s, first) = AgentSession::begin(
        &begin_pins_json(
            1024,
            serde_json::json!([{ "name": "files", "tokens": 400 }]),
            &recall,
            &playbook,
            &pins,
        ),
        &settings,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let assembly = s.last_assembly().expect("assembly report");
    assert_eq!(assembly["conversation_budget"], 100);
    // Recall and playbook shed first, in that order.
    let memory = assembly_part(&assembly, "memory_recall");
    assert_eq!(memory["loaded"], 0);
    let play = assembly_part(&assembly, "playbook");
    assert_eq!(play["loaded"], 130);
    let shed: Vec<&str> = assembly["shed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l.as_str())
        .collect();
    let recall_at = shed
        .iter()
        .position(|l| l.starts_with("memory recall shed"))
        .expect("recall shed line");
    let playbook_at = shed
        .iter()
        .position(|l| l.starts_with("playbook shed"))
        .expect("playbook shed line");
    assert!(recall_at < playbook_at, "{shed:?}");
    // The pins rode nowhere, and the skills index rode.
    let messages = first["messages"].as_array().unwrap();
    let lead = messages[0]["content"].as_str().unwrap();
    assert!(lead.contains("skills: none listed"), "{lead}");
    assert!(!lead.contains("Pinned user instructions"), "{lead}");
    assert!(
        messages
            .iter()
            .all(|m| !m["content"].as_str().unwrap_or("").contains(&pins)),
        "{messages:?}"
    );
    // The trail says the pins were dropped whole.
    let trail = trail_text(&first);
    assert!(
        trail.contains("the pinned instructions were dropped whole"),
        "{trail}"
    );
}

// -- 0.36.3: dictation robustness scripted drives --------
//
// David dictates nearly everything, so his real input
// carries speech to text garbles. The fixtures below are
// his real garbles, verbatim: the dictated form and the
// clean reading it stands for.
//
//   dictated        clean reading
//   "Vivian"        Vivienne
//   "pool request"  pull request
//   "SAS"           SaaS
//   "skeliton"      skeleton
//   "ypdate"        update
//   "wither"        either
//   "Okove"         OK move forward
//   "gas jam PDF"   compile it into a PDF
//   "qwen Ford"     Qwen4
//   "favored it"    favorite it
//   "diagraphs"     diagrams
//
// Honesty note for both drives: a scripted drive proves
// the machinery and the sent context only. The canned
// model replies are written as the replies a model that
// resolved the jumbles would give; nothing here proves a
// live model resolves a jumble. What is proven is that
// the dictation block was in the lead system message the
// model was sent, that the session executed (or did not
// execute) the tool calls the script called for, and
// that the run landed where the clean reading leads.

/// The garble fixtures as (dictated, clean) pairs, kept
/// in one place so the drives below build their user
/// turns from the same table.
const DICTATION_GARBLES: [(&str, &str); 11] = [
    ("Vivian", "Vivienne"),
    ("pool request", "pull request"),
    ("SAS", "SaaS"),
    ("skeliton", "skeleton"),
    ("ypdate", "update"),
    ("wither", "either"),
    ("Okove", "OK move forward"),
    ("gas jam PDF", "compile it into a PDF"),
    ("qwen Ford", "Qwen4"),
    ("favored it", "favorite it"),
    ("diagraphs", "diagrams"),
];

#[test]
fn dictation_garble_fixtures_are_the_real_pairs() {
    // The fixture table itself is pinned, so a drive
    // below can never quietly drift away from the real
    // garbles it claims to use.
    assert_eq!(DICTATION_GARBLES.len(), 11);
    for (dictated, clean) in DICTATION_GARBLES {
        assert_ne!(dictated, clean);
    }
    assert!(DICTATION_GARBLES.contains(&("Vivian", "Vivienne")));
    assert!(DICTATION_GARBLES.contains(&("pool request", "pull request")));
    assert!(DICTATION_GARBLES.contains(&("SAS", "SaaS")));
    assert!(DICTATION_GARBLES.contains(&("skeliton", "skeleton")));
    assert!(DICTATION_GARBLES.contains(&("ypdate", "update")));
    assert!(DICTATION_GARBLES.contains(&("wither", "either")));
    assert!(DICTATION_GARBLES.contains(&("Okove", "OK move forward")));
    assert!(DICTATION_GARBLES.contains(&("gas jam PDF", "compile it into a PDF")));
    assert!(DICTATION_GARBLES.contains(&("qwen Ford", "Qwen4")));
    assert!(DICTATION_GARBLES.contains(&("favored it", "favorite it")));
    assert!(DICTATION_GARBLES.contains(&("diagraphs", "diagrams")));
}

#[test]
fn dictation_stay_on_task_drive_executes_the_clean_readings_tool_call() {
    // Stay-on-task drive: the user turns are dictated and
    // jumbled, built from the fixtures above. The clean
    // reading of the instruction is: check the pull
    // request, update the skeleton notes, either way keep
    // the diagrams, and tell Vivienne. The scripted model
    // answers with the tool call that clean instruction
    // would have produced (a read of the pull request),
    // then finishes. The assertions are on the machinery:
    // the lead system message the model was sent carries
    // the dictation block, the session executed that one
    // tool call, and the run finished on the original
    // task with the model's closing text.
    let settings = settings();
    assert!(settings.dictation_robustness_enabled);
    let (mut s, first) = begin(
        &settings,
        "act",
        serde_json::json!([
            { "role": "user", "content": "check the pool request and ypdate the skeliton notes, wither way keep the diagraphs in" },
            { "role": "user", "content": "and tell Vivian what the pool request says" },
        ]),
    );
    assert_eq!(first["action"], "call_model");
    // The sent context: the lead system message the model
    // was sent carries the dictation block.
    let lead = first["messages"][0]["content"].as_str().unwrap();
    assert_eq!(first["messages"][0]["role"], "system");
    assert!(
        lead.contains(&settings.dictation_robustness_block),
        "{lead}"
    );

    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![
        tool_outcome(vec![call(
            "c1",
            "echo",
            "{\"check\":\"pull request\"}",
        )]),
        text_outcome("the pull request is checked, the skeleton notes are updated, and Vivienne has the summary"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["step"], 2);
    // The session executed the clean reading's tool call:
    // exactly one tool event, for that call, with proof
    // executed.
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["name"], "echo");
    assert_eq!(events[0]["proof"], "executed");
    let message = tool_message_for(&d, "c1");
    assert_eq!(
        message["content"],
        "echo answered with {\"check\":\"pull request\"}"
    );

    // The run finishes on the original task.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["state"], "done");
    assert_eq!(d["steps_used"], 2);
    assert_eq!(
        d["text"],
        "the pull request is checked, the skeleton notes are updated, and Vivienne has the summary"
    );
}

#[test]
fn dictation_one_question_drive_runs_no_tool_before_the_answer() {
    // One-question drive: the dictated instruction has
    // two plausible readings that lead to different work.
    // "Okove" reads clean as OK move forward, but with
    // "gas jam PDF" in the same breath the step it waves
    // forward is genuinely unclear: move forward with the
    // PDF, or with the qwen Ford notes first. The scripted
    // model replies with one clarifying question and no
    // tool call. The session must execute zero tools
    // before the user's answer arrives; that fact is
    // asserted from the session's tool events (the first
    // run's action carries none), not from the reply text.
    // The answer then arrives as the next user turn, and
    // its run proceeds with the tool call.
    let settings = settings();
    let (mut s, first) = begin(
        &settings,
        "act",
        serde_json::json!([
            { "role": "user", "content": "Okove, and gas jam PDF with the qwen Ford notes" },
        ]),
    );
    assert_eq!(first["action"], "call_model");
    let lead = first["messages"][0]["content"].as_str().unwrap();
    assert!(
        lead.contains(&settings.dictation_robustness_block),
        "{lead}"
    );
    s.set_registry(Box::new(EchoRegistry));
    let mut script = Script::new(vec![text_outcome(
        "One question before I start: should I move forward with the PDF first, or with the Qwen4 notes first?",
    )]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(
        d["text"],
        "One question before I start: should I move forward with the PDF first, or with the Qwen4 notes first?"
    );
    // Zero tools executed before the answer: the tool
    // events this run emitted are empty.
    let events = d["tool_events"].as_array().unwrap();
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(s.state(), RunState::Done);

    // The user's answer arrives as the next turn, and the
    // new run for that turn proceeds: the scripted model
    // now calls the tool, the session executes it, and
    // the run finishes.
    let (mut s2, first2) = begin(
        &settings,
        "act",
        serde_json::json!([
            { "role": "user", "content": "Okove, and gas jam PDF with the qwen Ford notes" },
            { "role": "assistant", "content": "One question before I start: should I move forward with the PDF first, or with the Qwen4 notes first?" },
            { "role": "user", "content": "the PDF first, and favored it when it is done" },
        ]),
    );
    assert_eq!(first2["action"], "call_model");
    let lead2 = first2["messages"][0]["content"].as_str().unwrap();
    assert!(
        lead2.contains(&settings.dictation_robustness_block),
        "{lead2}"
    );
    s2.set_registry(Box::new(EchoRegistry));
    let mut script2 = Script::new(vec![
        tool_outcome(vec![call("c1", "echo", "{\"make\":\"pdf\"}")]),
        text_outcome("the PDF is compiled and favorited"),
    ]);
    let d = script2.report(&mut s2);
    assert_eq!(d["action"], "call_model");
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["name"], "echo");
    assert_eq!(events[0]["proof"], "executed");
    let d = script2.report(&mut s2);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "the PDF is compiled and favorited");
}

// -- Run survival: the compaction livelock guard and the
// checkpoint carry -------------------------------------

/// Settings for the guard tests: the circle rule is off
/// (the scripted re-read loop is the guard's subject, not
/// the circle rule's), the step ceiling is high, and the
/// no-progress limit is the shipped default of 3.
fn guard_settings() -> Settings {
    let mut st = settings();
    st.agent_max_steps = 50;
    st.agent_circle_threshold = 0;
    st.compaction_no_progress_limit = 3;
    st
}

/// The large fixed text one Read of the big file returns:
/// 20,000 characters, about 5,000 tokens by the house
/// estimator, well over the test window's compaction
/// trigger. Every Read of the same arguments returns this
/// exact text, which is the livelock shape: byte-identical
/// re-reads.
fn big_file_text() -> String {
    "the big file contents, line after line. ".repeat(500)
}

/// A fake registry for the guard tests: a Read tool that
/// answers with the big fixed text, a Write tool, and one
/// world-acting action tool (set_alarm). No schemas are
/// offered, so calls run through the policy as checked;
/// the lookup counter proves what never ran.
struct LivelockRegistry {
    lookups: Arc<AtomicUsize>,
}

impl LivelockRegistry {
    fn new() -> (LivelockRegistry, Arc<AtomicUsize>) {
        let lookups = Arc::new(AtomicUsize::new(0));
        (
            LivelockRegistry {
                lookups: lookups.clone(),
            },
            lookups,
        )
    }
}

impl ToolRegistry for LivelockRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        match name {
            "Read" => ToolOutcome::ok(big_file_text()),
            "Write" => ToolOutcome::ok("Wrote 12 bytes to the file."),
            _ => ToolOutcome::ok(format!("{name} ran")),
        }
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        let class = match name {
            "set_alarm" => ToolClass::WorldActing,
            "Read" | "Write" => ToolClass::ReadOnly,
            _ => return None,
        };
        Some(ToolInfo {
            family: "livelock".to_owned(),
            class,
        })
    }
}

/// Begin a guard session on a thread at an approval rung
/// with the livelock registry installed.
fn begin_guard(
    settings: &Settings,
    thread: &str,
    rung: u32,
) -> (AgentSession, Arc<AtomicUsize>, Value) {
    let mut v: Value =
        serde_json::from_str(&begin_thread_json(thread, serde_json::json!({}))).unwrap();
    v["approval_rung"] = serde_json::json!(rung);
    let (mut s, first) = AgentSession::begin(&v.to_string(), settings);
    let (registry, lookups) = LivelockRegistry::new();
    s.set_registry(Box::new(registry));
    (s, lookups, parse(&first))
}

/// Land the compaction in flight with complete part
/// summaries and hand back the action that follows it.
/// Since NG16 a compaction is chunked: every part call
/// and merge round is answered with the same short
/// summary until the plan's one summary lands and the
/// held action comes back.
fn land_compaction(s: &mut AgentSession) -> Value {
    for _ in 0..512 {
        let d = parse(
            &s.report_compaction(
                &serde_json::json!({
                    "ok": true,
                    "summary_text": "folded notes",
                    "finish_reason": "stop",
                })
                .to_string(),
            ),
        );
        if d["action"] != "compact" {
            return d;
        }
    }
    panic!("the compaction never landed");
}

fn read_big_outcome() -> String {
    tool_outcome(vec![call("c1", "Read", "{\"path\":\"big.txt\"}")])
}

#[test]
fn reread_loop_fails_at_the_no_progress_limit() {
    let st = guard_settings();
    let (mut s, _lookups, first) = begin_guard(&st, "t1", 2);
    assert_eq!(first["action"], "call_model");

    // The first read is a new tool result, so the
    // compaction it triggers lands with progress and the
    // count stays at 0.
    let mut script = Script::new(vec![read_big_outcome()]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "compact");
    let d = land_compaction(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 0);

    // The second and third reads return byte-identical
    // content: re-reads, not progress. The count climbs by
    // one per landed compaction and rides the checkpoint.
    for expected in [1, 2] {
        let mut script = Script::new(vec![read_big_outcome()]);
        let d = script.report(&mut s);
        assert_eq!(d["action"], "compact");
        let d = land_compaction(&mut s);
        assert_eq!(d["action"], "call_model");
        assert_eq!(d["checkpoint"]["compaction_no_progress_count"], expected);
    }

    // The fourth read folds again: that landing is the
    // third no-progress compaction in a row, the count
    // reaches the limit of 3, and the run stops as failed
    // with the plain reason in the failed action.
    let mut script = Script::new(vec![read_big_outcome()]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "compact");
    let d = land_compaction(&mut s);
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "compaction_no_progress");
    assert_eq!(d["state"], "failed");
    // The count at the limit rides the failed action
    // itself as a top-level field, because the terminal
    // action's checkpoint is the clear marker and cannot
    // carry it to the shell's run record.
    assert_eq!(d["compaction_no_progress_count"], 3);
    let message = d["message"].as_str().unwrap();
    assert!(
        message.contains("3 compactions in a row landed with no progress between them"),
        "{message}"
    );
    assert!(
        message.contains("No new tool result and no new write landed between those compactions"),
        "{message}"
    );
    assert_eq!(s.state(), RunState::Failed);
}

#[test]
fn productive_run_compacts_freely_and_is_never_stopped_by_the_guard() {
    let st = guard_settings();
    let (mut s, _lookups, first) = begin_guard(&st, "t1", 2);
    assert_eq!(first["action"], "call_model");

    // Every step lands a new tool result or a write, so
    // every compaction the run triggers lands with
    // progress: the count stays at 0 and the run folds as
    // often as it needs to. (The kept tail still holds the
    // first big read, so every step crosses the trigger
    // and folds; the guard is what is under test, and it
    // never fires.)
    let steps = [
        call("c1", "Read", "{\"path\":\"a.txt\"}"),
        call("c2", "Write", "{\"path\":\"b.txt\",\"content\":\"one\"}"),
        call("c3", "Read", "{\"path\":\"c.txt\"}"),
        call("c4", "Write", "{\"path\":\"d.txt\",\"content\":\"two\"}"),
        call("c5", "Read", "{\"path\":\"e.txt\"}"),
    ];
    for step_call in steps {
        let mut script = Script::new(vec![tool_outcome(vec![step_call])]);
        let d = script.report(&mut s);
        assert_eq!(d["action"], "compact");
        let d = land_compaction(&mut s);
        assert_eq!(d["action"], "call_model");
        assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 0);
    }

    let mut script = Script::new(vec![text_outcome("all done")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "all done");
}

#[test]
fn resume_keeps_the_guard_count_the_seen_set_and_the_ledger() {
    // The limit is 4 here so the resumed run has room to
    // show each carry separately before the guard stops
    // it: the count continuing, a stopped call not
    // counting as progress, and a re-read after the resume
    // still not counting as progress.
    let mut st = guard_settings();
    st.compaction_no_progress_limit = 4;

    // Run 1: one world-acting call and one big read in the
    // first step, then a re-read of the same file. The
    // second compaction lands with no progress, so the
    // count stands at 1 when the checkpoint is taken.
    let (mut s, lookups1, first) = begin_guard(&st, "t1", 2);
    assert_eq!(first["action"], "call_model");
    let mut script = Script::new(vec![tool_outcome(vec![
        call("c1", "set_alarm", "{\"time\":\"07:00\"}"),
        call("c2", "Read", "{\"path\":\"big.txt\"}"),
    ])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "compact");
    assert_eq!(lookups1.load(Ordering::SeqCst), 2);
    let d = land_compaction(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 0);
    let mut script = Script::new(vec![read_big_outcome()]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "compact");
    let d = land_compaction(&mut s);
    assert_eq!(d["action"], "call_model");
    let cp = d["checkpoint"].clone();
    assert_eq!(cp["compaction_no_progress_count"], 1);
    assert_eq!(cp["tool_events"].as_array().unwrap().len(), 3);

    // Run 2: a new session resumed from that checkpoint,
    // with the resume object built the way app-core's
    // prepare_resume builds it.
    let resume = serde_json::json!({
        "steps_used": cp["steps_used"],
        "current_step": cp["current_step"],
        "plan_text": cp["plan_text"],
        "plan_claimed": cp["plan_claimed"],
        "plan_proof": cp["plan_proof"],
        "tool_events": cp["tool_events"],
        "compaction_no_progress_count": cp["compaction_no_progress_count"],
    });
    let mut v: Value = serde_json::from_str(&begin_thread_json(
        "t1",
        serde_json::json!({ "resume": resume }),
    ))
    .unwrap();
    v["messages"] = cp["messages"].clone();
    v["approval_rung"] = serde_json::json!(2);
    let (mut s2, first2) = AgentSession::begin(&v.to_string(), &st);
    let (registry, lookups2) = LivelockRegistry::new();
    s2.set_registry(Box::new(registry));
    let first2 = parse(&first2);
    // NG16: the checkpoint conversation is over the
    // trigger, but its non-system messages all sit inside
    // the kept tail, so the fold set is empty and no
    // no-op summary call goes out (the pre-NG16 code sent
    // one and counted its landing; a compaction with
    // nothing to fold no longer counts). The run proceeds
    // straight to its first step, and the checkpoint
    // already shows the carries: the count continued at 1
    // and the full ledger rode in, and none of the seeded
    // events are re-emitted as new.
    assert_eq!(first2["action"], "call_model");
    assert_eq!(first2["checkpoint"]["compaction_no_progress_count"], 1);
    assert_eq!(
        first2["checkpoint"]["tool_events"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(first2["tool_events"].as_array().unwrap().len(), 0);

    // The world-acting call the earlier run already
    // executed hits the once-per-request cap from the
    // seeded ledger instead of executing again: the new
    // registry is never called for it.
    let mut script = Script::new(vec![tool_outcome(vec![call(
        "c4",
        "set_alarm",
        "{\"time\":\"07:00\"}",
    )])]);
    let d = script.report(&mut s2);
    assert_eq!(lookups2.load(Ordering::SeqCst), 0);
    let events = d["tool_events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["proof"], "refused");
    assert!(
        events[0]["result"]
            .as_str()
            .unwrap()
            .contains("once-per-request"),
        "{}",
        events[0]["result"]
    );
    // The step still crosses the trigger, so it folds;
    // a stopped call is not progress, so the count
    // continues to 2 instead of restarting.
    assert_eq!(d["action"], "compact");
    let d = land_compaction(&mut s2);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 2);

    // A re-read of the same file after the resume is
    // still a re-read: the seen set survived, so the
    // count continues to 3.
    let mut script = Script::new(vec![read_big_outcome()]);
    let d = script.report(&mut s2);
    assert_eq!(d["action"], "compact");
    assert_eq!(lookups2.load(Ordering::SeqCst), 1);
    let d = land_compaction(&mut s2);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["checkpoint"]["compaction_no_progress_count"], 3);

    // One more identical re-read: this landing is the
    // fourth no-progress compaction in a row and the
    // guard stops the resumed run as failed.
    let mut script = Script::new(vec![read_big_outcome()]);
    let d = script.report(&mut s2);
    assert_eq!(d["action"], "compact");
    assert_eq!(lookups2.load(Ordering::SeqCst), 2);
    let d = land_compaction(&mut s2);
    assert_eq!(d["action"], "failed");
    assert_eq!(d["class"], "compaction_no_progress");
    // The failed action carries the count at this run's
    // limit of 4 as a top-level field, the road the count
    // takes to the run record now that the checkpoint is
    // the clear marker.
    assert_eq!(d["compaction_no_progress_count"], 4);
    assert_eq!(s2.state(), RunState::Failed);
}

#[test]
fn plan_proof_survives_resume() {
    let st = settings();
    // Session 1: a run resumed with a three-step plan
    // takes one tool step, which claims the first plan
    // step. Its checkpoint carries the proof words
    // beside the claimed bools.
    let extra = serde_json::json!({
        "resume": {
            "steps_used": 1,
            "current_step": 2,
            "plan_text": "1. First step\n2. Second step\n3. Third step",
        },
    });
    let (mut s, first) = AgentSession::begin(&begin_thread_json("t1", extra), &st);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{\"i\":1}")])]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let mut cp = d["checkpoint"].clone();
    assert_eq!(
        cp["plan_proof"],
        serde_json::json!(["claimed", "open", "open"])
    );
    assert_eq!(cp["plan_claimed"], serde_json::json!([true, false, false]));

    // Session 2 resumes from that checkpoint as it
    // stands: claimed reads back claimed.
    let resume_from = |cp: &Value| -> Value {
        serde_json::json!({
            "steps_used": cp["steps_used"],
            "current_step": cp["current_step"],
            "plan_text": cp["plan_text"],
            "plan_claimed": cp["plan_claimed"],
            "plan_proof": cp["plan_proof"],
            "tool_events": cp["tool_events"],
            "compaction_no_progress_count": cp["compaction_no_progress_count"],
        })
    };
    let begin_resumed = |cp: &Value| -> Value {
        let mut v: Value = serde_json::from_str(&begin_thread_json(
            "t1",
            serde_json::json!({ "resume": resume_from(cp) }),
        ))
        .unwrap();
        v["messages"] = cp["messages"].clone();
        let (_s, out) = AgentSession::begin(&v.to_string(), &st);
        parse(&out)
    };
    let first2 = begin_resumed(&cp);
    assert_eq!(
        first2["checkpoint"]["plan_proof"],
        serde_json::json!(["claimed", "open", "open"])
    );
    assert_eq!(
        first2["checkpoint"]["plan_claimed"],
        serde_json::json!([true, false, false])
    );

    // A checkpoint whose first step stands proven (the
    // word a named check writes) reads back proven after
    // resume, not degraded to claimed.
    cp["plan_proof"] = serde_json::json!(["proven", "claimed", "open"]);
    cp["plan_claimed"] = serde_json::json!([true, true, false]);
    let first3 = begin_resumed(&cp);
    assert_eq!(
        first3["checkpoint"]["plan_proof"],
        serde_json::json!(["proven", "claimed", "open"])
    );
    assert_eq!(
        first3["checkpoint"]["plan_claimed"],
        serde_json::json!([true, true, false])
    );

    // The fallback: a checkpoint with claimed bools and
    // no proof words at all restores claimed only, never
    // proven.
    let mut v: Value = serde_json::from_str(&begin_thread_json(
        "t1",
        serde_json::json!({
            "resume": {
                "steps_used": 1,
                "current_step": 2,
                "plan_text": "1. First step\n2. Second step",
                "plan_claimed": [true, false],
            },
        }),
    ))
    .unwrap();
    v["messages"] = cp["messages"].clone();
    let (_s4, out4) = AgentSession::begin(&v.to_string(), &st);
    let first4 = parse(&out4);
    assert_eq!(
        first4["checkpoint"]["plan_proof"],
        serde_json::json!(["claimed", "open"])
    );
    assert_eq!(
        first4["checkpoint"]["plan_claimed"],
        serde_json::json!([true, false])
    );
}

// ---- NG14: step-level transient retry -------------------

fn begin_cloud(settings: &Settings) -> (AgentSession, Value) {
    let mut v: Value = serde_json::from_str(&begin_json(
        "act",
        serde_json::json!([{"role": "user", "content": "do the thing"}]),
    ))
    .unwrap();
    v["brain_class"] = Value::String("cloud".to_owned());
    let (s, json) = AgentSession::begin(&v.to_string(), settings);
    (s, parse(&json))
}

fn fail_outcome(status: u64, code: &str, message: &str) -> String {
    serde_json::json!({
        "ok": false,
        "text": "",
        "thought": false,
        "tool_calls": [],
        "finish_reason": "",
        "error_code": code,
        "error_message": message,
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 5,
        "status_code": status,
    })
    .to_string()
}

#[test]
fn transient_500s_retry_with_backoff_then_the_reply_lands_once() {
    let st = settings();
    let (mut s, first) = begin_cloud(&st);
    assert_eq!(first["action"], "call_model");
    let mut script = Script::new(vec![
        fail_outcome(500, "server_error", "the door had a problem"),
        fail_outcome(500, "server_error", "the door had a problem"),
        text_outcome("the answer"),
    ]);
    let a1 = script.report(&mut s);
    assert_eq!(a1["action"], "call_model");
    assert_eq!(a1["retry_attempt"], 1);
    let d1 = a1["retry_delay_ms"].as_u64().unwrap();
    assert!((700..=1300).contains(&d1), "first delay {d1}");
    assert_eq!(a1["step"], first["step"]);
    let a2 = script.report(&mut s);
    assert_eq!(a2["retry_attempt"], 2);
    let d2 = a2["retry_delay_ms"].as_u64().unwrap();
    assert!((1400..=2600).contains(&d2), "second delay {d2}");
    let a3 = script.report(&mut s);
    assert_eq!(a3["action"], "finished");
    assert_eq!(a3["text"], "the answer");
    // Retries do not spend steps: one step was used.
    assert_eq!(a3["steps_used"], 1);
}

#[test]
fn a_400_fails_at_once_with_no_retry() {
    let st = settings();
    let (mut s, _first) = begin_cloud(&st);
    let mut script = Script::new(vec![fail_outcome(
        400,
        "bad_request",
        "the door could not accept that request",
    )]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "failed");
    assert_eq!(a["recoverable"], false);
}

#[test]
fn output_before_the_failure_blocks_retry() {
    let st = settings();
    let (mut s, _first) = begin_cloud(&st);
    let partial = serde_json::json!({
        "ok": false,
        "text": "partial words already shown",
        "thought": false,
        "tool_calls": [],
        "finish_reason": "",
        "error_code": "server_error",
        "error_message": "the door had a problem",
        "usage": {"prompt": 0, "completion": 0, "total": 0},
        "duration_ms": 5,
        "status_code": 500,
    })
    .to_string();
    let mut script = Script::new(vec![partial]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "failed");
    // Retryable ignoring the output condition.
    assert_eq!(a["recoverable"], true);
}

#[test]
fn three_retries_then_the_failure_surfaces_recoverable() {
    let st = settings();
    let (mut s, _first) = begin_cloud(&st);
    let mut script = Script::new(vec![
        fail_outcome(503, "server_error", "overloaded"),
        fail_outcome(503, "server_error", "overloaded"),
        fail_outcome(503, "server_error", "overloaded"),
        fail_outcome(503, "server_error", "overloaded"),
    ]);
    for want in 1..=3 {
        let a = script.report(&mut s);
        assert_eq!(a["action"], "call_model");
        assert_eq!(a["retry_attempt"], want);
    }
    let a = script.report(&mut s);
    assert_eq!(a["action"], "failed");
    assert_eq!(a["recoverable"], true);
}

#[test]
fn local_runs_get_no_step_retries() {
    let st = settings();
    let (mut s, _first) = begin(
        &st,
        "act",
        serde_json::json!([{"role": "user", "content": "hi"}]),
    );
    let mut script = Script::new(vec![fail_outcome(
        500,
        "server_error",
        "the door had a problem",
    )]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "failed");
    assert_eq!(a["recoverable"], false);
}

#[test]
fn free_rate_path_retries_past_three_on_the_ladder() {
    let st = settings();
    let (mut s, _first) = begin_cloud(&st);
    let free_fail = || {
        serde_json::json!({
            "ok": false,
            "text": "",
            "thought": false,
            "tool_calls": [],
            "finish_reason": "",
            "error_code": "harness_free_rate_limited",
            "error_message": "Harness free models are temporarily rate limited.\nPlease try again shortly, or switch providers to continue.",
            "usage": {"prompt": 0, "completion": 0, "total": 0},
            "duration_ms": 5,
            "status_code": 429,
        })
        .to_string()
    };
    let mut script = Script::new(vec![
        free_fail(),
        free_fail(),
        free_fail(),
        free_fail(),
        text_outcome("through"),
    ]);
    let mut delays = Vec::new();
    for want in 1..=4 {
        let a = script.report(&mut s);
        assert_eq!(a["action"], "call_model");
        assert_eq!(a["retry_attempt"], want);
        assert_eq!(a["retry_free_rate"], true);
        assert_eq!(
            a["retry_reason"],
            "Harness free models are temporarily rate limited."
        );
        delays.push(a["retry_delay_ms"].as_u64().unwrap());
    }
    assert_eq!(delays, vec![2000, 4000, 8000, 12000]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "finished");
}

// ---- Task budgets (NG15 part 1) --------------------------------

fn budget_begin_json(limits: Value, resume: Option<Value>) -> String {
    let mut v = serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": 4096,
        "messages": [{"role": "user", "content": "do the job"}],
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "",
        "tool_families": [],
        "plan_auto_approved": false,
        "thread_id": "thread-budget",
        "task_limits": limits,
    });
    if let Some(r) = resume {
        v["resume"] = r;
    }
    v.to_string()
}

// -- NG18: hidden notes and nudges ----------------------

/// A fake registry that stands in for the chat tools
/// registry: web_search claims one used source and one
/// read page on the shared counters, read_url claims
/// one more read page, and the budget snapshot reports
/// the counters the way the real registry's does.
struct BudgetRegistry {
    counters: Arc<std::sync::Mutex<(u64, u64)>>,
}

impl BudgetRegistry {
    fn new() -> (Self, Arc<std::sync::Mutex<(u64, u64)>>) {
        let counters = Arc::new(std::sync::Mutex::new((0, 0)));
        (
            Self {
                counters: counters.clone(),
            },
            counters,
        )
    }
}

impl ToolRegistry for BudgetRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        let mut counters = self.counters.lock().unwrap();
        match name {
            "web_search" => {
                counters.0 += 1;
                counters.1 += 1;
                ToolOutcome::ok("1. Example Page\nhttps://example.com/page\nThe example snippet.")
            }
            "read_url" => {
                counters.1 += 1;
                ToolOutcome::ok("The full text of the example page.")
            }
            _ => ToolOutcome::ok("done"),
        }
    }

    fn search_budget_snapshot(&self) -> Option<Value> {
        let counters = self.counters.lock().unwrap();
        Some(serde_json::json!({
            "depth": "deep_research",
            "min_reads": 5,
            "used": counters.0,
            "pages_read": counters.1,
        }))
    }
}

fn chat_begin_json(messages: Value, extra: Value) -> String {
    let mut v: Value = serde_json::from_str(&begin_json("act", messages)).unwrap();
    let obj = v.as_object_mut().unwrap();
    if let Value::Object(extra) = extra {
        for (k, val) in extra {
            obj.insert(k, val);
        }
    }
    v.to_string()
}

#[test]
fn task_token_budget_pauses_with_reason_and_spent_total() {
    let st = settings();
    let (mut s, first) = AgentSession::begin(
        &budget_begin_json(serde_json::json!({"tokens": 20}), None),
        &st,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    // First step spends 15 of 20: the run proceeds.
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let a = script.report(&mut s);
    assert_eq!(a["task_budget"]["used_tokens"], 15);
    // Second step spends 15 more (30 total): the budget
    // pauses the run before anything else runs, with the
    // verbatim reason and the spent total on the record.
    let mut script = Script::new(vec![text_outcome("the answer")]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "paused", "action: {a}");
    assert_eq!(a["state"], "paused");
    assert_eq!(a["reason"], "Token limit reached");
    assert_eq!(a["task_budget"]["used_tokens"], 30);
    assert_eq!(a["task_budget"]["limits"]["tokens"], 20);
    assert_eq!(a["checkpoint"]["task_budget"]["used_tokens"], 30);
}

#[test]
fn task_cost_budget_pauses_from_priced_usage() {
    // NG15 part 2: a cloud run on gpt-4o (static table
    // $2.50 in, $10.00 out per 1M; the bundled catalog
    // publishes the same list prices). Each scripted step
    // reports 10 prompt and 5 completion tokens, priced
    // at $0.000075 a step. A cost limit of $0.0001 lets
    // the first step land and pauses on the second.
    let st = settings();
    let mut begin = serde_json::json!({
        "mode": "act",
        "brain_class": "cloud",
        "window_tokens": 4096,
        "messages": [{"role": "user", "content": "do the job"}],
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "",
        "tool_families": [],
        "plan_auto_approved": false,
        "thread_id": "thread-budget",
        "provider_id": "openai",
        "model": "gpt-4o",
        "task_limits": {"cost_usd": 0.0001},
    });
    let (mut s, first) = AgentSession::begin(&begin.to_string(), &st);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model", "begin: {first}");
    let mut script = Script::new(vec![tool_outcome(vec![call("c1", "read", "{}")])]);
    let a = script.report(&mut s);
    let used1 = a["task_budget"]["used_cost_usd"].as_f64().unwrap();
    assert!((used1 - 0.000075).abs() < 1e-9, "used cost was {used1}");
    let mut script = Script::new(vec![text_outcome("the answer")]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "paused", "action: {a}");
    assert_eq!(a["reason"], "Estimated cost limit reached");
    let used2 = a["task_budget"]["used_cost_usd"].as_f64().unwrap();
    assert!((used2 - 0.00015).abs() < 1e-9, "used cost was {used2}");
    // The checkpoint carries the same priced total, so a
    // resume seeds it and the pre-check pauses again.
    assert_eq!(
        a["checkpoint"]["task_budget"]["used_cost_usd"],
        a["task_budget"]["used_cost_usd"]
    );
    begin["resume"] = serde_json::json!({
        "steps_used": 2,
        "current_step": 3,
        "budget_used_tokens": 30,
        "budget_used_cost_usd": used2,
        "budget_elapsed_ms": 10,
    });
    let (_s2, first2) = AgentSession::begin(&begin.to_string(), &st);
    let first2 = parse(&first2);
    assert_eq!(first2["action"], "paused", "begin: {first2}");
    assert_eq!(first2["reason"], "Estimated cost limit reached");
}

#[test]
fn usage_rows_record_the_cache_split_and_a_resume_keeps_them() {
    // 0.36.145: a step whose report carries the cache
    // split records one priced row. The row rides the
    // action and the checkpoint, and a resume seeded
    // with the checkpoint's rows continues the same
    // list instead of starting over.
    let st = settings();
    let mut begin = serde_json::json!({
        "mode": "act",
        "brain_class": "cloud",
        "window_tokens": 4096,
        "messages": [{"role": "user", "content": "do the job"}],
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "",
        "tool_families": [],
        "plan_auto_approved": false,
        "thread_id": "thread-cache-rows",
        "provider_id": "openai",
        "model": "gpt-4o",
    });
    let (mut s, _) = AgentSession::begin(&begin.to_string(), &st);
    // The split's presence is the reported fact
    // (0.36.144's keyed-only shape): the "cached" key
    // riding the usage object at all is what marks the
    // row reported.
    let usage = serde_json::json!({"prompt": 1000, "completion": 50,
        "total": 1050, "cached": 900, "cache_write": 25});
    let tool_step = serde_json::json!({
        "ok": true,
        "text": "",
        "thought": false,
        "tool_calls": [call("c1", "read", "{}")],
        "finish_reason": "tool_calls",
        "error_code": "",
        "error_message": "",
        "usage": usage,
        "duration_ms": 5,
    })
    .to_string();
    // A mid-run action carries the full checkpoint, and
    // the checkpoint carries the rows beside the action.
    let a = parse(&s.report(&tool_step));
    let rows = a["usage_rows"].as_array().expect("rows ride the action");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["input"], 1000);
    assert_eq!(rows[0]["cached"], 900);
    assert_eq!(rows[0]["cache_write"], 25);
    assert_eq!(rows[0]["reported"], true);
    let read_cost = rows[0]["cache_read_cost"].as_f64().expect("read priced");
    assert!(read_cost > 0.0, "read cost was {read_cost}");
    assert!(rows[0]["input_cost"].as_f64().expect("input priced") > 0.0);
    assert_eq!(a["checkpoint"]["usage_rows"], a["usage_rows"]);
    let checkpoint_rows = a["checkpoint"]["usage_rows"].clone();

    // The finishing step adds its own row on the final
    // action (whose checkpoint is the clear marker, so
    // the rows there ride the action alone).
    let text_step = serde_json::json!({
        "ok": true,
        "text": "the answer",
        "thought": false,
        "tool_calls": [],
        "finish_reason": "stop",
        "error_code": "",
        "error_message": "",
        "usage": usage,
        "duration_ms": 5,
    })
    .to_string();
    let a = parse(&s.report(&text_step));
    assert_eq!(a["usage_rows"].as_array().expect("final rows").len(), 2);

    // A resume seeded with the checkpoint's rows keeps
    // them: one more reported step makes two rows, the
    // first one untouched.
    begin["resume"] = serde_json::json!({
        "steps_used": 1,
        "current_step": 2,
        "usage_rows": checkpoint_rows,
    });
    let (mut s2, _) = AgentSession::begin(&begin.to_string(), &st);
    let a2 = parse(&s2.report(&text_step));
    let rows2 = a2["usage_rows"].as_array().expect("rows after resume");
    assert_eq!(rows2.len(), 2);
    assert_eq!(rows2[0], rows[0]);
    assert_eq!(rows2[1]["input"], 1000);
}

#[test]
fn task_budget_resume_keeps_spent_totals_and_prechecks() {
    let st = settings();
    // Resume with 30 already spent against a limit of 20:
    // the pre-check pauses again before any request.
    let resume = serde_json::json!({
        "steps_used": 2,
        "current_step": 3,
        "budget_used_tokens": 30,
        "budget_used_cost_usd": 0.25,
        "budget_elapsed_ms": 4000,
    });
    let (_s, first) = AgentSession::begin(
        &budget_begin_json(serde_json::json!({"tokens": 20}), Some(resume.clone())),
        &st,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "paused", "begin: {first}");
    assert_eq!(first["reason"], "Token limit reached");
    assert_eq!(first["task_budget"]["used_tokens"], 30);
    assert_eq!(first["task_budget"]["used_cost_usd"], 0.25);
    // Raise the limit and resume: the run proceeds and the
    // spent totals are still counted, not reset.
    let (_s2, first2) = AgentSession::begin(
        &budget_begin_json(serde_json::json!({"tokens": 100}), Some(resume)),
        &st,
    );
    let first2 = parse(&first2);
    assert_eq!(first2["action"], "call_model", "begin: {first2}");
    assert_eq!(first2["task_budget"]["used_tokens"], 30);
}

#[test]
fn task_time_budget_pauses_from_seeded_elapsed() {
    let st = settings();
    let resume = serde_json::json!({
        "steps_used": 1,
        "current_step": 2,
        "budget_elapsed_ms": 61000,
    });
    let (_s, first) = AgentSession::begin(
        &budget_begin_json(serde_json::json!({"minutes": 1}), Some(resume)),
        &st,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "paused", "begin: {first}");
    assert_eq!(first["reason"], "Time limit reached");
}

#[test]
fn budgets_off_leaves_a_normal_run_untouched() {
    let st = settings();
    let (mut s, first) = AgentSession::begin(&budget_begin_json(serde_json::json!({}), None), &st);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model");
    assert!(first.get("task_budget").is_none(), "begin: {first}");
    let mut script = Script::new(vec![text_outcome("done")]);
    let a = script.report(&mut s);
    assert_eq!(a["action"], "finished", "action: {a}");
    assert!(a.get("task_budget").is_none(), "action: {a}");
}

#[test]
fn invalid_task_limits_fail_the_run_in_plain_words() {
    let st = settings();
    let (_s, first) = AgentSession::begin(
        &budget_begin_json(serde_json::json!({"minutes": 600000}), None),
        &st,
    );
    let first = parse(&first);
    assert_eq!(first["action"], "failed", "begin: {first}");
    assert!(first["message"]
        .as_str()
        .unwrap()
        .contains("task time limit"));
}

#[test]
fn hygiene_shrinks_the_sent_copy_and_read_tool_output_recovers_it() {
    // NG17: eight stored tool results, the oldest two
    // long. The first call_model action's sent copy
    // truncates the oldest two and keeps the newest six
    // verbatim; the stored history stays whole, proven by
    // read_tool_output paging back the omitted middle.
    let settings = settings();
    let long = |tag: &str| format!("{tag}-HEAD-{}-TAIL-{tag}", "m".repeat(20_000));
    let mut messages = vec![serde_json::json!({"role": "user", "content": "go"})];
    for i in 1..=8 {
        messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": format!("old{i}"),
            "content": if i <= 2 { long(&format!("T{i}")) } else { format!("short-{i}") },
        }));
    }
    let begin = serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": 1_000_000,
        "messages": messages,
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "skills: none listed",
        "tool_families": [],
        "plan_auto_approved": false,
    })
    .to_string();
    let (mut s, first) = AgentSession::begin(&begin, &settings);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model", "{first}");
    let sent = first["messages"].as_array().unwrap();
    let tools: Vec<&Value> = sent.iter().filter(|m| m["role"] == "tool").collect();
    assert_eq!(tools.len(), 8);
    for (i, m) in tools.iter().enumerate() {
        let text = m["content"].as_str().unwrap();
        if i < 2 {
            assert!(
                text.contains("truncated"),
                "tool {i} not truncated: {}",
                &text[..80]
            );
            assert!(text.contains(&format!(
                "read_tool_output with tool_call_id=\"old{}\"",
                i + 1
            )));
            assert!(text.len() < 5_000);
        } else {
            assert!(!text.contains("truncated"));
        }
    }
    // The model asks for the omitted middle of old1.
    let mut script = Script::new(vec![
        tool_outcome(vec![call(
            "r1",
            "read_tool_output",
            "{\"tool_call_id\":\"old1\",\"offset\":4001,\"limit\":4000}",
        )]),
        text_outcome("recovered"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model", "{d}");
    let page = d["tool_events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "read_tool_output")
        .map(|e| e["result"].as_str().unwrap().to_owned())
        .expect("read_tool_output event");
    assert!(page.starts_with("mmmm"), "{page}");
    assert!(
        page.ends_with("[showing chars 4001..8000 of 20016; next offset=8001]"),
        "{page}"
    );
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
}

fn thought_outcome(text: &str) -> String {
    serde_json::json!({
        "ok": true,
        "text": text,
        "thought": true,
        "tool_calls": [],
        "finish_reason": "stop",
        "error_code": "",
        "error_message": "",
        "usage": {"prompt": 10, "completion": 5, "total": 15},
        "duration_ms": 5,
    })
    .to_string()
}

fn last_message<'a>(action: &'a Value) -> &'a Value {
    action["messages"].as_array().unwrap().last().unwrap()
}

#[test]
fn research_drive_nudges_twice_then_the_third_answer_commits() {
    let st = settings();
    let (registry, _counters) = BudgetRegistry::new();
    let begin = chat_begin_json(
        serde_json::json!([{ "role": "user", "content": "research this" }]),
        serde_json::json!({ "chat_turn": true, "search_depth": "deep_research" }),
    );
    let (mut s, _) = AgentSession::begin(&begin, &st);
    s.set_registry(Box::new(registry));
    let draft = "A full draft answer written too early.";
    let mut script = Script::new(vec![
        tool_outcome(vec![call("c1", "web_search", "{\"query\": \"x\"}")]),
        text_outcome(draft),
        text_outcome(draft),
        text_outcome(draft),
    ]);
    // Step 2 request: the hidden research note rides the
    // sent copy of the newest tool result.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let tool_msg = last_message(&d);
    assert_eq!(tool_msg["role"], "tool");
    let sent_text = tool_msg["content"].as_str().unwrap();
    assert!(sent_text.contains(
        "[Harness note for you, not the user: This turn's research level needs at least 5 pages read before the answer; 1 so far. Keep reading (passages returned by web_search count) and write the answer only after that.]"
    ), "{sent_text}");
    // First draft: retracted, with the verbatim research
    // nudge as a USER message after the draft.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["draft_discarded"], true);
    let messages = d["messages"].as_array().unwrap();
    let n = messages.len();
    assert_eq!(messages[n - 2]["role"], "assistant");
    assert_eq!(messages[n - 2]["content"], draft);
    assert_eq!(messages[n - 1]["role"], "user");
    assert_eq!(
        messages[n - 1]["content"],
        "You have read 1 page(s) with web_fetch, but this turn's deep research level asks for at least 5 sources read before answering. Open the most relevant result pages with web_fetch, use their actual content, then answer with inline citations."
    );
    // The stored tool result never gained the hidden
    // note: it is byte-identical to the executed result.
    let stored_tool = messages.iter().find(|m| m["role"] == "tool").unwrap();
    assert_eq!(
        stored_tool["content"],
        "1. Example Page\nhttps://example.com/page\nThe example snippet."
    );
    // Second draft: the second (and last) research nudge.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["draft_discarded"], true);
    // Third draft: the cap is spent, so it commits.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], draft);
}

#[test]
fn hidden_image_reminder_rides_only_the_sent_copy() {
    let st = settings();
    let (registry, _counters) = BudgetRegistry::new();
    let begin = chat_begin_json(
        serde_json::json!([{ "role": "user", "content": "show me" }]),
        serde_json::json!({ "chat_turn": true, "image_frequency": "always" }),
    );
    let (mut s, _) = AgentSession::begin(&begin, &st);
    s.set_registry(Box::new(registry));
    let mut script = Script::new(vec![
        tool_outcome(vec![call(
            "c1",
            "read_url",
            "{\"url\": \"https://example.com\"}",
        )]),
        text_outcome("Here is the picture: ![the page](https://example.com/page.png)"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let tool_msg = last_message(&d);
    let sent_text = tool_msg["content"].as_str().unwrap();
    assert!(sent_text.ends_with(
        "[Harness note for you, not the user: This chat shows a picture with every answer and none has been found yet. Before writing the answer, call web_fetch or browser_read with images=true on a relevant page.]"
    ), "{sent_text}");
    // The answer with a Markdown image commits, and its
    // request shows the stored tool result unmodified.
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
}

#[test]
fn image_nudge_retracts_a_long_pictureless_draft() {
    let st = settings();
    let begin = chat_begin_json(
        serde_json::json!([
            { "role": "user", "content": "first question" },
            { "role": "assistant", "content": "first answer" },
            { "role": "user", "content": "tell me about cats" },
        ]),
        serde_json::json!({ "chat_turn": true, "image_frequency": "always" }),
    );
    let (mut s, _) = AgentSession::begin(&begin, &st);
    let long_draft = "Cats are small domesticated mammals. ".repeat(12);
    assert!(long_draft.chars().count() >= 400);
    let mut script = Script::new(vec![
        text_outcome(&long_draft),
        text_outcome("Cats, with a picture: ![a cat](https://example.com/cat.jpg)"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    assert_eq!(d["draft_discarded"], true);
    let nudge_msg = last_message(&d);
    assert_eq!(nudge_msg["role"], "user");
    assert_eq!(nudge_msg["content"], crate::nudges::IMAGE_NUDGE);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
}

#[test]
fn short_non_first_answer_commits_without_an_image_nudge() {
    let st = settings();
    let begin = chat_begin_json(
        serde_json::json!([
            { "role": "user", "content": "first question" },
            { "role": "assistant", "content": "first answer" },
            { "role": "user", "content": "and now?" },
        ]),
        serde_json::json!({ "chat_turn": true, "image_frequency": "always" }),
    );
    let (mut s, _) = AgentSession::begin(&begin, &st);
    let mut script = Script::new(vec![text_outcome("A short answer, no picture.")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "A short answer, no picture.");
}

#[test]
fn answer_nudge_carries_a_thinking_only_reply_as_a_user_message() {
    let st = settings();
    let (mut s, _) = begin(
        &st,
        "act",
        serde_json::json!([{ "role": "user", "content": "question" }]),
    );
    let mut script = Script::new(vec![thought_outcome(""), text_outcome("the real answer")]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let nudge_msg = last_message(&d);
    assert_eq!(nudge_msg["role"], "user");
    assert_eq!(nudge_msg["content"], crate::nudges::ANSWER_NUDGE);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
    assert_eq!(d["text"], "the real answer");
}

#[test]
fn step_records_ride_the_action_with_reported_usage_and_splits() {
    // 0.36.144: one step record per reported step, on the
    // action the report answers with. The usage object
    // carries the door's real counts; each split key is
    // present only when the report carried it.
    let settings = settings();
    let (mut s, _first) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    );
    let rich = serde_json::json!({
        "ok": true,
        "text": "",
        "thought": true,
        "tool_calls": [call("c1", "read", "{}")],
        "finish_reason": "tool_calls",
        "error_code": "",
        "error_message": "",
        "usage": {"prompt": 100, "completion": 40, "total": 140,
                  "cached": 80, "cache_write": 5, "reasoning": 25},
        "reasoning_bytes": 96,
        "duration_ms": 1234,
    })
    .to_string();
    let mut script = Script::new(vec![rich, text_outcome("the answer")]);
    let d = script.report(&mut s);
    let records = d["step_records"].as_array().expect("step records ride");
    assert_eq!(records.len(), 1);
    let rec = &records[0];
    assert_eq!(rec["step"], 1);
    assert_eq!(rec["ok"], true);
    assert_eq!(rec["thought"], true);
    assert_eq!(rec["duration_ms"], 1234);
    assert_eq!(rec["usage"]["prompt"], 100);
    assert_eq!(rec["usage"]["completion"], 40);
    assert_eq!(rec["usage"]["total"], 140);
    assert_eq!(rec["usage"]["cached"], 80);
    assert_eq!(rec["usage"]["cache_write"], 5);
    assert_eq!(rec["usage"]["reasoning"], 25);
    assert_eq!(rec["reasoning_bytes"], 96);
    // The tool event from the same step carries its own
    // measured duration.
    let events = d["tool_events"].as_array().expect("tool events ride");
    assert_eq!(events.len(), 1);
    assert!(events[0]["duration_ms"].is_number());
    // The next action carries only the new step's record:
    // the delta mark moved past the first.
    let d = script.report(&mut s);
    let records = d["step_records"].as_array().expect("step records ride");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["step"], 2);
    // The plain canned outcome reports a total with no
    // splits: the usage object has no split keys at all.
    assert_eq!(records[0]["usage"]["total"], 15);
    assert!(records[0]["usage"].get("cached").is_none());
    assert!(records[0]["usage"].get("reasoning").is_none());
    assert!(records[0].get("reasoning_bytes").is_none());
}

#[test]
fn a_step_with_no_reported_usage_records_no_usage_object() {
    // A door that reports nothing (the local engine's
    // shape): the record keeps the outcome facts and no
    // usage object, so the surface estimates honestly
    // instead of rendering invented counts. A failed step
    // records its error words.
    let settings = settings();
    let (mut s, _first) = begin(
        &settings,
        "act",
        serde_json::json!([{ "role": "user", "content": "do the job" }]),
    );
    let bare = serde_json::json!({
        "ok": false,
        "text": "",
        "thought": false,
        "tool_calls": [],
        "finish_reason": "",
        "error_code": "unreachable",
        "error_message": "the door did not answer",
        "duration_ms": 30,
    })
    .to_string();
    let mut script = Script::new(vec![bare]);
    let d = script.report(&mut s);
    let records = d["step_records"].as_array().expect("step records ride");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["ok"], false);
    assert!(records[0].get("usage").is_none());
    assert_eq!(records[0]["error"], "the door did not answer");
    assert_eq!(records[0]["error_code"], "unreachable");
}

#[test]
fn code_turns_get_no_nudges_and_no_hidden_notes() {
    let mut st = settings();
    st.chat_image_frequency = "always".to_owned();
    let (registry, _counters) = BudgetRegistry::new();
    // No chat_turn in the begin: this is a Code turn.
    let begin = chat_begin_json(
        serde_json::json!([{ "role": "user", "content": "research this" }]),
        serde_json::json!({ "search_depth": "deep_research" }),
    );
    let (mut s, _) = AgentSession::begin(&begin, &st);
    s.set_registry(Box::new(registry));
    let mut script = Script::new(vec![
        tool_outcome(vec![call("c1", "web_search", "{\"query\": \"x\"}")]),
        text_outcome("an immediate answer"),
    ]);
    let d = script.report(&mut s);
    assert_eq!(d["action"], "call_model");
    let tool_msg = last_message(&d);
    assert_eq!(
        tool_msg["content"],
        "1. Example Page\nhttps://example.com/page\nThe example snippet."
    );
    let d = script.report(&mut s);
    assert_eq!(d["action"], "finished");
}
