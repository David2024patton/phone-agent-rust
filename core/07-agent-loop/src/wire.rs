//! Parsing the JSON the shell hands the session: the
//! begin call, one step outcome, one compaction outcome,
//! and one command. Bad JSON parses to `None`; the session
//! decides what that means and logs it. Unknown fields are
//! carried through on messages untouched (tool_calls and
//! tool_call_id ride along as raw values).

use serde_json::Value;

/// The resume state carried by a begin call, from a
/// session checkpoint (Phase 9): where the earlier run
/// stopped, so this run continues from there.
#[derive(Debug, Clone, Default)]
pub struct ResumeInput {
    /// Steps the earlier run already used.
    pub steps_used: u64,
    /// The step the earlier run was on.
    pub current_step: u64,
    /// The earlier run's plan text, or "".
    pub plan_text: String,
    /// The earlier run's tool-event ledger, from the
    /// checkpoint's "tool_events" array: the full event
    /// objects, so the resumed session's caps count from
    /// the same ledger and effecting steps keep their
    /// completion marks. Absent means an empty ledger.
    pub tool_events: Vec<Value>,
    /// The earlier run's step records, from the
    /// checkpoint's "step_records" array (0.36.144), so a
    /// resumed run's surface keeps the earlier steps'
    /// rows and segments. Absent means none recorded.
    pub step_records: Vec<Value>,
    /// One bool per plan step from the checkpoint's
    /// "plan_claimed": true when the step's proof was not
    /// open. The fallback proof source when "plan_proof"
    /// is absent: a true step comes back claimed only.
    pub plan_claimed: Vec<bool>,
    /// One proof word per plan step from the checkpoint's
    /// "plan_proof" ("open", "claimed", "proven"). Absent
    /// or empty means fall back to `plan_claimed`.
    pub plan_proof: Vec<String>,
    /// The earlier run's count of compactions that landed
    /// with no progress between them, from the
    /// checkpoint's "compaction_no_progress_count", so
    /// the livelock guard continues the count across a
    /// resume instead of restarting it.
    pub compaction_no_progress_count: u64,
    /// The earlier run's task budget usage, from the
    /// checkpoint's "task_budget" record (NG15): the spent
    /// totals a resume keeps. Absent means zeroed, so an
    /// older checkpoint resumes with no spent budget.
    pub budget_used_tokens: u64,
    /// The earlier run's spent cost in USD, from the same
    /// record. Carried from birth for the part 2 cost
    /// budget; part 1 feeds it no new prices.
    pub budget_used_cost_usd: f64,
    /// The earlier run's accumulated active milliseconds,
    /// from the same record.
    pub budget_elapsed_ms: u64,
    /// The earlier run's per-request usage rows, from
    /// the checkpoint's "usage_rows" array (0.36.145):
    /// a resumed run keeps its cache surface whole, the
    /// rows it already recorded riding beside the new
    /// ones. Absent means no rows.
    pub usage_rows: Vec<crate::usage_rows::UsageRow>,
}

/// The parsed begin call.
#[derive(Debug, Clone)]
pub struct BeginInput {
    /// "act" or "plan".
    pub mode: String,
    /// Brain class name: "local", "free", or "cloud".
    pub brain_class: String,
    /// The brain's window, in tokens.
    pub window_tokens: u64,
    /// The provider serving this run, from "provider_id"
    /// (NG13). With `model` it forms the overflow
    /// learning key "providerId|model". Absent means ""
    /// (no key, so nothing is learned this run).
    pub provider_id: String,
    /// The model this run talks to, from "model" (NG13).
    /// Absent means "".
    pub model: String,
    /// Stored messages, raw JSON values.
    pub messages: Vec<Value>,
    /// Identity text for the assembly.
    pub identity: String,
    /// Environment line for the assembly.
    pub environment: String,
    /// Skills index text for the assembly.
    pub skills_index: String,
    /// Tool families: (name, schema tokens).
    pub tool_families: Vec<(String, u64)>,
    /// The memory recall block text itself, from the
    /// "memory_recall" begin key. The session derives
    /// the token offer from this content (see
    /// `AgentSession::begin`), so a charge without
    /// content is impossible by construction: no text,
    /// no tokens offered, nothing charged.
    pub memory_recall: String,
    /// The workspace notes block text itself, from the
    /// "workspace_notes" begin key: the core notes of the
    /// run's own workspace plus its topic names, prepared
    /// by the shell from that workspace's files only.
    /// Like `memory_recall`, the session derives its
    /// token offer from the content itself.
    pub workspace_notes: String,
    /// The playbook block text itself, from the
    /// "playbook" begin key. Like `memory_recall`, the
    /// session derives its token offer from the content
    /// itself, so the charge and the content can never
    /// disagree.
    pub playbook: String,
    /// The playbook names on offer, from the
    /// "playbook_names" JSON array. Absent means empty.
    pub playbook_names: Vec<String>,
    /// The per-chat pinned instructions text itself,
    /// from the "pins" begin key. Like `memory_recall`,
    /// the session derives its token charge from the
    /// content itself, so the charge and the content can
    /// never disagree. Absent means empty.
    pub pins: String,
    // Perception is never a begin standing part: it
    // enters per look as tool results during the run,
    // so there is deliberately no perception field
    // here at all.
    /// The plan needs no separate approval.
    pub plan_auto_approved: bool,
    /// The approval rung in force (Phase 7 owns the
    /// ladder; Phase 6 stores it and hands it to the ask
    /// policy). Absent in the call means rung 0.
    pub approval_rung: u32,
    /// The chat thread this run belongs to, from
    /// "thread_id". Absent means "" (no thread, so no
    /// session checkpoint is emitted).
    pub thread_id: String,
    /// True when this run is a Chat turn (NG18), from
    /// "chat_turn". The hidden notes and the research
    /// and image nudges apply to Chat turns only; Code
    /// turns never get them. Absent means false.
    pub chat_turn: bool,
    /// The turn's search depth word, from
    /// "search_depth" (the chat's own pick when it has
    /// one). Absent means "" and the session falls back
    /// to the global chat_search_depth setting.
    pub search_depth: String,
    /// The chat's resolved image frequency word, from
    /// "image_frequency" (the shell resolves the
    /// per-chat pick against the global setting before
    /// the begin). Absent means "" and the session
    /// falls back to the global chat_image_frequency
    /// setting.
    pub image_frequency: String,
    /// The memory ids on offer for recall, from the
    /// "memory_ids" JSON array. Absent means empty.
    pub memory_ids: Vec<u64>,
    /// Resume state from a session checkpoint, from the
    /// optional "resume" object. Absent means a fresh run.
    pub resume: Option<ResumeInput>,
    /// The run is router-managed fallback (NG14): step
    /// retries are off for such runs, the original's
    /// call-site opt-out. Absent means false.
    pub managed_fallback: bool,
    /// The run's door is self-hosted (localhost or LAN,
    /// NG14): a stall failure is final there. Absent
    /// means false.
    pub self_hosted: bool,
    /// The task's budget limits, from the optional
    /// "task_limits" object (NG15): per-task record fields
    /// the shell stamps from the chat's stored limits, all
    /// zero (unlimited) when absent.
    pub task_limits: crate::budget::TaskLimits,
    /// Live availability for the capability line
    /// (0.36.63), from the optional "availability"
    /// object the shell stamps at begin after probing
    /// the Phase 8 surfaces: perception_available,
    /// actions_available, virtual_display_available.
    /// Absent means all false, so nothing is claimed
    /// from an unprobed surface.
    pub availability: crate::capability::Availability,
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_owned()
}

fn u64_field(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(|x| x.as_u64()).unwrap_or(0)
}

fn str_array_field(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn bool_field(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// Parse a begin call. `None` on bad JSON.
pub fn parse_begin(json: &str) -> Option<BeginInput> {
    let v: Value = serde_json::from_str(json).ok()?;
    let messages = v
        .get("messages")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();
    let tool_families = v
        .get("tool_families")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .map(|f| (str_field(f, "name"), u64_field(f, "tokens")))
                .collect()
        })
        .unwrap_or_default();
    let memory_ids = v
        .get("memory_ids")
        .and_then(|m| m.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_u64()).collect())
        .unwrap_or_default();
    let resume = v
        .get("resume")
        .filter(|r| r.is_object())
        .map(|r| ResumeInput {
            steps_used: u64_field(r, "steps_used"),
            current_step: u64_field(r, "current_step"),
            plan_text: str_field(r, "plan_text"),
            tool_events: r
                .get("tool_events")
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default(),
            step_records: r
                .get("step_records")
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default(),
            plan_claimed: r
                .get("plan_claimed")
                .and_then(|t| t.as_array())
                .map(|arr| arr.iter().map(|x| x.as_bool().unwrap_or(false)).collect())
                .unwrap_or_default(),
            plan_proof: str_array_field(r, "plan_proof"),
            compaction_no_progress_count: u64_field(r, "compaction_no_progress_count"),
            budget_used_tokens: u64_field(r, "budget_used_tokens"),
            budget_used_cost_usd: r
                .get("budget_used_cost_usd")
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0),
            budget_elapsed_ms: u64_field(r, "budget_elapsed_ms"),
            usage_rows: r
                .get("usage_rows")
                .map(crate::usage_rows::rows_from_json)
                .unwrap_or_default(),
        });
    let mode = str_field(&v, "mode");
    Some(BeginInput {
        mode: if mode.is_empty() {
            "act".to_owned()
        } else {
            mode
        },
        brain_class: {
            let b = str_field(&v, "brain_class");
            if b.is_empty() {
                "local".to_owned()
            } else {
                b
            }
        },
        window_tokens: u64_field(&v, "window_tokens"),
        provider_id: str_field(&v, "provider_id"),
        model: str_field(&v, "model"),
        messages,
        identity: str_field(&v, "identity"),
        environment: str_field(&v, "environment"),
        skills_index: str_field(&v, "skills_index"),
        tool_families,
        memory_recall: str_field(&v, "memory_recall"),
        workspace_notes: str_field(&v, "workspace_notes"),
        playbook: str_field(&v, "playbook"),
        playbook_names: str_array_field(&v, "playbook_names"),
        pins: str_field(&v, "pins"),
        plan_auto_approved: bool_field(&v, "plan_auto_approved"),
        approval_rung: u64_field(&v, "approval_rung") as u32,
        thread_id: str_field(&v, "thread_id"),
        chat_turn: bool_field(&v, "chat_turn"),
        search_depth: str_field(&v, "search_depth"),
        image_frequency: str_field(&v, "image_frequency"),
        memory_ids,
        resume,
        managed_fallback: bool_field(&v, "managed_fallback"),
        self_hosted: bool_field(&v, "self_hosted"),
        task_limits: v
            .get("task_limits")
            .map(crate::budget::TaskLimits::from_json)
            .unwrap_or_default(),
        availability: v
            .get("availability")
            .map(|a| crate::capability::Availability {
                perception_available: bool_field(a, "perception_available"),
                actions_available: bool_field(a, "actions_available"),
                virtual_display_available: bool_field(a, "virtual_display_available"),
            })
            .unwrap_or_default(),
    })
}

/// One tool call in a step outcome.
#[derive(Debug, Clone)]
pub struct ToolCall {
    /// The call id the tool message answers to.
    pub id: String,
    /// The tool's name.
    pub name: String,
    /// The call arguments, raw: a string or an object.
    pub arguments: Value,
    /// The call in the nested OpenAI wire shape, for the
    /// assistant message that carries it back to the model
    /// (see `parse_tool_call` for why it is normalized).
    pub raw: Value,
}

/// The parsed report of one model step.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// The step succeeded.
    pub ok: bool,
    /// The reply text (may be empty).
    pub text: String,
    /// The reply carried thinking (recorded, not acted on).
    pub thought: bool,
    /// Tool calls the reply asked for.
    pub tool_calls: Vec<ToolCall>,
    /// "stop", "length", "tool_calls", or none.
    pub finish_reason: Option<String>,
    /// Stable machine error code, or "".
    pub error_code: String,
    /// The door's own error words, or "".
    pub error_message: String,
    /// usage.total when the door reported usage, else 0.
    pub usage_total: u64,
    /// usage.prompt when the door reported the split, else
    /// 0 (NG15 part 2): the priced half of the step's
    /// usage. A report with a total but no split prices
    /// nothing, because a total cannot be split honestly
    /// after the fact.
    pub usage_prompt: u64,
    /// usage.completion when the door reported the split,
    /// else 0 (NG15 part 2).
    pub usage_completion: u64,
    /// usage.cached (cache-read tokens inside the prompt
    /// count) when reported, else 0 (NG15 part 2).
    pub usage_cached: u64,
    /// usage.cache_write (cache-write tokens inside the
    /// prompt count) when reported, else 0 (NG15 part 2).
    pub usage_cache_write: u64,
    /// usage.cached as a presence fact: `Some` only when
    /// the report's usage object carried the key at all.
    /// The step record renders the split only when it was
    /// reported; a reported zero and an unreported split
    /// are different facts (0.36.144).
    pub usage_cached_reported: Option<u64>,
    /// usage.cache_write as a presence fact, like the
    /// cached count.
    pub usage_cache_write_reported: Option<u64>,
    /// usage.reasoning (reasoning tokens inside the
    /// completion count) when the report carried it.
    pub usage_reasoning: Option<u64>,
    /// Bytes of reasoning text the step produced, counted
    /// at the wire and reported as `reasoning_bytes`: the
    /// estimate basis for a step whose door reported no
    /// reasoning token split. 0 when none was reported.
    pub reasoning_bytes: u64,
    /// Step duration in milliseconds, as reported.
    pub duration_ms: u64,
    /// Numeric HTTP status of a failed step, when the door
    /// reported one (NG14): the retrier's explicit-code
    /// input. Absent means no status was reported.
    pub status_code: Option<u32>,
    /// The door's Retry-After for a failed step, in
    /// seconds, from the header, the body, or the stream
    /// failure field, in that order (NG14). Absent means
    /// the door did not ask for a specific wait.
    pub retry_after_seconds: Option<u64>,
    /// The failure's own retryable flag, when it set one
    /// (NG14): Some(false) vetoes step retry outright (the
    /// free-quota case). Absent means the failure took no
    /// position.
    pub retryable: Option<bool>,
}

/// Parse one reported tool call, accepting both shapes a
/// shell can report: the flat `{"id", "name", "arguments"}`
/// our own stream plumbing produces, and the nested OpenAI
/// shape `{"id", "type": "function", "function": {"name",
/// "arguments"}}`. The stored `raw` is always rebuilt in
/// the nested wire shape, because that is the only shape
/// strict doors accept when the call is carried back to
/// them in the conversation history: a flat call fed back
/// verbatim was rejected live by a routed provider with a
/// "missing field function" error (Kilo proof run,
/// 2026-12-20). Arguments ride as a string on the wire:
/// a reported string is kept, anything else is serialized.
fn parse_tool_call(c: &Value) -> ToolCall {
    let function = c.get("function");
    let name = match str_field(c, "name") {
        flat if !flat.is_empty() => flat,
        _ => function.map(|f| str_field(f, "name")).unwrap_or_default(),
    };
    let arguments = c
        .get("arguments")
        .cloned()
        .or_else(|| function.and_then(|f| f.get("arguments").cloned()))
        .unwrap_or(Value::Null);
    let arguments_text = match &arguments {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let id = str_field(c, "id");
    let raw = serde_json::json!({
        "id": id,
        "type": "function",
        "function": {"name": name, "arguments": arguments_text},
    });
    ToolCall {
        id,
        name,
        arguments,
        raw,
    }
}

/// Parse one step outcome. `None` on bad JSON.
pub fn parse_outcome(json: &str) -> Option<Outcome> {
    let v: Value = serde_json::from_str(json).ok()?;
    let tool_calls = v
        .get("tool_calls")
        .and_then(|t| t.as_array())
        .map(|arr| arr.iter().map(parse_tool_call).collect())
        .unwrap_or_default();
    Some(Outcome {
        ok: bool_field(&v, "ok"),
        text: str_field(&v, "text"),
        thought: bool_field(&v, "thought"),
        tool_calls,
        finish_reason: v
            .get("finish_reason")
            .and_then(|f| f.as_str())
            .map(str::to_owned),
        error_code: str_field(&v, "error_code"),
        error_message: str_field(&v, "error_message"),
        usage_total: v.get("usage").map(|u| u64_field(u, "total")).unwrap_or(0),
        usage_prompt: v.get("usage").map(|u| u64_field(u, "prompt")).unwrap_or(0),
        usage_completion: v
            .get("usage")
            .map(|u| u64_field(u, "completion"))
            .unwrap_or(0),
        usage_cached: v.get("usage").map(|u| u64_field(u, "cached")).unwrap_or(0),
        usage_cache_write: v
            .get("usage")
            .map(|u| u64_field(u, "cache_write"))
            .unwrap_or(0),
        usage_cached_reported: v
            .get("usage")
            .and_then(|u| u.get("cached"))
            .and_then(|n| n.as_u64()),
        usage_cache_write_reported: v
            .get("usage")
            .and_then(|u| u.get("cache_write"))
            .and_then(|n| n.as_u64()),
        usage_reasoning: v
            .get("usage")
            .and_then(|u| u.get("reasoning"))
            .and_then(|n| n.as_u64()),
        reasoning_bytes: u64_field(&v, "reasoning_bytes"),
        duration_ms: u64_field(&v, "duration_ms"),
        status_code: v
            .get("status_code")
            .and_then(|s| s.as_u64())
            .map(|s| s as u32),
        retry_after_seconds: v.get("retry_after_seconds").and_then(|s| s.as_u64()),
        retryable: v.get("retryable").and_then(|s| s.as_bool()),
    })
}

/// The parsed report of one compaction call.
#[derive(Debug, Clone)]
pub struct CompactionOutcome {
    /// The summary call succeeded.
    pub ok: bool,
    /// The summary text.
    pub summary_text: String,
    /// The finish reason the door reported ("stop",
    /// "length", "tool_calls", and the rest of the
    /// rejection set pass through untouched), or none.
    pub finish_reason: Option<String>,
    /// Stable machine error code of a failed summary call
    /// (NG14), or "".
    pub error_code: String,
    /// The door's own error words for a failed summary
    /// call (NG14), or "".
    pub error_message: String,
    /// Numeric HTTP status of a failed summary call, when
    /// reported (NG14).
    pub status_code: Option<u32>,
    /// The door's Retry-After for a failed summary call,
    /// in seconds, when reported (NG14).
    pub retry_after_seconds: Option<u64>,
    /// The failure's own retryable flag, when it set one
    /// (NG14).
    pub retryable: Option<bool>,
    /// True when the reply carried tool calls instead of
    /// a summary (NG16): the compaction judge rejects on
    /// this signal, the original's rule.
    pub has_tool_calls: bool,
    /// usage.prompt of the summary call when the door
    /// reported the split, else 0 (NG15 part 2): a
    /// compaction call is a model call and its cost lands
    /// on the same task budget, the original's shape.
    pub usage_prompt: u64,
    /// usage.completion of the summary call, else 0.
    pub usage_completion: u64,
    /// usage.cached of the summary call, else 0.
    pub usage_cached: u64,
    /// usage.cache_write of the summary call, else 0.
    pub usage_cache_write: u64,
    /// usage.cached of the summary call as a presence
    /// fact, like the step outcome's (0.36.145, in
    /// 0.36.144's shape): `Some` only when the report's
    /// usage object carried the key at all. The usage
    /// row a compaction records keys its reported flag
    /// on it.
    pub usage_cached_reported: Option<u64>,
}

/// Parse one compaction outcome. `None` on bad JSON.
pub fn parse_compaction_outcome(json: &str) -> Option<CompactionOutcome> {
    let v: Value = serde_json::from_str(json).ok()?;
    let tool_calls = v
        .get("tool_calls")
        .and_then(|t| t.as_array())
        .map(|arr| !arr.is_empty())
        .unwrap_or(false);
    Some(CompactionOutcome {
        ok: bool_field(&v, "ok"),
        summary_text: str_field(&v, "summary_text"),
        finish_reason: v
            .get("finish_reason")
            .and_then(|f| f.as_str())
            .map(str::to_owned),
        error_code: str_field(&v, "error_code"),
        error_message: str_field(&v, "error_message"),
        status_code: v
            .get("status_code")
            .and_then(|s| s.as_u64())
            .map(|s| s as u32),
        retry_after_seconds: v.get("retry_after_seconds").and_then(|s| s.as_u64()),
        retryable: v.get("retryable").and_then(|s| s.as_bool()),
        has_tool_calls: tool_calls || bool_field(&v, "has_tool_calls"),
        usage_prompt: v.get("usage").map(|u| u64_field(u, "prompt")).unwrap_or(0),
        usage_completion: v
            .get("usage")
            .map(|u| u64_field(u, "completion"))
            .unwrap_or(0),
        usage_cached: v.get("usage").map(|u| u64_field(u, "cached")).unwrap_or(0),
        usage_cache_write: v
            .get("usage")
            .map(|u| u64_field(u, "cache_write"))
            .unwrap_or(0),
        usage_cached_reported: v
            .get("usage")
            .and_then(|u| u.get("cached"))
            .and_then(|n| n.as_u64()),
    })
}

/// The parsed command call.
#[derive(Debug, Clone)]
pub struct Command {
    /// "pause", "resume", "stop", "approve_plan",
    /// "reject_plan", or "tool_ask_decision".
    pub name: String,
    /// A plain-words note riding with the command, or "".
    pub note: String,
    /// The user's answer to a tool ask: true allows the
    /// parked call, false denies it. Only read by the
    /// "tool_ask_decision" command; absent means false.
    pub allow: bool,
    /// The decision word riding with a "tool_ask_decision"
    /// command: "allow_once", "always_allow", "deny_once",
    /// "always_deny", or "expired". Absent means the
    /// session falls back to the `allow` bool (allow_once
    /// when true, deny_once when false).
    pub decision: Option<String>,
    /// The time the driver reports for a
    /// "tool_ask_decision" command, seconds since the
    /// epoch, supplied by the Java driver. The loop never
    /// reads a clock itself. Absent means 0.
    pub at_unix: i64,
    /// A free text payload riding with the command (the
    /// "text" field): a steering message, a side
    /// question, a delegated task, a goal text, or a
    /// judge reply, by command. Absent means "".
    pub text: String,
    /// The whole command object, for commands whose
    /// fields do not fit the fixed shape above (the
    /// KG19 loop extras read their own fields here).
    pub raw: serde_json::Value,
}

/// Parse one command. `None` on bad JSON.
pub fn parse_command(json: &str) -> Option<Command> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some(Command {
        name: str_field(&v, "command"),
        note: str_field(&v, "note"),
        allow: bool_field(&v, "allow"),
        decision: v
            .get("decision")
            .and_then(|d| d.as_str())
            .map(str::to_owned),
        at_unix: v.get("at_unix").and_then(|t| t.as_i64()).unwrap_or(0),
        text: str_field(&v, "text"),
        raw: v.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_parses_and_defaults() {
        let b = parse_begin(
            r#"{"mode":"plan","brain_class":"free","window_tokens":8192,"messages":[{"role":"user","content":"hi"}],"tool_families":[{"name":"files","tokens":300}]}"#,
        )
        .unwrap();
        assert_eq!(b.mode, "plan");
        assert_eq!(b.brain_class, "free");
        assert_eq!(b.window_tokens, 8192);
        assert_eq!(b.messages.len(), 1);
        assert_eq!(b.tool_families, vec![("files".to_owned(), 300)]);
        assert!(!b.plan_auto_approved);
        assert!(parse_begin("not json").is_none());
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.mode, "act");
        assert_eq!(b.brain_class, "local");
    }

    #[test]
    fn outcome_parses_tool_calls_and_usage() {
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[{"id":"c1","name":"read","arguments":"{}"}],"finish_reason":"tool_calls","usage":{"prompt":10,"completion":5,"total":15},"duration_ms":42}"#,
        )
        .unwrap();
        assert!(o.ok);
        assert_eq!(o.tool_calls.len(), 1);
        assert_eq!(o.tool_calls[0].id, "c1");
        assert_eq!(o.usage_total, 15);
        assert_eq!(o.finish_reason.as_deref(), Some("tool_calls"));
        assert!(parse_outcome("nope").is_none());
    }

    #[test]
    fn outcome_keeps_split_presence_apart_from_zero() {
        // A reported zero is a fact; an absent key is a
        // different fact. The presence fields keep them
        // apart while the priced counts read both as 0.
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[],"usage":{"prompt":10,"completion":5,"total":15,"cached":0,"reasoning":3},"reasoning_bytes":128,"duration_ms":42}"#,
        )
        .unwrap();
        assert_eq!(o.usage_cached_reported, Some(0));
        assert_eq!(o.usage_cache_write_reported, None);
        assert_eq!(o.usage_reasoning, Some(3));
        assert_eq!(o.reasoning_bytes, 128);
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[],"usage":{"prompt":10,"completion":5,"total":15}}"#,
        )
        .unwrap();
        assert_eq!(o.usage_cached_reported, None);
        assert_eq!(o.usage_cache_write_reported, None);
        assert_eq!(o.usage_reasoning, None);
        assert_eq!(o.reasoning_bytes, 0);
    }

    #[test]
    fn tool_calls_normalize_to_the_wire_shape() {
        // The flat shape our stream plumbing reports is
        // stored in the nested shape doors accept.
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[{"id":"c1","name":"read","arguments":"{\"a\":1}"}],"finish_reason":"tool_calls"}"#,
        )
        .unwrap();
        let raw = &o.tool_calls[0].raw;
        assert_eq!(raw["type"], "function");
        assert_eq!(raw["function"]["name"], "read");
        assert_eq!(raw["function"]["arguments"], "{\"a\":1}");
        // The nested shape parses to the same fields and is
        // stored unchanged in shape.
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[{"id":"c2","type":"function","function":{"name":"write","arguments":"{}"}}],"finish_reason":"tool_calls"}"#,
        )
        .unwrap();
        assert_eq!(o.tool_calls[0].name, "write");
        assert_eq!(o.tool_calls[0].raw["function"]["name"], "write");
        // Object arguments serialize to a string on the wire.
        let o = parse_outcome(
            r#"{"ok":true,"text":"","tool_calls":[{"id":"c3","name":"read","arguments":{"a":1}}],"finish_reason":"tool_calls"}"#,
        )
        .unwrap();
        assert_eq!(o.tool_calls[0].raw["function"]["arguments"], "{\"a\":1}");
    }

    #[test]
    fn compaction_and_command_parse() {
        let c =
            parse_compaction_outcome(r#"{"ok":true,"summary_text":"sum","finish_reason":"stop"}"#)
                .unwrap();
        assert!(c.ok);
        assert_eq!(c.summary_text, "sum");
        assert!(!c.has_tool_calls);
        let c = parse_compaction_outcome(
            r#"{"ok":true,"summary_text":"","finish_reason":"tool_calls","tool_calls":[{"id":"c1","name":"read","arguments":"{}"}]}"#,
        )
        .unwrap();
        assert!(c.has_tool_calls);
        assert_eq!(c.finish_reason.as_deref(), Some("tool_calls"));
        let cmd = parse_command(r#"{"command":"stop","note":"enough"}"#).unwrap();
        assert_eq!(cmd.name, "stop");
        assert_eq!(cmd.note, "enough");
        assert!(!cmd.allow);
    }

    #[test]
    fn begin_parses_provider_and_model_for_the_learning_key() {
        let b = parse_begin(r#"{"provider_id":"stub-door","model":"stub/model-1"}"#).unwrap();
        assert_eq!(b.provider_id, "stub-door");
        assert_eq!(b.model, "stub/model-1");
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.provider_id, "");
        assert_eq!(b.model, "");
    }

    #[test]
    fn begin_parses_thread_memory_ids_and_resume_with_defaults() {
        let b = parse_begin(
            r#"{"thread_id":"t1","memory_ids":[3,5],"resume":{"steps_used":2,"current_step":3,"plan_text":"1. A"}}"#,
        )
        .unwrap();
        assert_eq!(b.thread_id, "t1");
        assert_eq!(b.memory_ids, vec![3, 5]);
        let resume = b.resume.expect("resume parses");
        assert_eq!(resume.steps_used, 2);
        assert_eq!(resume.current_step, 3);
        assert_eq!(resume.plan_text, "1. A");
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.thread_id, "");
        assert!(b.memory_ids.is_empty());
        assert!(b.resume.is_none());
    }

    #[test]
    fn begin_parses_recall_and_playbook_as_content() {
        // The recall and playbook ride the begin call as
        // content, not as token counts the caller states:
        // the session derives the charge from this text.
        let b = parse_begin(
            r#"{"memory_recall":"recall text","playbook":"playbook text","playbook_names":["morning routine"]}"#,
        )
        .unwrap();
        assert_eq!(b.memory_recall, "recall text");
        assert_eq!(b.playbook, "playbook text");
        assert_eq!(b.playbook_names, vec!["morning routine".to_owned()]);
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.memory_recall, "");
        assert_eq!(b.playbook, "");
    }

    #[test]
    fn begin_parses_pins_as_content() {
        // The pins ride the begin call as content, like
        // the recall and the playbook: the session derives
        // the charge from this text.
        let b = parse_begin(r#"{"pins":"always answer in plain words"}"#).unwrap();
        assert_eq!(b.pins, "always answer in plain words");
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.pins, "");
    }

    #[test]
    fn begin_parses_approval_rung_with_zero_default() {
        let b = parse_begin(r#"{"approval_rung":3}"#).unwrap();
        assert_eq!(b.approval_rung, 3);
        let b = parse_begin("{}").unwrap();
        assert_eq!(b.approval_rung, 0);
    }

    #[test]
    fn tool_ask_decision_parses_allow_with_false_default() {
        let cmd = parse_command(r#"{"command":"tool_ask_decision","allow":true}"#).unwrap();
        assert_eq!(cmd.name, "tool_ask_decision");
        assert!(cmd.allow);
        assert_eq!(cmd.decision, None);
        assert_eq!(cmd.at_unix, 0);
        let cmd = parse_command(r#"{"command":"tool_ask_decision"}"#).unwrap();
        assert!(!cmd.allow);
    }

    #[test]
    fn tool_ask_decision_parses_the_decision_word_and_at_unix() {
        let cmd = parse_command(
            r#"{"command":"tool_ask_decision","decision":"always_allow","at_unix":1700000000}"#,
        )
        .unwrap();
        assert_eq!(cmd.decision.as_deref(), Some("always_allow"));
        assert_eq!(cmd.at_unix, 1_700_000_000);
    }
}
