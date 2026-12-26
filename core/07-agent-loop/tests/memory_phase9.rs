//! Lane B Phase 9 loop proof: memory wired into the
//! agent loop, end to end against a REAL pa-memory store.
//!
//! The scenario follows the Phase 9 gate in
//! docs/HARNESS-PLAN.md: teach the app a preference in
//! one chat, watch it recalled in a new chat, watch a
//! tool-derived memory stop at the non-waivable confirm
//! even at Full access, then forget it and watch it gone
//! from the store, the checkpoints, the scratchpad, and
//! the next run's assembly record. A second test holds
//! recall inside the local cap on a loaded 500-memory
//! store.
//!
//! Note on signatures: the brief for this lane wrote the
//! pa-memory calls without their `Result` wrappers; the
//! landed crate returns `Result<_, MemoryError>` from
//! `open_in_memory`, `add`, `forget`, `save_checkpoint`,
//! `load_checkpoint`, and `select_recall`, so this test
//! unwraps them. The shapes and field names match the
//! brief exactly.

use std::sync::{Arc, Mutex};

use pa_agent_loop::{AgentSession, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::StandingAnswers;
use pa_config::{ContextCaps, Settings};
use pa_memory::Store;
use serde_json::Value;

const NOW: i64 = 1_700_000_000;
const KEY: [u8; 32] = [7u8; 32];

// -- the memory registry ----------------------------------

/// A ToolRegistry wrapping a real pa-memory Store. The
/// memory family is implemented per pa_memory::tools:
/// remember, forget, and memory_list run against the
/// store for real. The scratchpad and todo tools return
/// an honest not-connected error here: their wiring is
/// app-core's, not the agent loop's, and this registry
/// says so rather than faking them.
struct MemoryRegistry {
    store: Arc<Mutex<Store>>,
    /// The thread this run belongs to: remember saves
    /// with this as the memory's source chat.
    thread_id: String,
}

impl ToolRegistry for MemoryRegistry {
    fn lookup(&self, name: &str, arguments: &Value) -> ToolOutcome {
        let store = self.store.lock().expect("store lock");
        match name {
            "remember" => {
                let text = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("");
                let kind = arguments
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("fact");
                // The stamped provenance the loop put on
                // the arguments is the source kind.
                let source_kind = arguments
                    .get("derived_from")
                    .and_then(|v| v.as_str())
                    .unwrap_or("derived");
                match store.add(kind, text, &self.thread_id, source_kind, NOW) {
                    Ok(id) => ToolOutcome::ok(format!("Saved to memory. [memory:{id}]")),
                    Err(e) => ToolOutcome::error(format!("remember failed: {e}")),
                }
            }
            "forget" => {
                let id = arguments
                    .get("memory_id")
                    .and_then(|v| v.as_u64())
                    .or_else(|| arguments.get("id").and_then(|v| v.as_u64()))
                    .unwrap_or(0);
                match store.forget(id) {
                    Ok(report) if report.forgotten => {
                        ToolOutcome::ok(format!("Forgot memory {id}."))
                    }
                    Ok(_) => ToolOutcome::error(format!("Memory {id} was not there.")),
                    Err(e) => ToolOutcome::error(format!("forget failed: {e}")),
                }
            }
            "memory_list" => match store.list() {
                Ok(memories) if memories.is_empty() => {
                    ToolOutcome::ok("No memories are saved.")
                }
                Ok(memories) => {
                    let lines: Vec<String> = memories
                        .iter()
                        .map(|m| format!("- (#{}) {}", m.id, m.text))
                        .collect();
                    ToolOutcome::ok(lines.join("\n"))
                }
                Err(e) => ToolOutcome::error(format!("memory_list failed: {e}")),
            },
            "scratchpad_write" | "scratchpad_read" | "todo_set" | "todo_list" => {
                ToolOutcome::error(
                    "That memory working-note tool is not connected in this test registry; its wiring belongs to app-core.",
                )
            }
            other => ToolOutcome::error(format!("unknown tool {other}")),
        }
    }

    fn tool_schemas(&self) -> Value {
        pa_memory::memory_tool_schemas()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        let (family, class_word) = pa_memory::memory_tool_class(name)?;
        let class = match class_word {
            "world_acting" => ToolClass::WorldActing,
            "phone_read" => ToolClass::PhoneRead,
            "read_only" => ToolClass::ReadOnly,
            "network_read" => ToolClass::NetworkRead,
            "draft_intent" => ToolClass::DraftIntent,
            "sensitive" => ToolClass::Sensitive,
            _ => return None,
        };
        Some(ToolInfo {
            family: family.to_owned(),
            class,
        })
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
                workspace_notes: 500,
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

fn begin_run(
    settings: &Settings,
    store: &Arc<Mutex<Store>>,
    thread_id: &str,
    rung: u32,
    messages: Value,
    memory_recall: String,
    memory_ids: Vec<u64>,
) -> (AgentSession, Value) {
    let begin_json = serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": 4096,
        "messages": messages,
        "identity": "You are AlphaAide.",
        "environment": "Phone, chat section.",
        "skills_index": "skills: none listed",
        "tool_families": [{ "name": "memory", "tokens": 400 }],
        "memory_recall": memory_recall,
        "memory_ids": memory_ids,
        "plan_auto_approved": false,
        "approval_rung": rung,
        "thread_id": thread_id,
    })
    .to_string();
    let (mut session, first) = AgentSession::begin(&begin_json, settings);
    let first = parse(&first);
    assert_eq!(first["action"], "call_model", "begin: {first}");
    session.set_registry(Box::new(MemoryRegistry {
        store: store.clone(),
        thread_id: thread_id.to_owned(),
    }));
    session.set_approvals(pa_approvals::TierBook::new(), StandingAnswers::new());
    (session, first)
}

fn tool_outcome(id: &str, name: &str, arguments: Value) -> String {
    serde_json::json!({
        "ok": true,
        "text": "",
        "thought": false,
        "tool_calls": [{ "id": id, "name": name, "arguments": arguments.to_string() }],
        "finish_reason": "tool_calls",
        "error_code": "",
        "error_message": "",
        "usage": { "prompt": 10, "completion": 5, "total": 15 },
        "duration_ms": 5,
    })
    .to_string()
}

fn drive(session: &mut AgentSession, id: &str, name: &str, arguments: Value) -> Value {
    parse(&session.report(&tool_outcome(id, name, arguments)))
}

fn decision(session: &mut AgentSession, word: &str) -> Value {
    parse(
        &session.command(
            &serde_json::json!({
                "command": "tool_ask_decision",
                "decision": word,
                "at_unix": NOW,
            })
            .to_string(),
        ),
    )
}

fn trail_lines(action: &Value) -> Vec<String> {
    action["trail"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn pulse_names(action: &Value) -> Vec<String> {
    action["pulses"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

// -- the Phase 9 proof -------------------------------------

#[test]
fn phase9_teach_recall_derived_ask_and_forget() {
    let settings = settings();
    let store = Arc::new(Mutex::new(Store::open_in_memory(&KEY).unwrap()));

    // (a) TEACH: run 1 in thread "t1". The user typed the
    // fact in this chat, so the trace check stamps it
    // user_words; at rung 1 a world-acting save still
    // asks under the ladder, and allow_once runs it.
    let (mut run1, _first) = begin_run(
        &settings,
        &store,
        "t1",
        1,
        serde_json::json!([
            { "role": "user", "content": "Remember this: I take my coffee black." }
        ]),
        String::new(),
        vec![],
    );
    let action = drive(
        &mut run1,
        "c1",
        "remember",
        serde_json::json!({ "text": "I take my coffee black" }),
    );
    assert_eq!(action["action"], "await_tool_approval", "{action}");
    assert_eq!(action["prompt"]["non_waivable"], Value::Null, "{action}");
    assert_eq!(
        action["prompt"]["what"],
        "Save this memory: \"I take my coffee black\". You typed this in this chat.",
        "{action}"
    );
    let action = decision(&mut run1, "allow_once");
    assert_eq!(action["action"], "call_model", "{action}");
    let taught_id = {
        let guard = store.lock().unwrap();
        let memories = guard.list().unwrap();
        assert_eq!(memories.len(), 1, "{memories:?}");
        assert_eq!(memories[0].text, "I take my coffee black");
        assert_eq!(memories[0].source_chat, "t1");
        assert_eq!(memories[0].source_kind, "user_words");
        memories[0].id
    };
    // The save trail line and pulse carry the id and the
    // stamped source, and no trail line of the executing
    // action and no pulse name carries the memory text.
    let lines = trail_lines(&action);
    assert!(
        lines.iter().any(|line| line.contains(&format!(
            "memory: saved memory {taught_id} (source user_words)"
        ))),
        "{lines:?}"
    );
    assert!(
        lines.iter().all(|line| !line.contains("coffee")),
        "{lines:?}"
    );
    let pulses = pulse_names(&action);
    assert!(pulses.contains(&"memory_saved".to_owned()), "{pulses:?}");
    assert!(
        pulses.iter().all(|name| !name.contains("coffee")),
        "{pulses:?}"
    );
    // Run 1's emitted checkpoint, kept for step (d).
    let run1_checkpoint = action["checkpoint"].clone();
    assert_eq!(run1_checkpoint["thread_id"], "t1");

    // (b) RECALL: build the recall block from the store
    // and begin run 2 in a new thread with it on offer.
    let recall = {
        let guard = store.lock().unwrap();
        pa_memory::select_recall(
            &guard,
            "how do I take my coffee?",
            &settings.memory_recall_heading,
            settings.context_caps_for("local").unwrap().memory_recall,
            settings.memory_recall_max_items,
        )
        .unwrap()
    };
    assert_eq!(recall.memories.len(), 1);
    assert_eq!(recall.memories[0].id, taught_id);
    assert!(recall.block_text.contains("I take my coffee black"));
    let recall_ids: Vec<u64> = recall.memories.iter().map(|m| m.id).collect();
    let (mut run2, first2) = begin_run(
        &settings,
        &store,
        "t2",
        3,
        serde_json::json!([
            { "role": "user", "content": "how do I take my coffee?" }
        ]),
        recall.block_text.clone(),
        recall_ids,
    );
    // The first call_model payload's messages contain the
    // fact text under the heading: the recall rode as
    // begin content, and the session put it in the lead
    // system message it charges for.
    let messages = first2["messages"].as_array().unwrap();
    assert!(
        messages.iter().any(|m| {
            m["content"]
                .as_str()
                .map(|c| {
                    c.contains(&settings.memory_recall_heading)
                        && c.contains("I take my coffee black")
                })
                .unwrap_or(false)
        }),
        "{messages:?}"
    );
    // The assembly record's memory_recall part lists the
    // id (ids only, never text).
    let assembly = run2.last_assembly().expect("assembly report");
    let part = assembly["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "memory_recall")
        .expect("memory_recall part");
    assert_eq!(part["memory_ids"], serde_json::json!([taught_id]));
    assert!(part["loaded"].as_u64().unwrap() > 0);

    // (c) DERIVED ASK: in run 2, at rung 3 (Full access),
    // a remember whose text came from a tool result (it
    // is in no user message) parks at the MemoryConfirm
    // ask, and a deny leaves the store unchanged.
    let action = drive(
        &mut run2,
        "c2",
        "remember",
        serde_json::json!({
            "text": "the door code is 4421",
            "derived_from": "tool_output",
        }),
    );
    assert_eq!(action["action"], "await_tool_approval", "{action}");
    assert_eq!(
        action["prompt"]["non_waivable"], "memory_confirm",
        "{action}"
    );
    assert_eq!(action["prompt"]["standing_offered"], false, "{action}");
    assert_eq!(action["prompt"]["may_auto_continue"], false, "{action}");
    let what = action["prompt"]["what"].as_str().unwrap();
    assert!(what.contains("the door code is 4421"), "{what}");
    assert!(what.contains("a tool result"), "{what}");
    assert!(
        what.contains("not from your typing, so it always needs your confirm"),
        "{what}"
    );
    let action = decision(&mut run2, "deny_once");
    assert_eq!(action["action"], "call_model", "{action}");
    {
        let guard = store.lock().unwrap();
        assert_eq!(guard.list().unwrap().len(), 1, "the deny must not save");
    }

    // (d) FORGET: persist run 1's checkpoint into the
    // store and seed a scratchpad line carrying the fact,
    // then forget the taught id through the store (the
    // registry's forget calls this same method) and watch
    // the cascade.
    {
        let guard = store.lock().unwrap();
        guard
            .save_checkpoint("t1", &run1_checkpoint.to_string(), "running", NOW)
            .unwrap();
        guard
            .scratchpad_set(
                "t1",
                "shopping note\nI take my coffee black\nother line",
                NOW,
            )
            .unwrap();
    }
    let report = {
        let guard = store.lock().unwrap();
        guard.forget(taught_id).unwrap()
    };
    assert!(report.forgotten);
    assert!(report.checkpoints_scrubbed >= 1, "{report:?}");
    assert!(report.scratchpad_scrubbed >= 1, "{report:?}");
    {
        let guard = store.lock().unwrap();
        let cp = guard
            .load_checkpoint("t1")
            .unwrap()
            .expect("checkpoint still there, scrubbed");
        assert!(!cp.payload_json.contains("coffee"), "{}", cp.payload_json);
        let pad = guard.scratchpad_get("t1").unwrap();
        assert!(!pad.contains("coffee"), "{pad}");
        assert!(pad.contains("other line"), "{pad}");
        // A fresh recall returns zero memories.
        let fresh = pa_memory::select_recall(
            &guard,
            "how do I take my coffee?",
            &settings.memory_recall_heading,
            settings.context_caps_for("local").unwrap().memory_recall,
            settings.memory_recall_max_items,
        )
        .unwrap();
        assert!(fresh.memories.is_empty());
        assert_eq!(fresh.token_estimate, 0);
        drop(guard);

        // Begin run 3 with that empty recall on offer: the
        // assembly record's memory_ids is empty.
        let (run3, _first3) = begin_run(
            &settings,
            &store,
            "t3",
            3,
            serde_json::json!([
                { "role": "user", "content": "how do I take my coffee?" }
            ]),
            fresh.block_text.clone(),
            fresh.memories.iter().map(|m| m.id).collect(),
        );
        let assembly = run3.last_assembly().expect("assembly report");
        let part = assembly["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "memory_recall")
            .expect("memory_recall part");
        assert_eq!(part["memory_ids"], serde_json::json!([]));
    }
}

#[test]
fn forget_through_a_run_emits_the_pulse_and_trail_line() {
    let settings = settings();
    let store = Arc::new(Mutex::new(Store::open_in_memory(&KEY).unwrap()));
    let taught_id = {
        let guard = store.lock().unwrap();
        guard
            .add("fact", "I take my coffee black", "t1", "user_words", NOW)
            .unwrap()
    };
    // Forget is world-acting; at rung 3 it runs without
    // an ask, and the loop records the memory pulse and
    // trail line with the id from the call arguments.
    let (mut run, _first) = begin_run(
        &settings,
        &store,
        "t2",
        3,
        serde_json::json!([{ "role": "user", "content": "forget that coffee fact" }]),
        String::new(),
        vec![],
    );
    let action = drive(
        &mut run,
        "c1",
        "forget",
        serde_json::json!({ "memory_id": taught_id }),
    );
    assert_eq!(action["action"], "call_model", "{action}");
    let pulses = pulse_names(&action);
    assert!(
        pulses.contains(&"memory_forgotten".to_owned()),
        "{pulses:?}"
    );
    let lines = trail_lines(&action);
    assert!(
        lines
            .iter()
            .any(|line| line.contains(&format!("memory: forgot memory {taught_id}"))),
        "{lines:?}"
    );
    let guard = store.lock().unwrap();
    assert!(guard.list().unwrap().is_empty());
}

#[test]
fn recall_stays_inside_the_local_cap_on_a_500_memory_store() {
    // (e) CAP: a loaded store, the local memory cap, and
    // the selected block must fit inside it.
    let settings = settings();
    let store = Store::open_in_memory(&KEY).unwrap();
    for i in 0..500i64 {
        let text = if i % 25 == 0 {
            format!("coffee sugar milk special note {i} with extra words to fill the line")
        } else {
            format!("filler memory {i} about nothing in particular at all")
        };
        store
            .add("fact", &text, "seed", "user_words", 1_000 + i)
            .unwrap();
    }
    let cap = settings.context_caps_for("local").unwrap().memory_recall;
    let recall = pa_memory::select_recall(
        &store,
        "coffee sugar milk",
        &settings.memory_recall_heading,
        cap,
        settings.memory_recall_max_items,
    )
    .unwrap();
    assert!(!recall.memories.is_empty());
    assert!(
        recall.token_estimate <= cap,
        "estimate {} over cap {cap}",
        recall.token_estimate
    );
}
