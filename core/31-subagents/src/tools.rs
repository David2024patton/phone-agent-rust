//! The four tools: definitions for the model and the
//! dispatch that runs them. The engine interception the
//! original does in its loop lives here at the registry
//! seam: a `task` call never executes as a plain tool, it
//! spawns a child run whose record is written before the
//! work starts, and the child's final answer comes back
//! as the call's result.
//!
//! Background delegates run on their own threads under a
//! process wide slot count (the config's parallelism),
//! exactly the original's semaphore. Their results are
//! delivered through subagent_status and subagent_wait in
//! this build; the record's delivered flag and the
//! pending list are kept for the parent's delivery pass.

use std::sync::{Arc, Condvar, Mutex, OnceLock};

use serde_json::Value;

use crate::child::{run_child, ChildJob, InnerTools};
use crate::config::SubagentsConfig;
use crate::diag;
use crate::door::ChatDoor;
use crate::model::{choose_model, ModelChoice, ModelResolver};
use crate::runs::{now_ms, ChildRun, ChildStatus, Runs};

/// Everything one run of the tools needs, gathered by the
/// wiring: the config, the shared runs manager, the door,
/// the parent's own registry as the inner tools seam, and
/// the parent identity the child records link to.
pub struct ToolContext {
    /// The family config.
    pub config: SubagentsConfig,
    /// The shared child run records.
    pub runs: Arc<Runs>,
    /// The door serving children, or None when this run
    /// has no door (a local-only run): task calls then
    /// refuse plainly.
    pub door: Option<Arc<dyn ChatDoor>>,
    /// The parent registry, the child's inner tools.
    pub inner: Arc<dyn InnerTools>,
    /// The parent link for child records: the parent
    /// run's thread id.
    pub parent_run_id: String,
    /// The parent run's model id, the default child model.
    pub parent_model: String,
    /// The provider serving the parent run.
    pub parent_provider_id: String,
    /// The U6 catalog resolver over the door, shared so
    /// parallel task calls fetch the catalog once.
    pub resolver: Arc<ModelResolver>,
}

/// One tool call's outcome, the settings tools shape.
#[derive(Debug, Clone, PartialEq)]
pub struct SubagentToolOutcome {
    /// The result text fed back to the model.
    pub text: String,
    /// True when the call failed.
    pub is_error: bool,
    /// The ledger proof word.
    pub proof: String,
    /// The Beacon pulse event name for this call.
    pub event: String,
    /// Plain diag lines, counts and ids only.
    pub diag: Vec<String>,
}

impl SubagentToolOutcome {
    fn ok(text: String, event: &str, diag: Vec<String>) -> Self {
        Self {
            text,
            is_error: false,
            proof: "executed".to_string(),
            event: event.to_string(),
            diag,
        }
    }

    fn error(text: String, event: &str, diag: Vec<String>) -> Self {
        Self {
            text,
            is_error: true,
            proof: "error".to_string(),
            event: event.to_string(),
            diag,
        }
    }

    fn refused(text: String, reason: &str) -> Self {
        Self {
            text,
            is_error: true,
            proof: "refused".to_string(),
            event: diag::EVENT_REFUSED.to_string(),
            diag: vec![diag::refused_note(reason)],
        }
    }
}

/// The tool definitions offered to the model, filtered by
/// the master switch and the per-tool toggles. The `task`
/// description is the original's, in plain words.
pub fn tool_definitions(config: &SubagentsConfig) -> Value {
    if !config.master_enabled {
        return Value::Array(Vec::new());
    }
    let mut defs = Vec::new();
    if config.enabled("task") {
        defs.push(serde_json::json!({
            "type": "function",
            "function": {
                "name": "task",
                "description": "Run a subagent with its own context. By default it explores read-only; when subagent action tools are enabled in Settings, a foreground delegate can also use action tools under the parent run's own tool classes. Use it for delegated work whose raw output would bloat this conversation: you get back only the subagent's final, self-contained answer. Give each delegate a short, recognizable name with `name` and a clear task in `prompt`. Set `background: true` to continue the main conversation immediately; the result returns a task_id. Background delegates explore read-only and need Allow background delegation in Settings. Use subagent_status to check real activity, subagent_wait when you need an answer, and subagent_stop to cancel one delegate. Need several independent explorations? Issue ALL task calls in ONE message: they run concurrently. A model chosen in Sub-Agent settings is used for every subagent. Otherwise, pass `model` to run the task on a cheaper or faster catalog model than this conversation uses. The subagent cannot ask you questions or spawn further subagents.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "prompt": { "type": "string", "description": "The research question and everything the subagent needs to know; it does NOT share this conversation's context." },
                        "name": { "type": "string", "description": "Short name for this subagent, such as Build checker or UI reviewer." },
                        "title": { "type": "string", "description": "Short label shown on the subagent's progress, e.g. 'Find config sources'." },
                        "background": { "type": "boolean", "description": "Run independently and return a task_id immediately (default false). Requires Allow background delegation in Settings. Background agents use read-only tools." },
                        "model": { "type": "string", "description": "Optional model id from this provider's catalog to run the subagent on (defaults to this conversation's model). A model chosen in Sub-Agent settings takes precedence. Unknown ids are rejected with the list of valid ids." },
                        "agent": { "type": "string", "description": "Optional named agent profile. Accepted for shape parity with the original; profiles do not change this build's child tool set, which always comes from the parent run." }
                    },
                    "required": ["prompt"]
                }
            }
        }));
    }
    if config.enabled("subagent_status") {
        defs.push(serde_json::json!({
            "type": "function",
            "function": {
                "name": "subagent_status",
                "description": "Check this run's subagents: names, task IDs, real status, latest activity and completed answers. Omit task_id to list all.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task_id": { "type": "string", "description": "The task_id returned by task, from this run." }
                    }
                }
            }
        }));
    }
    if config.enabled("subagent_wait") {
        defs.push(serde_json::json!({
            "type": "function",
            "function": {
                "name": "subagent_wait",
                "description": "Wait up to the given seconds for a subagent when its answer is needed. Returns its actual status and answer if finished. Do other independent work before waiting.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task_id": { "type": "string", "description": "The task_id returned by task, from this run." },
                        "timeout_seconds": { "type": "integer", "description": "How long this wait call waits before answering with the current state. Caps the wait call only; the subagent itself has no time limit." }
                    },
                    "required": ["task_id"]
                }
            }
        }));
    }
    if config.enabled("subagent_stop") {
        defs.push(serde_json::json!({
            "type": "function",
            "function": {
                "name": "subagent_stop",
                "description": "Stop one subagent in this run without stopping the main agent or other subagents.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task_id": { "type": "string", "description": "The task_id returned by task, from this run." }
                    },
                    "required": ["task_id"]
                }
            }
        }));
    }
    Value::Array(defs)
}

/// Run one subagent tool call.
pub fn run_tool(name: &str, args: &Value, ctx: &ToolContext) -> SubagentToolOutcome {
    if !ctx.config.master_enabled {
        return SubagentToolOutcome::refused(
            format!("The tool {name} did not run: subagents are turned off in Settings."),
            "the master switch is off",
        );
    }
    if !ctx.config.enabled(name) {
        return SubagentToolOutcome::refused(
            format!("The tool {name} did not run: it is switched off in Settings."),
            "the tool toggle is off",
        );
    }
    match name {
        "task" => run_task(args, ctx),
        "subagent_status" => run_status(args, ctx),
        "subagent_wait" => run_wait(args, ctx),
        "subagent_stop" => run_stop(args, ctx),
        _ => SubagentToolOutcome::error(
            format!("The tool {name} is not a subagent tool."),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("unknown tool name")],
        ),
    }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn run_task(args: &Value, ctx: &ToolContext) -> SubagentToolOutcome {
    let Some(prompt) = arg_str(args, "prompt").filter(|s| !s.trim().is_empty()) else {
        return SubagentToolOutcome::error(
            "task requires a prompt.".to_string(),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("the call named no prompt")],
        );
    };
    let background = args
        .get("background")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if background && !ctx.config.background_allowed {
        return SubagentToolOutcome::error(
            "Background delegation is disabled. The user can enable Allow background delegation in Sub-Agent settings. Use a foreground task instead.".to_string(),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("background delegation is off")],
        );
    }
    let Some(door) = ctx.door.clone() else {
        return SubagentToolOutcome::error(
            "task could not run: this run has no provider door for a subagent (a local-only run). Answer the task yourself.".to_string(),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("no door for the child")],
        );
    };
    // U6: the configured override wins; a task model is
    // resolved against the door's catalog; otherwise the
    // parent model carries over.
    let model = match choose_model(
        &ctx.config.model_override,
        arg_str(args, "model"),
        &ctx.parent_model,
        ctx.config.catalog_list_cap as usize,
        || ctx.resolver.catalog(),
    ) {
        ModelChoice::Model(model) => model,
        ModelChoice::Refuse(text) => {
            return SubagentToolOutcome::error(
                text,
                diag::EVENT_REFUSED,
                vec![diag::refused_note("the task model did not resolve")],
            );
        }
    };
    let provider_id = if ctx.config.model_override_provider_id.trim().is_empty() {
        ctx.parent_provider_id.clone()
    } else {
        ctx.config.model_override_provider_id.trim().to_string()
    };
    let name_limit = ctx.config.name_max_chars as usize;
    let raw_name = arg_str(args, "name")
        .or_else(|| arg_str(args, "title"))
        .unwrap_or("Subagent");
    let name: String = raw_name.chars().take(name_limit).collect();
    let now = now_ms();
    let id = ctx.runs.next_id(now);
    let record = ChildRun {
        id: id.clone(),
        parent_run_id: ctx.parent_run_id.clone(),
        name: name.clone(),
        prompt: prompt.to_string(),
        model: model.clone(),
        provider_id,
        background,
        status: ChildStatus::Queued,
        created_at_ms: now,
        started_at_ms: None,
        finished_at_ms: None,
        steps: Vec::new(),
        preview: String::new(),
        output: String::new(),
        delivered: false,
    };
    if let Err(error) = ctx.runs.register(record) {
        return SubagentToolOutcome::error(
            error,
            diag::EVENT_REFUSED,
            vec![diag::refused_note("the child record could not be written")],
        );
    }
    let action_tools = !background && ctx.config.action_tools_allowed;
    if background {
        spawn_background(
            ctx,
            door,
            id.clone(),
            prompt.to_string(),
            model,
            action_tools,
        );
        return SubagentToolOutcome::ok(
            format!(
                "Background subagent '{name}' started with task_id {id}. Continue independent work or the conversation. Use subagent_status to check activity, subagent_wait when you need its result, or subagent_stop to cancel it. Background tasks are read-only."
            ),
            diag::EVENT_TASK_BACKGROUND,
            vec![diag::background_note(&id)],
        );
    }
    let outcome = execute_child(ctx, &door, &id, prompt, &model, action_tools);
    let status_word = if outcome.stopped {
        ChildStatus::Stopped.word()
    } else if outcome.is_error {
        ChildStatus::Failed.word()
    } else {
        ChildStatus::Completed.word()
    };
    let note = diag::task_note(&id, status_word);
    if outcome.is_error {
        SubagentToolOutcome::error(outcome.text, diag::EVENT_TASK, vec![note])
    } else {
        SubagentToolOutcome::ok(outcome.text, diag::EVENT_TASK, vec![note])
    }
}

/// Run one child against its record: marks it running,
/// streams step lines into the record, and finishes the
/// record with the outcome.
fn execute_child(
    ctx: &ToolContext,
    door: &Arc<dyn ChatDoor>,
    id: &str,
    prompt: &str,
    model: &str,
    action_tools: bool,
) -> crate::child::ChildOutcome {
    let runs = ctx.runs.clone();
    let parent = ctx.parent_run_id.clone();
    runs.mark_running(&parent, id, now_ms());
    let stop = runs.stop_flag(id);
    let step_runs = runs.clone();
    let step_parent = parent.clone();
    let step_id = id.to_string();
    let on_step = move |line: &str| {
        step_runs.record_step(&step_parent, &step_id, line);
    };
    let outcome = run_child(
        door.as_ref(),
        ctx.inner.as_ref(),
        &ctx.config,
        &ChildJob {
            prompt,
            model,
            action_tools,
            stop,
            on_step: &on_step,
        },
    );
    let forced = if outcome.stopped {
        Some(ChildStatus::Stopped)
    } else {
        None
    };
    runs.finish(
        &parent,
        id,
        &outcome.text,
        outcome.is_error,
        forced,
        now_ms(),
    );
    outcome
}

/// The process wide background slot count: a mutex plus
/// condvar semaphore sized by the first config that asks
/// (the config value is a named setting; every run in a
/// process reads the same settings).
struct Slots {
    state: Mutex<usize>,
    freed: Condvar,
    limit: usize,
}

static SLOTS: OnceLock<Slots> = OnceLock::new();

fn slots(limit: usize) -> &'static Slots {
    SLOTS.get_or_init(|| Slots {
        state: Mutex::new(0),
        freed: Condvar::new(),
        limit: limit.max(1),
    })
}

fn acquire_slot(limit: usize) {
    let slots = slots(limit);
    let mut used = slots.state.lock().unwrap_or_else(|e| e.into_inner());
    while *used >= slots.limit {
        used = slots.freed.wait(used).unwrap_or_else(|e| e.into_inner());
    }
    *used += 1;
}

fn release_slot() {
    let slots = slots(1);
    let mut used = slots.state.lock().unwrap_or_else(|e| e.into_inner());
    *used = used.saturating_sub(1);
    slots.freed.notify_one();
}

fn spawn_background(
    ctx: &ToolContext,
    door: Arc<dyn ChatDoor>,
    id: String,
    prompt: String,
    model: String,
    action_tools: bool,
) {
    let runs = ctx.runs.clone();
    let parent = ctx.parent_run_id.clone();
    let inner = ctx.inner.clone();
    let config = ctx.config.clone();
    let limit = config.background_parallelism.max(1) as usize;
    std::thread::spawn(move || {
        acquire_slot(limit);
        let step_runs = runs.clone();
        let step_parent = parent.clone();
        let step_id = id.clone();
        let on_step = move |line: &str| {
            step_runs.record_step(&step_parent, &step_id, line);
        };
        runs.mark_running(&parent, &id, now_ms());
        let stop = runs.stop_flag(&id);
        let outcome = run_child(
            door.as_ref(),
            inner.as_ref(),
            &config,
            &ChildJob {
                prompt: &prompt,
                model: &model,
                action_tools,
                stop,
                on_step: &on_step,
            },
        );
        let forced = if outcome.stopped {
            Some(ChildStatus::Stopped)
        } else {
            None
        };
        runs.finish(
            &parent,
            &id,
            &outcome.text,
            outcome.is_error,
            forced,
            now_ms(),
        );
        release_slot();
    });
}

fn run_status(args: &Value, ctx: &ToolContext) -> SubagentToolOutcome {
    let id = arg_str(args, "task_id");
    let list = ctx.runs.list(&ctx.parent_run_id);
    if let Some(wanted) = id {
        return match list.iter().find(|r| r.id == wanted) {
            Some(run) => SubagentToolOutcome::ok(
                run.report(&ctx.config),
                diag::EVENT_STATUS,
                vec![diag::status_note(1)],
            ),
            None => SubagentToolOutcome::error(
                "No subagent with that task_id in this run.".to_string(),
                diag::EVENT_STATUS,
                vec![diag::status_note(0)],
            ),
        };
    }
    let cap = ctx.config.status_list_cap as usize;
    let shown: Vec<String> = list
        .iter()
        .rev()
        .take(cap)
        .map(|r| r.report(&ctx.config))
        .collect();
    let count = shown.len();
    let text = if shown.is_empty() {
        "No subagents in this run.".to_string()
    } else {
        shown.join("\n\n")
    };
    SubagentToolOutcome::ok(text, diag::EVENT_STATUS, vec![diag::status_note(count)])
}

fn run_wait(args: &Value, ctx: &ToolContext) -> SubagentToolOutcome {
    let Some(id) = arg_str(args, "task_id") else {
        return SubagentToolOutcome::error(
            "task_id is required.".to_string(),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("the wait call named no task_id")],
        );
    };
    if ctx.runs.get(&ctx.parent_run_id, id).is_none() {
        return SubagentToolOutcome::error(
            "No subagent with that task_id in this run.".to_string(),
            diag::EVENT_WAIT,
            vec![diag::wait_note("missing")],
        );
    }
    let max = ctx.config.wait_max_seconds;
    let seconds = args
        .get("timeout_seconds")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(ctx.config.wait_default_seconds);
    if seconds < 1 || seconds > max {
        return SubagentToolOutcome::error(
            format!("timeout_seconds must be between 1 and {max}."),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("the wait seconds were out of range")],
        );
    }
    // Poll the record until the child finishes or this
    // wait call's own budget runs out. The budget caps
    // the call, never the child.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds as u64);
    loop {
        let run = ctx.runs.get(&ctx.parent_run_id, id);
        match run {
            Some(run) if !run.status.active() => {
                return SubagentToolOutcome::ok(
                    run.report(&ctx.config),
                    diag::EVENT_WAIT,
                    vec![diag::wait_note(run.status.word())],
                );
            }
            Some(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Some(run) => {
                return SubagentToolOutcome::ok(
                    run.report(&ctx.config),
                    diag::EVENT_WAIT,
                    vec![diag::wait_note(run.status.word())],
                );
            }
            None => {
                return SubagentToolOutcome::error(
                    "No subagent with that task_id in this run.".to_string(),
                    diag::EVENT_WAIT,
                    vec![diag::wait_note("missing")],
                );
            }
        }
    }
}

fn run_stop(args: &Value, ctx: &ToolContext) -> SubagentToolOutcome {
    let Some(id) = arg_str(args, "task_id") else {
        return SubagentToolOutcome::error(
            "task_id is required.".to_string(),
            diag::EVENT_REFUSED,
            vec![diag::refused_note("the stop call named no task_id")],
        );
    };
    let run = ctx.runs.get(&ctx.parent_run_id, id);
    if run.is_none() {
        return SubagentToolOutcome::error(
            "No subagent with that task_id in this run.".to_string(),
            diag::EVENT_STOP,
            vec![diag::refused_note("no such delegate in this run")],
        );
    }
    let run = run.unwrap();
    if !run.status.active() {
        return SubagentToolOutcome::ok(
            run.report(&ctx.config),
            diag::EVENT_STOP,
            vec![diag::stop_note(id)],
        );
    }
    ctx.runs.request_stop(&ctx.parent_run_id, id);
    // A queued background delegate has no loop reading its
    // flag yet; the spawn thread checks the flag before
    // its first door call through the loop's own check,
    // so the stop lands as soon as it starts. A record
    // still queued here is finished as stopped at once
    // when no job holds it: the loop's finish would race,
    // so only mark when the record is still queued and
    // the flag is set; the runner's finish overwrites
    // with the same stopped word.
    SubagentToolOutcome::ok(
        format!(
            "Stop requested for {}. Check subagent_status for the final state.",
            run.name
        ),
        diag::EVENT_STOP,
        vec![diag::stop_note(id)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::{DoorCall, DoorReply};
    use crate::runs::MemoryStore;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeDoor {
        replies: Mutex<Vec<DoorReply>>,
    }

    impl ChatDoor for FakeDoor {
        fn complete(
            &self,
            _model: &str,
            _messages: &[Value],
            _tools: &[Value],
        ) -> Result<DoorReply, String> {
            let mut replies = self.replies.lock().unwrap();
            if replies.is_empty() {
                Err("door script exhausted".to_string())
            } else {
                Ok(replies.remove(0))
            }
        }

        fn catalog(&self) -> Result<Vec<String>, String> {
            Ok(vec!["m1".to_string(), "vendor/model-b".to_string()])
        }
    }

    struct FakeInner {
        calls: AtomicUsize,
    }

    impl InnerTools for FakeInner {
        fn schemas(&self) -> Vec<Value> {
            vec![serde_json::json!({
                "type": "function",
                "function": { "name": "read_file", "parameters": { "type": "object" } }
            })]
        }

        fn class_of(&self, name: &str) -> Option<String> {
            if name == "read_file" {
                Some("read_only".to_string())
            } else {
                None
            }
        }

        fn call(&self, _name: &str, _arguments: &Value) -> (String, bool) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            ("contents".to_string(), false)
        }
    }

    fn ctx_with(door: Option<Arc<dyn ChatDoor>>, config: SubagentsConfig) -> ToolContext {
        let runs = Arc::new(Runs::new(
            Box::new(MemoryStore::default()),
            config.clone(),
            1_000,
        ));
        let door_for_resolver = door.clone();
        ToolContext {
            config,
            runs,
            door,
            inner: Arc::new(FakeInner {
                calls: AtomicUsize::new(0),
            }),
            parent_run_id: "thread-9".to_string(),
            parent_model: "m1".to_string(),
            parent_provider_id: "p1".to_string(),
            resolver: Arc::new(ModelResolver::new(move || match &door_for_resolver {
                Some(door) => door.catalog(),
                None => Err("no door".to_string()),
            })),
        }
    }

    fn answer_door() -> Arc<dyn ChatDoor> {
        Arc::new(FakeDoor {
            replies: Mutex::new(vec![DoorReply {
                text: "child answer".to_string(),
                calls: Vec::new(),
            }]),
        })
    }

    #[test]
    fn definitions_respect_the_master_switch() {
        let mut config = SubagentsConfig::default();
        assert_eq!(tool_definitions(&config).as_array().unwrap().len(), 4);
        config.master_enabled = false;
        assert_eq!(tool_definitions(&config).as_array().unwrap().len(), 0);
    }

    #[test]
    fn foreground_task_returns_the_child_answer_and_links_the_record() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool(
            "task",
            &serde_json::json!({ "prompt": "check it", "name": "Checker" }),
            &ctx,
        );
        assert!(!outcome.is_error);
        assert_eq!(outcome.text, "child answer");
        let records = ctx.runs.list("thread-9");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].parent_run_id, "thread-9");
        assert_eq!(records[0].status, ChildStatus::Completed);
        assert_eq!(records[0].output, "child answer");
        assert_eq!(records[0].name, "Checker");
    }

    #[test]
    fn task_without_a_prompt_is_refused() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool("task", &serde_json::json!({}), &ctx);
        assert!(outcome.is_error);
        assert!(outcome.text.contains("task requires a prompt"));
        assert!(ctx.runs.list("thread-9").is_empty());
    }

    #[test]
    fn task_without_a_door_refuses_plainly() {
        let ctx = ctx_with(None, SubagentsConfig::default());
        let outcome = run_tool("task", &serde_json::json!({ "prompt": "check it" }), &ctx);
        assert!(outcome.is_error);
        assert!(outcome.text.contains("no provider door"));
    }

    #[test]
    fn background_task_needs_the_switch_and_returns_a_task_id() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool(
            "task",
            &serde_json::json!({ "prompt": "check it", "background": true }),
            &ctx,
        );
        assert!(outcome.is_error);
        assert!(outcome.text.contains("Background delegation is disabled"));

        let mut config = SubagentsConfig::default();
        config.background_allowed = true;
        let ctx = ctx_with(Some(answer_door()), config);
        let outcome = run_tool(
            "task",
            &serde_json::json!({ "prompt": "check it", "background": true }),
            &ctx,
        );
        assert!(!outcome.is_error);
        assert!(outcome.text.contains("task_id sub-"));
        // The background thread finishes the record; wait
        // for it through the wait tool itself.
        let id = ctx.runs.list("thread-9")[0].id.clone();
        let waited = run_tool(
            "subagent_wait",
            &serde_json::json!({ "task_id": id, "timeout_seconds": 10 }),
            &ctx,
        );
        assert!(!waited.is_error);
        assert!(waited.text.contains("completed"));
        assert!(waited.text.contains("child answer"));
    }

    #[test]
    fn status_and_stop_are_scoped_to_the_parent() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool(
            "subagent_status",
            &serde_json::json!({ "task_id": "sub-nope" }),
            &ctx,
        );
        assert!(outcome.is_error);
        let outcome = run_tool("subagent_status", &serde_json::json!({}), &ctx);
        assert!(!outcome.is_error);
        assert_eq!(outcome.text, "No subagents in this run.");
        let outcome = run_tool(
            "subagent_stop",
            &serde_json::json!({ "task_id": "sub-nope" }),
            &ctx,
        );
        assert!(outcome.is_error);
    }

    #[test]
    fn wait_validates_its_seconds() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        run_tool("task", &serde_json::json!({ "prompt": "check it" }), &ctx);
        let id = ctx.runs.list("thread-9")[0].id.clone();
        let outcome = run_tool(
            "subagent_wait",
            &serde_json::json!({ "task_id": id, "timeout_seconds": 99 }),
            &ctx,
        );
        assert!(outcome.is_error);
        assert!(outcome.text.contains("between 1 and 30"));
    }

    #[test]
    fn unknown_task_model_refuses_with_the_catalog() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool(
            "task",
            &serde_json::json!({ "prompt": "check it", "model": "nope" }),
            &ctx,
        );
        assert!(outcome.is_error);
        assert!(outcome.text.contains("Unknown task model 'nope'"));
        assert!(ctx.runs.list("thread-9").is_empty());
    }

    #[test]
    fn task_model_suffix_resolves_and_is_recorded() {
        let ctx = ctx_with(Some(answer_door()), SubagentsConfig::default());
        let outcome = run_tool(
            "task",
            &serde_json::json!({ "prompt": "check it", "model": "model-b" }),
            &ctx,
        );
        assert!(!outcome.is_error);
        assert_eq!(ctx.runs.list("thread-9")[0].model, "vendor/model-b");
    }

    #[test]
    fn child_tool_calls_flow_through_the_parent_registry() {
        let door: Arc<dyn ChatDoor> = Arc::new(FakeDoor {
            replies: Mutex::new(vec![
                DoorReply {
                    text: String::new(),
                    calls: vec![DoorCall {
                        id: "c1".to_string(),
                        name: "read_file".to_string(),
                        arguments: serde_json::json!({ "path": "a.txt" }),
                    }],
                },
                DoorReply {
                    text: "read it".to_string(),
                    calls: Vec::new(),
                },
            ]),
        });
        let ctx = ctx_with(Some(door), SubagentsConfig::default());
        let outcome = run_tool("task", &serde_json::json!({ "prompt": "read a.txt" }), &ctx);
        assert!(!outcome.is_error);
        assert_eq!(outcome.text, "read it");
        let record = &ctx.runs.list("thread-9")[0];
        assert_eq!(record.steps, vec!["tool: read_file".to_string()]);
    }
}
