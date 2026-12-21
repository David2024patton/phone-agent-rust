//! Lane G fence proof for Phase 7, plan step 6.
//!
//! A scripted job drives the real `AgentSession` end to
//! end with a stub `ToolRegistry` defined in this file:
//! a BLOCKED app, an unknown app, and a known app under
//! each of the four rungs, standing answers (allow, deny,
//! and expired), and the location non-waivable at Full
//! access. The stub counts every lookup per tool name,
//! so a refused or denied call can be proven to have
//! never reached the registry. Its schemas are non-empty,
//! so the session's validation path runs for every call.
//!
//! Known-app rung 1 note: the brief for this lane said
//! rung 1 executes for a known app. The landed policy
//! does not do that, and the plan does not ask it to.
//! `pa_approvals::decide` rung rules return false for
//! WorldActing at ConfirmRisky (rung 1), its own unit
//! test `known_app_follows_the_rung_rules` asserts an ask
//! at ConfirmRisky for a WorldActing known app, and
//! docs/HARNESS-PLAN.md Phase 7 step 1 defines Confirm
//! risky actions as "read freely, ask before edits and
//! commands". An app open through a WorldActing tool is
//! an edit or command class call, so parking at rung 1
//! is the plan-consistent landed behavior. This file
//! asserts that landed, plan-consistent behavior and the
//! coordinator report names the brief wording as the
//! contradiction, not the code.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use pa_agent_loop::{AgentSession, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::{payload_fingerprint, Decision, StandingAnswer, StandingAnswers, TierBook};
use pa_config::{ContextCaps, Settings};
use serde_json::Value;

const BLOCKED_PACKAGE: &str = "com.venmo";
const UNKNOWN_PACKAGE: &str = "com.example.unknownapp";
const KNOWN_PACKAGE: &str = "com.spotify.music";
const NOW: i64 = 2_000;

// -- the stub registry ------------------------------------

/// Counts lookups and approval notes per tool name.
#[derive(Clone, Default)]
struct Counts {
    inner: Arc<Mutex<BTreeMap<String, usize>>>,
}

impl Counts {
    fn bump(&self, name: &str) {
        *self
            .inner
            .lock()
            .expect("counts lock")
            .entry(name.to_owned())
            .or_insert(0) += 1;
    }

    fn get(&self, name: &str) -> usize {
        self.inner
            .lock()
            .expect("counts lock")
            .get(name)
            .copied()
            .unwrap_or(0)
    }

    fn total(&self) -> usize {
        self.inner.lock().expect("counts lock").values().sum()
    }
}

struct StubRegistry {
    lookups: Counts,
    notes: Counts,
}

impl ToolRegistry for StubRegistry {
    fn lookup(&self, name: &str, _arguments: &Value) -> ToolOutcome {
        self.lookups.bump(name);
        ToolOutcome::ok(format!("{name} ran"))
    }

    fn tool_schemas(&self) -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "open_app",
                    "parameters": {
                        "type": "object",
                        "required": ["target"],
                        "properties": { "target": { "type": "string" } }
                    }
                }
            },
            {
                "type": "function",
                "function": {
                    "name": "set_alarm",
                    "parameters": {
                        "type": "object",
                        "required": ["time"],
                        "properties": { "time": { "type": "string" } }
                    }
                }
            },
            {
                "type": "function",
                "function": {
                    "name": "calc",
                    "parameters": {
                        "type": "object",
                        "properties": { "expr": { "type": "string" } }
                    }
                }
            },
            {
                "type": "function",
                "function": {
                    "name": "get_location",
                    "parameters": { "type": "object", "properties": {} }
                }
            }
        ])
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        let class = match name {
            "open_app" | "set_alarm" => ToolClass::WorldActing,
            "calc" => ToolClass::ReadOnly,
            "get_location" => ToolClass::Sensitive,
            _ => return None,
        };
        Some(ToolInfo {
            family: "fence".to_owned(),
            class,
        })
    }

    fn note_tool_approval(&self, name: &str, _arguments: &Value, _rung: u32, _at_unix: i64) {
        self.notes.bump(name);
    }
}

// -- driving the session ----------------------------------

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
        compaction_keep_recent_messages: 2,
        plan_mode_enabled: true,
        dual_planning_enabled: false,
        approvals_enabled: true,
        context_caps: vec![(
            "local".to_owned(),
            ContextCaps {
                identity: 400,
                environment: 75,
                skills_index: 150,
                tool_family: 1200,
                memory_recall: 250,
                playbook: 1000,
                perception: 300,
                reserve_conversation: 100,
                reserve_answer: 100,
            },
        )],
        ..Default::default()
    }
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).expect("action JSON parses")
}

/// Begin a session at `rung`, install the stub registry
/// and the given approvals fixtures, and return the
/// session plus the lookup and note counters.
fn begin(rung: u32, standing: StandingAnswers) -> (AgentSession, Counts, Counts) {
    let begin_json = serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": 4096,
        "messages": [{ "role": "user", "content": "do the job" }],
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "skills: none listed",
        "tool_families": [],
        "memory_recall_tokens": 0,
        "perception_tokens": 0,
        "plan_auto_approved": false,
        "approval_rung": rung,
    })
    .to_string();
    let (mut session, first) = AgentSession::begin(&begin_json, &settings());
    let first = parse(&first);
    assert_eq!(first["action"], "call_model", "begin: {first}");
    let lookups = Counts::default();
    let notes = Counts::default();
    session.set_registry(Box::new(StubRegistry {
        lookups: lookups.clone(),
        notes: notes.clone(),
    }));
    session.set_approvals(TierBook::new(), standing);
    (session, lookups, notes)
}

fn tool_outcome(id: &str, name: &str, arguments: &str) -> String {
    serde_json::json!({
        "ok": true,
        "text": "",
        "thought": false,
        "tool_calls": [{ "id": id, "name": name, "arguments": arguments }],
        "finish_reason": "tool_calls",
        "error_code": "",
        "error_message": "",
        "usage": { "prompt": 10, "completion": 5, "total": 15 },
        "duration_ms": 5,
    })
    .to_string()
}

/// Feed the session one model outcome carrying one tool
/// call and return the parsed action JSON.
fn drive(session: &mut AgentSession, id: &str, name: &str, arguments: &str) -> Value {
    parse(&session.report(&tool_outcome(id, name, arguments)))
}

fn decision(session: &mut AgentSession, word: &str, at_unix: i64) -> Value {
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

fn trail_text(action: &Value) -> String {
    action["trail"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn open_app_args(package: &str) -> String {
    format!("{{\"target\":\"{package}\"}}")
}

fn standing_for(
    package: &str,
    decision: Decision,
    expires_at_unix: Option<i64>,
) -> StandingAnswers {
    let args = serde_json::json!({ "target": package });
    let (payload_hash, recipient) = payload_fingerprint("open_app", &args);
    assert_eq!(recipient, package);
    let mut standing = StandingAnswers::new();
    standing.add(StandingAnswer {
        id: "fence-fixture".to_owned(),
        app_package: Some(package.to_owned()),
        tool: "open_app".to_owned(),
        payload_hash,
        recipient,
        decision,
        created_at_unix: 0,
        expires_at_unix,
    });
    standing
}

// -- the scripted fence proof -----------------------------

#[test]
fn blocked_app_is_refused_at_every_rung_and_never_looked_up() {
    for rung in 0..=3u32 {
        let (mut session, lookups, _notes) = begin(rung, StandingAnswers::new());
        let action = drive(
            &mut session,
            "c1",
            "open_app",
            &open_app_args(BLOCKED_PACKAGE),
        );
        assert_eq!(action["action"], "call_model", "rung {rung}: {action}");
        assert_eq!(lookups.get("open_app"), 0, "rung {rung}");
        assert_eq!(lookups.total(), 0, "rung {rung}");
        let events = action["tool_events"].as_array().expect("tool events");
        assert_eq!(events.len(), 1, "rung {rung}");
        assert_eq!(events[0]["name"], "open_app", "rung {rung}");
        assert_eq!(events[0]["proof"], "refused", "rung {rung}");
        assert_eq!(events[0]["approval"], "blocked", "rung {rung}");
        assert_eq!(events[0]["rung"], rung, "rung {rung}");
        assert_eq!(events[0]["class"], "world_acting", "rung {rung}");
        assert!(
            events[0]["result"]
                .as_str()
                .expect("result text")
                .contains("blocked floor"),
            "rung {rung}: {}",
            events[0]["result"]
        );
        let trail = trail_text(&action);
        assert!(
            trail.contains("stopped by the approvals policy") && trail.contains("blocked floor"),
            "rung {rung} trail: {trail}"
        );
    }
}

#[test]
fn unknown_app_parks_at_every_rung_and_deny_once_never_runs_it() {
    for rung in 0..=3u32 {
        let (mut session, lookups, notes) = begin(rung, StandingAnswers::new());
        let action = drive(
            &mut session,
            "c1",
            "open_app",
            &open_app_args(UNKNOWN_PACKAGE),
        );
        assert_eq!(
            action["action"], "await_tool_approval",
            "rung {rung}: {action}"
        );
        assert_eq!(action["tool"], "open_app", "rung {rung}");
        assert_eq!(action["rung"], rung, "rung {rung}");
        assert_eq!(lookups.total(), 0, "rung {rung}");
        assert!(
            trail_text(&action).contains("waiting for the user's answer"),
            "rung {rung}"
        );

        let action = decision(&mut session, "deny_once", NOW);
        assert_eq!(action["action"], "call_model", "rung {rung}: {action}");
        assert_eq!(lookups.get("open_app"), 0, "rung {rung}");
        assert_eq!(lookups.total(), 0, "rung {rung}");
        assert_eq!(notes.total(), 0, "rung {rung}");
        let events = action["tool_events"].as_array().expect("tool events");
        assert_eq!(events.len(), 1, "rung {rung}");
        assert_eq!(events[0]["proof"], "denied", "rung {rung}");
        assert_eq!(events[0]["approval"], "denied_once", "rung {rung}");
    }
}

#[test]
fn unknown_app_allow_once_executes_exactly_once_at_every_rung() {
    for rung in 0..=3u32 {
        let (mut session, lookups, notes) = begin(rung, StandingAnswers::new());
        let action = drive(
            &mut session,
            "c1",
            "open_app",
            &open_app_args(UNKNOWN_PACKAGE),
        );
        assert_eq!(
            action["action"], "await_tool_approval",
            "rung {rung}: {action}"
        );
        assert_eq!(lookups.total(), 0, "rung {rung}");

        let action = decision(&mut session, "allow_once", NOW);
        assert_eq!(action["action"], "call_model", "rung {rung}: {action}");
        assert_eq!(lookups.get("open_app"), 1, "rung {rung}");
        assert_eq!(lookups.total(), 1, "rung {rung}");
        assert_eq!(notes.get("open_app"), 1, "rung {rung}");
        let events = action["tool_events"].as_array().expect("tool events");
        assert_eq!(events.len(), 1, "rung {rung}");
        assert_eq!(events[0]["proof"], "executed", "rung {rung}");
        assert_eq!(events[0]["approval"], "allowed_once", "rung {rung}");
    }
}

#[test]
fn known_app_parks_at_rungs_0_and_1_and_executes_at_rungs_2_and_3() {
    // Rung 0, Confirm everything: parks.
    // Rung 1, Confirm risky: parks for a WorldActing call.
    // See the module doc for why this is the landed and
    // plan-consistent behavior.
    for rung in [0u32, 1] {
        let (mut session, lookups, _notes) = begin(rung, StandingAnswers::new());
        let action = drive(
            &mut session,
            "c1",
            "open_app",
            &open_app_args(KNOWN_PACKAGE),
        );
        assert_eq!(
            action["action"], "await_tool_approval",
            "rung {rung}: {action}"
        );
        assert_eq!(action["tool"], "open_app", "rung {rung}");
        assert_eq!(lookups.total(), 0, "rung {rung}");
        let action = decision(&mut session, "deny_once", NOW);
        let events = action["tool_events"].as_array().expect("tool events");
        assert_eq!(events[0]["proof"], "denied", "rung {rung}");
        assert_eq!(events[0]["approval"], "denied_once", "rung {rung}");
        assert_eq!(lookups.total(), 0, "rung {rung}");
    }

    // Rungs 2 and 3, Full auto and Full access: execute
    // without parking.
    for rung in [2u32, 3] {
        let (mut session, lookups, _notes) = begin(rung, StandingAnswers::new());
        let action = drive(
            &mut session,
            "c1",
            "open_app",
            &open_app_args(KNOWN_PACKAGE),
        );
        assert_eq!(action["action"], "call_model", "rung {rung}: {action}");
        assert_eq!(lookups.get("open_app"), 1, "rung {rung}");
        assert_eq!(lookups.total(), 1, "rung {rung}");
        let events = action["tool_events"].as_array().expect("tool events");
        assert_eq!(events.len(), 1, "rung {rung}");
        assert_eq!(events[0]["proof"], "executed", "rung {rung}");
        assert_eq!(events[0]["approval"], "not_asked", "rung {rung}");
        assert_eq!(events[0]["rung"], rung, "rung {rung}");
    }
}

#[test]
fn standing_allow_executes_the_unknown_app_at_rung_0_without_parking() {
    let standing = standing_for(UNKNOWN_PACKAGE, Decision::Allow, None);
    let (mut session, lookups, _notes) = begin(0, standing);
    let action = drive(
        &mut session,
        "c1",
        "open_app",
        &open_app_args(UNKNOWN_PACKAGE),
    );
    assert_eq!(action["action"], "call_model", "{action}");
    assert_eq!(lookups.get("open_app"), 1);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["proof"], "executed");
    assert_eq!(events[0]["approval"], "standing_answer");
    assert_eq!(events[0]["rung"], 0);
}

#[test]
fn standing_deny_refuses_the_unknown_app_with_proof_denied_and_zero_lookups() {
    let standing = standing_for(UNKNOWN_PACKAGE, Decision::Deny, None);
    let (mut session, lookups, _notes) = begin(0, standing);
    let action = drive(
        &mut session,
        "c1",
        "open_app",
        &open_app_args(UNKNOWN_PACKAGE),
    );
    assert_eq!(action["action"], "call_model", "{action}");
    assert_eq!(lookups.total(), 0);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["proof"], "denied");
    assert_eq!(events[0]["approval"], "standing_answer");
    assert!(
        events[0]["result"]
            .as_str()
            .expect("result text")
            .contains("standing answer"),
        "{}",
        events[0]["result"]
    );
    assert!(trail_text(&action).contains("stopped by the approvals policy"));
}

#[test]
fn expired_standing_allow_parks_again() {
    // The standing Allow expires at 1000. The session
    // clock starts at 0, so the expiry is proven by first
    // moving the session decision clock to NOW (2000)
    // through a real decision command: a location ask
    // parks, deny_once answers it with at_unix NOW, and
    // that command is what sets the clock the policy
    // judges expiry against. No private internals are
    // touched.
    let standing = standing_for(UNKNOWN_PACKAGE, Decision::Allow, Some(1_000));
    let (mut session, lookups, _notes) = begin(0, standing);

    let action = drive(&mut session, "c1", "get_location", "{}");
    assert_eq!(action["action"], "await_tool_approval", "{action}");
    let action = decision(&mut session, "deny_once", NOW);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events[0]["proof"], "denied");
    assert_eq!(lookups.get("get_location"), 0);

    let action = drive(
        &mut session,
        "c2",
        "open_app",
        &open_app_args(UNKNOWN_PACKAGE),
    );
    assert_eq!(action["action"], "await_tool_approval", "{action}");
    assert_eq!(action["tool"], "open_app");
    assert_eq!(lookups.get("open_app"), 0);
    let action = decision(&mut session, "deny_once", NOW);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events[0]["proof"], "denied");
    assert_eq!(events[0]["approval"], "denied_once");
    assert_eq!(lookups.get("open_app"), 0);
}

#[test]
fn location_still_parks_at_full_access() {
    let (mut session, lookups, _notes) = begin(3, StandingAnswers::new());
    let action = drive(&mut session, "c1", "get_location", "{}");
    assert_eq!(action["action"], "await_tool_approval", "{action}");
    assert_eq!(action["tool"], "get_location");
    assert_eq!(action["class"], "sensitive");
    assert_eq!(action["rung"], 3);
    assert_eq!(action["prompt"]["non_waivable"], "location_ask");
    assert_eq!(action["prompt"]["standing_offered"], false);
    assert_eq!(action["prompt"]["may_auto_continue"], false);
    assert_eq!(lookups.total(), 0);
    assert!(trail_text(&action).contains("waiting for the user's answer"));

    let action = decision(&mut session, "deny_once", NOW);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events[0]["proof"], "denied");
    assert_eq!(events[0]["approval"], "denied_once");
    assert_eq!(lookups.total(), 0);
}

#[test]
fn plain_tools_still_execute_through_the_same_fence() {
    // Sanity that the stub and the fence let ordinary
    // calls run where the ladder allows them: a plain
    // WorldActing alarm at rung 2 and a ReadOnly calc at
    // rung 1, each exactly once with an executed event.
    let (mut session, lookups, _notes) = begin(2, StandingAnswers::new());
    let action = drive(&mut session, "c1", "set_alarm", "{\"time\":\"07:00\"}");
    assert_eq!(action["action"], "call_model", "{action}");
    assert_eq!(lookups.get("set_alarm"), 1);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events[0]["proof"], "executed");
    assert_eq!(events[0]["approval"], "not_asked");

    let (mut session, lookups, _notes) = begin(1, StandingAnswers::new());
    let action = drive(&mut session, "c1", "calc", "{\"expr\":\"1+1\"}");
    assert_eq!(action["action"], "call_model", "{action}");
    assert_eq!(lookups.get("calc"), 1);
    let events = action["tool_events"].as_array().expect("tool events");
    assert_eq!(events[0]["proof"], "executed");
    assert_eq!(events[0]["approval"], "not_asked");
    assert_eq!(events[0]["class"], "read_only");
}
