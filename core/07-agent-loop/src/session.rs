//! One agent run: the session the shell drives with
//! `begin`, `report`, `report_compaction`, and `command`
//! JSON calls, exactly the RouterSession pattern. The
//! session is a transport-free decision core: it never
//! calls a model or a tool itself. It assembles the
//! context under the caps, names the next action, sorts
//! every outcome, and writes a trail line in plain words
//! for everything it does. All limits come from
//! `pa_config::Settings`; nothing here carries a literal
//! threshold of its own.
//!
//! Tool events and approval words: every tool event
//! carries the rung in force ("rung", a u32), the call's
//! class ("class", the wire word, or null when the
//! registry does not classify the tool), and one fixed
//! "approval" word saying how the call was let through
//! or stopped:
//!
//! - "not_asked": the call ran without an ask (the rung
//!   let it run, the interim fallback let it run, or, in
//!   the no-schemas no-tools case only, the tool is
//!   unclassified and the registry lookup answers that
//!   no tools are connected).
//! - "allowed_once": the user answered allow once at a
//!   parked ask and the call ran.
//! - "always_allow": the user answered always allow at a
//!   parked ask, the call ran, and a standing answer was
//!   saved (it rides the action JSON as "standing_update").
//! - "standing_answer": a saved standing answer decided
//!   this call, either way: with proof "executed" it let
//!   the call run, with proof "denied" it stopped it.
//! - "auto_continued": a parked ask expired unanswered
//!   and the call ran under auto-continue.
//! - "denied_once": the user answered deny once at a
//!   parked ask; proof "denied".
//! - "always_deny": the user answered always deny at a
//!   parked ask and a standing answer was saved; proof
//!   "denied".
//! - "expired_unanswered": a parked ask expired with no
//!   answer and no auto-continue, so the call did not
//!   run; proof "denied".
//! - "blocked": the call was stopped before it could
//!   run by a rule, not by a user answer: the BLOCKED
//!   floor and the category tier (proof "refused"), a
//!   validation refusal (proof "refused"), or a Jarvis
//!   cap (proof "refused").
//!
//! The proof word and the approval word are a pair: the
//! proof says how far the call got, the approval word
//! says who or what decided.

use pa_approvals::{Decision, StandingAnswer, StandingAnswers, TierBook};
use pa_config::Settings;
use serde_json::Value;

use crate::announce::{text_announced_unoffered, unoffered_line};
use crate::assembly::{assemble, AssemblyInput};
use crate::budget::TaskBudget;
use crate::classify::{classify, Classification, ClassifyInput, FailureClass, NextMove};
use crate::compact::{
    fallback_trim, judge_summary, needs_compaction, needs_compaction_scaled, split_for_summary,
    summary_message, summary_request_messages, CompactionLimits, CompactionPlan, CompactionStep,
    SummaryJudge,
};
use crate::estimate::estimate_tokens;
use crate::goal::{self, GoalState};
use crate::grouping::{group_consecutive, groups_json};
use crate::hygiene;
use crate::nudges::{
    answer_has_image, has_image_candidate, hidden_research_note, research_read_nudge,
    wrap_hidden_notes, NudgeCounters, ANSWER_NUDGE, HIDDEN_IMAGE_REMINDER, IMAGE_NUDGE,
    IMAGE_SOURCE_TOOLS,
};
use crate::overflow::diag as overflow_diag;
use crate::overflow::{reported_tokens, ContextBudget};
use crate::plan::{Plan, Proof};
use crate::policy::{decide_call, PolicyOutcome};
use crate::registry::{EmptyRegistry, ToolClass, ToolRegistry};
use crate::side_question::{self, SideThread};
use crate::state::RunState;
use crate::steering::{self, SteeringMode, SteeringQueue};
use crate::subagent::SubagentBook;
use crate::validate::validate_call;
use crate::wire::{
    parse_begin, parse_command, parse_compaction_outcome, parse_outcome, Outcome, ToolCall,
};

/// The trailing system message appended to the sent
/// messages in the planning phase only. The stored
/// messages never gain it.
pub const PLANNING_INSTRUCTION: &str = "Write a plan for this job as a short numbered list of steps, one step per line. Do not act yet: no tool calls and no final answer in this reply, only the plan.";

/// The trailing hidden system note appended to the sent
/// messages when a step is retried after an empty answer.
/// The user never sees it; the stored messages never gain
/// it; the trail logs it.
pub const EMPTY_REPLY_NUDGE: &str = "Your last reply was empty. Answer the question directly this time, in plain words, with what you already know.";

/// What phase the run is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Planning,
    Executing,
}

impl Phase {
    fn as_str(&self) -> &'static str {
        match self {
            Phase::Planning => "planning",
            Phase::Executing => "executing",
        }
    }
}

/// The next action, kept unbuilt when it must wait (for a
/// compaction to finish, or for a pause to lift) so a
/// call_model is rendered from the stored messages as
/// they stand when it is finally emitted.
#[derive(Debug, Clone)]
enum NextAction {
    /// Call the model for one step; `note` is an optional
    /// trailing hidden system message for that call only.
    CallModel { step: u32, note: Option<String> },
    /// A fully built action object (finished, failed,
    /// await_plan_approval, reroute, compact, state lines).
    Static(Value),
}

/// The tool message a denied call gets: the user said
/// no, so it did not run, said plainly for the model.
pub const TOOL_DENIED_TEXT: &str = "The user said no to this call, so it did not run.";

/// The tool message a call gets when its approval ask
/// expired with no answer and no auto-continue: the ask
/// timed out, so it did not run, said plainly.
pub const TOOL_ASK_EXPIRED_TEXT: &str =
    "The approval ask expired unanswered, so this call did not run.";

/// What a parked approval ask remembers while it waits:
/// the context the decision command needs when the
/// answer lands (the rung in force, whether a standing
/// answer was offered, whether the ask may proceed on
/// its own when it expires, and the scope a standing
/// answer would be created for).
#[derive(Debug, Clone)]
struct ParkedAsk {
    rung: u32,
    standing_offered: bool,
    may_auto_continue: bool,
    app_package: Option<String>,
    payload_hash: String,
    recipient: String,
}

/// An action held by a pause, with the state the run lands
/// in when it is finally emitted and the pulses it earned.
#[derive(Debug, Clone)]
struct HeldAction {
    next: Option<NextAction>,
    state_after: RunState,
    pulses: Vec<String>,
}

/// The agent loop's state for one run. Opaque on purpose:
/// the shell holds it between calls and reads only action
/// JSON.
pub struct AgentSession {
    settings: Settings,
    state: RunState,
    phase: Phase,
    brain_class: String,
    window_tokens: u64,
    messages: Vec<Value>,
    last_assembly: Option<Value>,
    plan: Option<Plan>,
    plan_text: String,
    plan_auto_approved: bool,
    plan_message_added: bool,
    current_step: u32,
    steps_used: u32,
    spent_tokens: u64,
    last_sent_estimate: u64,
    tool_names: Vec<String>,
    last_call_key: String,
    last_call_count: u32,
    step_in_flight: bool,
    rerouted_current_step: bool,
    /// The run's context budget (NG13): the window the
    /// run currently budgets against plus the overflow
    /// recovery state. The recovery cap is per run, not
    /// per step, and the budget's limit only ever moves
    /// down, when a door names a smaller window.
    budget: ContextBudget,
    /// The overflow learning key for this run,
    /// "providerId|model" from the begin call, or ""
    /// when the begin named no provider or model (then
    /// recoveries still compact and retry, but nothing
    /// is persisted under a key).
    overflow_key: String,
    /// The overflow notice waiting to ride the compact
    /// action that starts the recovery's compaction:
    /// the original emits the notice at that same point,
    /// inside compact(), after persisting the learned
    /// limit.
    pending_overflow_notice: Option<String>,
    /// The learned limit waiting to ride that same
    /// compact action as "learned_context_limit", so
    /// app-core persists it into the settings store
    /// before the compaction runs.
    pending_learned_update: Option<(String, u64)>,
    bad_output_retried_current_step: bool,
    /// NG14: retries already spent on the current step.
    step_retries_used: u32,
    /// NG14: the retry announcement riding the next
    /// call_model payload for the current step: (attempt,
    /// delay_ms, reason, free_rate). The shell sleeps the
    /// delay (a wait, never a deadline) and writes the
    /// retry into the run record.
    pending_retry: Option<(u32, u64, String, bool)>,
    /// NG14: step retries allowed for this run (off for
    /// local-model runs and router-managed fallback runs).
    allow_step_retries: bool,
    /// NG14: the run's door is self-hosted, so a stall
    /// failure is final.
    self_hosted: bool,
    /// NG14: transient retries already spent on the
    /// in-flight compaction call.
    compaction_retries_used: u32,
    /// NG14: the retry delay riding the next compact
    /// action, with its announcement fields: (attempt,
    /// delay_ms, reason).
    pending_compaction_retry: Option<(u32, u64, String)>,
    pending_pause: bool,
    held: Option<HeldAction>,
    compaction_attempt: u32,
    compaction_pending: Option<NextAction>,
    compaction_note: Option<String>,
    /// The chunked compaction in flight (NG16): the plan
    /// holding the fold set's chunks and, as they land,
    /// the part summaries and merge rounds. One plan is
    /// one compaction, however many part calls it takes:
    /// the livelock guard below judges it once, when the
    /// plan's single summary lands.
    compaction_plan: Option<CompactionPlan>,
    /// The bounded sizes the in-flight plan was built
    /// with, kept for the log line and the action's
    /// max_tokens.
    compaction_limits: Option<CompactionLimits>,
    /// Compactions in a row that landed with no progress
    /// between them (run survival: the livelock guard).
    /// Unlike `compaction_attempt`, this count survives a
    /// landed compaction; it resets only when progress
    /// lands, and it rides the checkpoint so a resume
    /// continues the count instead of restarting it.
    compaction_no_progress_count: u32,
    /// The tool-event index the last landed compaction's
    /// progress evaluation scanned up to: events at or
    /// after this mark are the span the next landed
    /// compaction judges.
    progress_eval_mark: usize,
    /// Fingerprints (name, arguments, result) of every
    /// executed tool event seen in this run, kept across
    /// compactions: a new executed event whose fingerprint
    /// is already here is a re-read, not progress.
    seen_tool_fingerprints: std::collections::HashSet<String>,
    trail: Vec<String>,
    pulses: Vec<String>,
    tool_events: Vec<Value>,
    /// How many tool events earlier outputs already
    /// carried. The events themselves stay in
    /// `tool_events` for the whole run, because that
    /// ledger is the source the Jarvis caps count from;
    /// each output carries only the events past this mark.
    tool_events_sent: usize,
    /// One record per reported step (0.36.144): the step's
    /// number, its outcome, whether it thought, its model
    /// call duration, and the usage the door reported for
    /// it (splits included, each present only when the
    /// door reported it). The run surface renders its
    /// per-step rows, its segmented bar, and its failure
    /// marks from these; they ride the actions as a delta
    /// and the checkpoint whole, exactly like the tool
    /// events.
    step_records: Vec<Value>,
    /// How many step records earlier outputs already
    /// carried.
    step_records_sent: usize,
    registry: Box<dyn ToolRegistry + Send>,
    /// The app tier book the approvals policy reads. The
    /// default is a bundled-only book (floor, category,
    /// and known lists, no overrides); the shell installs
    /// the owner's book with `set_approvals`.
    tier_book: TierBook,
    /// The standing answers the approvals policy reads
    /// and the decision command adds to. Empty until the
    /// shell installs the owner's set with
    /// `set_approvals` or an "always" answer lands.
    standing_answers: StandingAnswers,
    /// The parked ask's remembered context, beside
    /// `pending_tool_calls` and `pending_head_arguments`.
    pending_ask: Option<ParkedAsk>,
    /// The clock input for the approvals policy: the
    /// `at_unix` of the most recent decision command, 0
    /// until one lands. The loop never reads a clock.
    decision_clock: i64,
    /// A counter for standing-answer ids minted by this
    /// session, paired with the decision's `at_unix`.
    standing_counter: u64,
    /// A standing answer minted by a decision, waiting to
    /// ride the next action JSON as "standing_update" so
    /// app-core can persist it.
    standing_update: Option<Value>,
    /// The approval rung named at begin, handed to the
    /// ask policy for every call.
    approval_rung: u32,
    /// The tool calls parked at an ask: the call that
    /// asked first, then the not-yet-processed calls from
    /// the same outcome, in order. Empty when no ask is
    /// waiting.
    pending_tool_calls: Vec<ToolCall>,
    /// The parked head call's validated arguments, so an
    /// allow runs it exactly as it was checked.
    pending_head_arguments: Option<Value>,
    /// A circle noticed while resolving calls in the
    /// current batch, acted on when the batch drains.
    tool_circled: Option<(String, u32)>,
    /// KG16: the last step-level tool error fed back to
    /// the model (its code plus cause text) and how many
    /// times in a row that same error has been fed back.
    /// The repeat guard beside agent_tool_error_feedback_limit.
    tool_error_feedback_key: String,
    tool_error_feedback_count: u32,
    /// The chat thread this run belongs to, from the
    /// begin call's "thread_id" (Phase 9). Empty means
    /// no thread, so no session checkpoint is emitted.
    thread_id: String,
    /// The task-level budget for this run (NG15): the
    /// per-task limits from the begin call, seeded with
    /// the spent totals a resume carries. One budget for
    /// the whole task, checked at the loop head, before a
    /// tool batch, and inside compaction.
    task_budget: TaskBudget,
    /// Per-request usage rows (0.36.145): one row per
    /// model request this run made that reported a
    /// usage split, seeded from the resume's rows so a
    /// resumed run's cache surface stays whole. They
    /// ride every action and the checkpoint, and the
    /// shell stores them on the run record.
    usage_rows: Vec<crate::usage_rows::UsageRow>,
    /// NG18: true when this run is a Chat turn, from
    /// the begin call's "chat_turn". The hidden notes
    /// and the research and image nudges apply to Chat
    /// turns only.
    chat_turn: bool,
    /// NG18: the turn's search depth word from the
    /// begin call; empty falls back to the global
    /// chat_search_depth setting.
    search_depth: String,
    /// NG18: the chat's resolved image frequency word
    /// from the begin call; empty falls back to the
    /// global chat_image_frequency setting.
    image_frequency: String,
    /// NG18: the per-turn nudge counters (answer,
    /// research, image, image reminders). A run is one
    /// turn, so the counters reset with the run, the
    /// way the original's reset each turn.
    nudge_counters: NudgeCounters,
    /// NG18: true once any tool result this turn has
    /// carried an image candidate.
    turn_found_image: bool,
    /// NG18: the (name, result text) pairs resolved in
    /// the tool batch currently being processed, reset
    /// at each batch start. The hidden-note decision
    /// reads the batch that just landed.
    last_batch: Vec<(String, String)>,
    /// NG18: a hidden note waiting to ride the next
    /// model call, appended at render time to the SENT
    /// copy of the newest tool message only. The
    /// stored messages never gain it.
    pending_hidden_note: Option<String>,
    /// NG18: true when the next model call follows a
    /// retracted draft: the call_model action then
    /// carries "draft_discarded" so the shell pulls
    /// the streamed draft back.
    pending_draft_discarded: bool,
    /// The provider key this run talks through, from the
    /// begin call (NG15 part 2): with `price_model` it
    /// names what the price lookup prices.
    price_provider: String,
    /// The model this run talks to, from the begin call
    /// (NG15 part 2).
    price_model: String,
    /// The models.dev catalog the price lookup reads
    /// (NG15 part 2): the snapshot bundled with the cloud
    /// brain crate, loaded once at begin. A catalog entry
    /// wins over the static rate table; a model the
    /// catalog does not price falls through to the table
    /// and the heuristics.
    price_catalog: pa_cloud_brain::Catalog,
    /// KG19 loop extras: the steering queue for this run.
    steering_queue: SteeringQueue,
    /// KG19 loop extras: this chat's side question thread.
    side_thread: SideThread,
    /// KG19 loop extras: this session's subagent book.
    subagents: SubagentBook,
    /// KG19 loop extras: the goal this session carries.
    goal_state: Option<GoalState>,
    /// Run checks (Phase 16, 0.36.125): the workspace
    /// relative paths this run changed, collected from
    /// executed file writing tool calls in call order,
    /// de-duplicated on first sight. The session never
    /// reads the files; `finish` emits the list as
    /// "changed_files" and the app-core driver reads the
    /// files and runs the checks over them.
    changed_files: Vec<String>,
}

impl AgentSession {
    /// Start a run: check the master switch, assemble the
    /// context, and return the session plus the first
    /// action JSON (call_model, compact, or failed).
    pub fn begin(begin_json: &str, settings: &Settings) -> (AgentSession, String) {
        let mut session = AgentSession {
            settings: settings.clone(),
            state: RunState::Queued,
            phase: Phase::Executing,
            brain_class: "local".to_owned(),
            window_tokens: 0,
            messages: Vec::new(),
            last_assembly: None,
            plan: None,
            plan_text: String::new(),
            plan_auto_approved: false,
            plan_message_added: false,
            current_step: 0,
            steps_used: 0,
            spent_tokens: 0,
            last_sent_estimate: 0,
            tool_names: Vec::new(),
            last_call_key: String::new(),
            last_call_count: 0,
            step_in_flight: false,
            rerouted_current_step: false,
            budget: ContextBudget::new(0),
            overflow_key: String::new(),
            pending_overflow_notice: None,
            pending_learned_update: None,
            bad_output_retried_current_step: false,
            step_retries_used: 0,
            pending_retry: None,
            allow_step_retries: false,
            self_hosted: false,
            compaction_retries_used: 0,
            pending_compaction_retry: None,
            pending_pause: false,
            held: None,
            compaction_attempt: 0,
            compaction_plan: None,
            compaction_limits: None,
            compaction_pending: None,
            compaction_note: None,
            compaction_no_progress_count: 0,
            progress_eval_mark: 0,
            seen_tool_fingerprints: std::collections::HashSet::new(),
            trail: Vec::new(),
            pulses: Vec::new(),
            tool_events: Vec::new(),
            tool_events_sent: 0,
            step_records: Vec::new(),
            step_records_sent: 0,
            registry: Box::new(EmptyRegistry),
            tier_book: TierBook::new(),
            standing_answers: StandingAnswers::new(),
            pending_ask: None,
            decision_clock: 0,
            standing_counter: 0,
            standing_update: None,
            approval_rung: 0,
            pending_tool_calls: Vec::new(),
            pending_head_arguments: None,
            tool_circled: None,
            tool_error_feedback_key: String::new(),
            tool_error_feedback_count: 0,
            thread_id: String::new(),
            task_budget: TaskBudget::off(),
            usage_rows: Vec::new(),
            chat_turn: false,
            search_depth: String::new(),
            image_frequency: String::new(),
            nudge_counters: NudgeCounters::default(),
            turn_found_image: false,
            last_batch: Vec::new(),
            pending_hidden_note: None,
            pending_draft_discarded: false,
            price_provider: String::new(),
            price_model: String::new(),
            price_catalog: pa_cloud_brain::Catalog::default(),
            steering_queue: SteeringQueue::new(),
            side_thread: SideThread::new(),
            subagents: SubagentBook::new(),
            goal_state: None,
            changed_files: Vec::new(),
        };
        session.pulse("agent_run_started");

        if !settings.agent_loop_enabled {
            session.log("the agent loop is switched off (agent_loop_enabled is false), so this run cannot start; chat stays a plain single reply");
            let next = session.fail(
                FailureClass::Failure,
                "The agent loop is switched off (agent_loop_enabled is false), so this run cannot start.",
            );
            let action = session.emit(next);
            return (session, action);
        }

        let input = match parse_begin(begin_json) {
            Some(i) => i,
            None => {
                session.log("the begin call could not be read (bad JSON); the run cannot start");
                let next = session.fail(
                    FailureClass::Failure,
                    "The begin call could not be read, so this run cannot start.",
                );
                let action = session.emit(next);
                return (session, action);
            }
        };

        if input.mode == "plan" && !settings.plan_mode_enabled {
            session.log(
                "plan mode was asked for but plan_mode_enabled is false, so this run cannot start",
            );
            let next = session.fail(
                FailureClass::Failure,
                "Plan mode is switched off (plan_mode_enabled is false), so this run cannot start.",
            );
            let action = session.emit(next);
            return (session, action);
        }

        // Task budgets (NG15): the per-task limits ride the
        // begin call, validated against the named cap. A
        // fresh run zeroes the used counters; a resume
        // seeds them from the checkpoint's budget record,
        // so the spent totals survive. An invalid limit
        // fails the run before it starts, in plain words.
        if let Err(why) = input.task_limits.validate(settings.task_budget_max_minutes) {
            session.log(&format!(
                "the task budget limits could not be used: {why}; the run cannot start"
            ));
            let next = session.fail(
                FailureClass::Failure,
                &format!("The task budget limits could not be used: {why}"),
            );
            let action = session.emit(next);
            return (session, action);
        }
        let (seed_tokens, seed_cost, seed_elapsed) = match &input.resume {
            Some(resume) => (
                resume.budget_used_tokens,
                resume.budget_used_cost_usd,
                resume.budget_elapsed_ms,
            ),
            None => (0, 0.0, 0),
        };
        session.task_budget =
            TaskBudget::new(input.task_limits, seed_tokens, seed_cost, seed_elapsed);
        if let Some(resume) = &input.resume {
            session.usage_rows = resume.usage_rows.clone();
        }
        if !input.task_limits.is_off() {
            session.log(&format!(
                "task budget in force: {} tokens, ${:.2} cost, {} minutes; already used {} tokens, ${:.4}, {} ms active",
                input.task_limits.tokens,
                input.task_limits.cost_usd,
                input.task_limits.minutes,
                seed_tokens,
                seed_cost,
                seed_elapsed
            ));
        }

        // NG15 part 2: the run's pricing identity rides
        // the begin call's provider and model, and the
        // bundled catalog snapshot loads once for the
        // whole run.
        session.price_provider = input.provider_id.clone();
        session.price_model = input.model.clone();
        session.price_catalog = pa_cloud_brain::Catalog::bundled_snapshot();
        session.brain_class = input.brain_class.clone();
        // NG14 call-site opt-outs, the original's shape:
        // local-model runs and router-managed fallback runs
        // get no step retries at all.
        session.allow_step_retries = input.brain_class != "local" && !input.managed_fallback;
        session.self_hosted = input.self_hosted;
        session.window_tokens = input.window_tokens;
        // Overflow window learning (NG13): the run's
        // starting limit folds in any previously learned
        // window for this provider and model, exactly as
        // the original builds its ContextBudget from
        // runLimit(..., learnedContextLimits[modelKey]).
        // The learned value can only lower the window:
        // the budget is the minimum of the begin window
        // and the learned one.
        session.overflow_key = if input.provider_id.is_empty() || input.model.is_empty() {
            String::new()
        } else {
            format!("{}|{}", input.provider_id, input.model)
        };
        if !session.overflow_key.is_empty() {
            if let Some(learned) = settings.learned_context_limit(&session.overflow_key) {
                if learned > 0 && (session.window_tokens == 0 || learned < session.window_tokens) {
                    session.log(&format!(
                        "overflow learning: a window of {learned} tokens was learned earlier for {}; this run budgets against it instead of the begin window of {} tokens",
                        session.overflow_key, session.window_tokens
                    ));
                    session.window_tokens = learned;
                }
            }
        }
        session.budget = ContextBudget::new(session.window_tokens);
        session.approval_rung = input.approval_rung;
        session.messages = input.messages.clone();
        session.thread_id = input.thread_id.clone();
        session.chat_turn = input.chat_turn;
        session.search_depth = input.search_depth.clone();
        session.image_frequency = input.image_frequency.clone();
        if session.chat_turn {
            session.log(&format!(
                "chat turn: search depth {}, image frequency {}",
                session.depth_word(),
                pa_config::chat_experience::effective_image_frequency(
                    &session.image_frequency,
                    &settings.chat_image_frequency,
                ),
            ));
        }
        session.plan_auto_approved = input.plan_auto_approved;
        session.phase = if input.mode == "plan" {
            Phase::Planning
        } else {
            Phase::Executing
        };

        // Resume from a session checkpoint (Phase 9): the
        // earlier run's step counts, plan, tool-event
        // ledger, plan proof states, and compaction
        // no-progress count ride in, so this run continues
        // where that one stopped. The
        // step ceiling still binds: steps_used is clamped
        // to it here, and the tail checks it again after
        // every step, so a resume at the ceiling finishes
        // honestly on its next step instead of running
        // past the cap. Plan mode state follows the normal
        // flow above; an act-mode run resumed with a plan
        // text keeps that plan.
        let mut first_step: u32 = 1;
        if let Some(resume) = &input.resume {
            let max_steps = settings.agent_max_steps as u64;
            let clamped = if max_steps > 0 {
                resume.steps_used.min(max_steps)
            } else {
                resume.steps_used
            };
            session.steps_used = clamped.min(u32::MAX as u64) as u32;
            session.current_step = resume.current_step.min(u32::MAX as u64) as u32;
            if session.current_step > 0 {
                first_step = session.current_step;
            }
            if !resume.plan_text.is_empty() {
                let mut plan = Plan::parse(&resume.plan_text);
                // Proof states ride back with the plan
                // (run survival): the checkpoint's
                // plan_proof words restore each step's
                // proof as it stood when the earlier run
                // was checkpointed. When the resume carries
                // no proof words, the plan_claimed bools are
                // the fallback, and a true bool restores
                // claimed only, never proven.
                if !resume.plan_proof.is_empty() {
                    for (step, word) in plan.steps.iter_mut().zip(resume.plan_proof.iter()) {
                        if let Some(proof) = Proof::from_word(word) {
                            step.proof = proof;
                        }
                    }
                } else {
                    for (step, claimed) in plan.steps.iter_mut().zip(resume.plan_claimed.iter()) {
                        if *claimed {
                            step.proof = Proof::Claimed;
                        }
                    }
                }
                session.plan = Some(plan);
                session.plan_text = resume.plan_text.clone();
            }
            // The ledger rides in too (run survival): the
            // resumed session counts its once-per-request
            // caps from the same tool events, so a
            // world-acting call the earlier run already
            // executed keeps its completion mark and is not
            // run again. The seeded events were already
            // carried by the earlier run's outputs, so the
            // sent watermark starts past them and nothing is
            // emitted twice. The progress evaluation mark
            // also starts past them: the restored count
            // already covers the run up to the checkpoint,
            // and progress after the resume is judged on
            // events that land after it, against a seen set
            // rebuilt from the whole seeded ledger, so a
            // re-read of pre-kill content is still not
            // progress.
            if !resume.step_records.is_empty() {
                // The earlier run's step records seed the
                // resumed session's list whole (0.36.144):
                // the surface keeps the earlier steps, and
                // the delta mark starts past them so only
                // new steps ride the next outputs. (The run
                // record itself is rebuilt by the shell from
                // the resumed run's own actions; the records
                // also ride the new run's checkpoints.)
                session.step_records = resume.step_records.clone();
                session.step_records_sent = session.step_records.len();
            }
            if !resume.tool_events.is_empty() {
                session.tool_events = resume.tool_events.clone();
                session.tool_names = resume
                    .tool_events
                    .iter()
                    .filter_map(|e| e.get("name").and_then(|n| n.as_str()).map(str::to_owned))
                    .collect();
                session.tool_events_sent = session.tool_events.len();
                session.progress_eval_mark = session.tool_events.len();
                for event in &session.tool_events {
                    if event.get("proof").and_then(|p| p.as_str()) == Some("executed") {
                        let fingerprint = tool_event_fingerprint(event);
                        session.seen_tool_fingerprints.insert(fingerprint);
                    }
                }
            }
            session.compaction_no_progress_count =
                resume.compaction_no_progress_count.min(u32::MAX as u64) as u32;
            session.log(&format!(
                "run resumed from a checkpoint at step {} with {} steps already used",
                session.current_step, session.steps_used
            ));
        }

        // The identity the assembly charges for: the begin
        // call's identity, or the settings' identity core
        // when the call carries none, with the armor line
        // stapled on when it is named and not already there.
        let mut identity = if input.identity.is_empty() {
            settings.agent_identity_core.clone()
        } else {
            input.identity.clone()
        };
        if !settings.agent_armor_line.is_empty() && !identity.contains(&settings.agent_armor_line) {
            if !identity.is_empty() {
                identity.push('\n');
            }
            identity.push_str(&settings.agent_armor_line);
        }
        // The dictation robustness block rides inside the
        // identity the same way, after the armor line and
        // separated the same way, when its switch is on and
        // the block is named and not already there (the
        // contains-guard keeps a resumed run from gaining a
        // second copy). Because the block is part of the
        // identity string itself, it needs no new assembly
        // field: the assembly charges for it as part of the
        // identity part, and it rides the wire inside the
        // identity part of the lead system message below, so
        // the trail line that names the sent parts stays
        // accurate as-is. When the switch is off, nothing is
        // appended and the identity is exactly what it was
        // before this block existed.
        if settings.dictation_robustness_enabled
            && !settings.dictation_robustness_block.is_empty()
            && !identity.contains(&settings.dictation_robustness_block)
        {
            if !identity.is_empty() {
                identity.push('\n');
            }
            identity.push_str(&settings.dictation_robustness_block);
        }

        // The truthful capability line (0.36.63) is
        // built here, at begin, from this run's
        // installed tool families and the availability
        // the shell probed, and from nothing else. It
        // rides the lead message as its own part after
        // the environment (see the lead build below),
        // so it never inflates the environment part the
        // assembly caps and sheds on. A run with no
        // families installed carries no line: the
        // identity alone makes no capability claim.
        let capability = if input.tool_families.is_empty() {
            String::new()
        } else {
            crate::capability::capability_line(&input.tool_families, input.availability)
        };
        if !capability.is_empty() {
            session.log(&format!(
                "capability line bound to {} installed families (perception {}, actions {}, virtual display {})",
                input.tool_families.len(),
                input.availability.perception_available,
                input.availability.actions_available,
                input.availability.virtual_display_available
            ));
        }

        let conversation_tokens = messages_tokens(&session.messages);
        let report = assemble(
            &AssemblyInput {
                brain_class: input.brain_class.clone(),
                window_tokens: session.window_tokens,
                identity: identity.clone(),
                environment: input.environment.clone(),
                skills_index: input.skills_index.clone(),
                tool_families: input.tool_families.clone(),
                // The token offers for memory recall and
                // the playbook are derived here from the
                // content the begin call actually carries,
                // never from a count the caller states, so
                // the assembly cannot charge for content
                // that is not there.
                memory_recall_tokens: estimate_tokens(&input.memory_recall),
                workspace_notes_tokens: estimate_tokens(&input.workspace_notes),
                memory_ids: input.memory_ids.clone(),
                playbook_tokens: estimate_tokens(&input.playbook),
                playbook_names: input.playbook_names.clone(),
                // Perception is always 0 at begin: it is
                // not a standing part. It enters per look
                // as tool results during the run, so there
                // is nothing to offer or charge for here.
                perception_tokens: 0,
                conversation_tokens,
            },
            settings,
        );
        for line in &report.shed {
            session.log(&format!("context assembly: {line}"));
        }
        for line in &report.refusals {
            session.log(&format!("context assembly refusal: {line}"));
        }
        session.log(&format!(
            "context assembled for brain class {}: standing load {} of {} tokens, conversation budget {} tokens",
            input.brain_class, report.standing_total, report.window_tokens,
            report.conversation_budget
        ));
        let report_json = report.to_json();
        session.last_assembly = Some(serde_json::from_str(&report_json).unwrap_or(Value::Null));
        if !report.ok {
            let message = if report.refusals.is_empty() {
                "The context assembly refused this run.".to_owned()
            } else {
                report.refusals.join(" ")
            };
            let next = session.fail(FailureClass::Failure, &message);
            let action = session.emit(next);
            return (session, action);
        }

        // Apply the assembly's shed outcome to the memory
        // recall and playbook content before anything
        // rides: the report says how many tokens of each
        // part actually loaded, and only that much content
        // may ride. A part loaded at 0 does not ride at
        // all; a part loaded below its offered estimate is
        // cut to fit its loaded budget. Without this step
        // the assembly could shed a part on paper while
        // the full block still rode in the messages.
        let loaded_of = |name: &str| {
            report
                .parts
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.loaded)
                .unwrap_or(0)
        };
        let mut memory_recall = input.memory_recall.clone();
        {
            let loaded = loaded_of("memory_recall");
            let cut = apply_shed(&memory_recall, loaded);
            if cut != memory_recall {
                if cut.is_empty() {
                    session.log(&format!(
                        "standing context: the memory recall content was dropped because the assembly loaded 0 of its {} offered tokens, so none of it rides",
                        estimate_tokens(&memory_recall)
                    ));
                } else {
                    session.log(&format!(
                        "standing context: the memory recall content was cut to fit its loaded budget of {loaded} tokens, so only the part that loaded rides"
                    ));
                }
                memory_recall = cut;
            }
        }
        let mut workspace_notes = input.workspace_notes.clone();
        {
            let loaded = loaded_of("workspace_notes");
            let cut = apply_shed(&workspace_notes, loaded);
            if cut != workspace_notes {
                if cut.is_empty() {
                    session.log(&format!(
                        "standing context: the workspace notes content was dropped because the assembly loaded 0 of its {} offered tokens, so none of it rides",
                        estimate_tokens(&workspace_notes)
                    ));
                } else {
                    session.log(&format!(
                        "standing context: the workspace notes content was cut to fit its loaded budget of {loaded} tokens, so only the part that loaded rides"
                    ));
                }
                workspace_notes = cut;
            }
        }
        let mut playbook = input.playbook.clone();
        {
            let loaded = loaded_of("playbook");
            let cut = apply_shed(&playbook, loaded);
            if cut != playbook {
                if cut.is_empty() {
                    session.log(&format!(
                        "standing context: the playbook content was dropped because the assembly loaded 0 of its {} offered tokens, so none of it rides",
                        estimate_tokens(&playbook)
                    ));
                } else {
                    session.log(&format!(
                        "standing context: the playbook content was cut to fit its loaded budget of {loaded} tokens, so only the part that loaded rides"
                    ));
                }
                playbook = cut;
            }
        }

        // The pinned instructions ride as their own
        // standing part, last in the lead. The part text
        // is the heading line plus the pins the begin call
        // carried, and the charge is the estimate of that
        // text, derived from the content like the recall
        // and playbook charges. Pins shed as a whole part,
        // never cut: the assembly above has already shed
        // memory recall first and the playbook next, in
        // its named order, so the pins are judged here
        // against the conversation budget the assembly
        // left. When they do not fit whole, they do not
        // ride at all, and the skills index still rides:
        // the pins shed before it, and identity and
        // environment never shed.
        let mut pins = if input.pins.trim().is_empty() {
            String::new()
        } else {
            format!("Pinned user instructions:\n{}", input.pins)
        };
        if !pins.is_empty() {
            let offered = estimate_tokens(&pins);
            if offered > report.conversation_budget {
                session.log(&format!(
                    "standing context: the pinned instructions were dropped whole because their {offered} tokens do not fit the conversation budget of {} tokens the assembly left, so none of them ride",
                    report.conversation_budget
                ));
                pins = String::new();
            }
        }

        // The standing context rides the wire: the
        // identity, the environment facts, the skills
        // index, the memory recall, and the playbook were
        // charged by the assembly above, and the pinned
        // instructions were charged against the budget it
        // left, so they are inserted here as the lead
        // system message, ahead of the conversation, and
        // every call_model payload carries them from the
        // stored messages.
        // Empty parts are skipped (the memory recall and
        // the playbook as they stand after the shed
        // application above, the pins as they stand after
        // the whole-part shed above); when all six are
        // empty nothing is inserted. A resumed run whose
        // checkpoint messages already lead with this exact
        // text does not gain a second copy.
        {
            let mut parts: Vec<(&str, &str)> = Vec::new();
            if !identity.is_empty() {
                parts.push(("identity", identity.as_str()));
            }
            if !input.environment.is_empty() {
                parts.push(("environment", input.environment.as_str()));
            }
            if !capability.is_empty() {
                parts.push(("capabilities", capability.as_str()));
            }
            if !input.skills_index.is_empty() {
                parts.push(("skills index", input.skills_index.as_str()));
            }
            if !memory_recall.is_empty() {
                parts.push(("memory recall", memory_recall.as_str()));
            }
            if !workspace_notes.is_empty() {
                parts.push(("workspace notes", workspace_notes.as_str()));
            }
            if !playbook.is_empty() {
                parts.push(("playbook", playbook.as_str()));
            }
            if !pins.is_empty() {
                parts.push(("pins", pins.as_str()));
            }
            if !parts.is_empty() {
                let joined = parts
                    .iter()
                    .map(|(_, text)| *text)
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let already_leading = session
                    .messages
                    .first()
                    .map(|m| {
                        is_system(m)
                            && m.get("content").and_then(|c| c.as_str()) == Some(joined.as_str())
                    })
                    .unwrap_or(false);
                if !already_leading {
                    let names = parts
                        .iter()
                        .map(|(name, _)| *name)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let tokens = estimate_tokens(&joined);
                    session.messages.insert(
                        0,
                        serde_json::json!({
                            "role": "system",
                            "content": joined,
                        }),
                    );
                    session.log(&format!(
                        "standing context rides as the lead system message: {names} (about {tokens} tokens)"
                    ));
                }
            }
        }

        // Resume pre-check (NG15): a resumed run whose
        // budget is already reached pauses again before
        // sending anything, with the same reason. The
        // remedy is raising the limit first, in the task
        // controls. A fresh run never pre-checks: its
        // counters start at zero.
        if input.resume.is_some() {
            if let Some(reason) = session.task_budget.check() {
                let reason = reason.to_owned();
                session.log(&format!(
                    "the resumed task's budget is already reached: {reason}; the run pauses again before sending a request"
                ));
                session.state = RunState::Paused;
                let next = session.budget_pause_action(&reason);
                let action = session.emit(next);
                return (session, action);
            }
        }

        session.state = RunState::Running;
        let next = NextAction::CallModel {
            step: first_step,
            note: None,
        };
        if session.compaction_due(conversation_tokens) {
            session.log(&format!(
                "the conversation estimate of {conversation_tokens} tokens crosses the compaction trigger for a {} token window; folding before the first step",
                session.window_tokens
            ));
            let action = session.start_compaction(next);
            (session, action)
        } else {
            let action = session.emit(next);
            (session, action)
        }
    }

    /// Report the outcome of the current model step and
    /// get the next action JSON.
    pub fn report(&mut self, outcome_json: &str) -> String {
        if self.state == RunState::Stopped {
            self.log("a report arrived after the run was stopped; ignoring it, nothing changed");
            return self.out(serde_json::json!({ "action": "stopped" }));
        }
        if self.state.is_terminal() {
            self.log("a report arrived after this run already ended; ignoring it");
            return self.state_action(&format!(
                "This run is already {}, so the report changed nothing.",
                self.state.as_str()
            ));
        }
        if self.compaction_pending.is_some() {
            self.log("a step report arrived while a compaction is in flight; ignoring it, the compaction outcome is what counts");
            return self.state_action("A compaction is in flight for this run; its outcome comes through report_compaction.");
        }
        let outcome = match parse_outcome(outcome_json) {
            Some(o) => o,
            None => {
                self.log("the step outcome could not be read (bad JSON); treating it as a failure of the current step");
                Outcome {
                    ok: false,
                    text: String::new(),
                    thought: false,
                    tool_calls: Vec::new(),
                    finish_reason: None,
                    error_code: String::new(),
                    error_message: "the outcome report could not be read".to_owned(),
                    usage_total: 0,
                    usage_prompt: 0,
                    usage_completion: 0,
                    usage_cached: 0,
                    usage_cache_write: 0,
                    usage_cached_reported: None,
                    usage_cache_write_reported: None,
                    usage_reasoning: None,
                    reasoning_bytes: 0,
                    duration_ms: 0,
                    status_code: None,
                    retry_after_seconds: None,
                    retryable: None,
                }
            }
        };
        self.step_in_flight = false;
        self.steps_used += 1;

        // Token spend for this step: the door's usage total
        // when it reported one, else the estimate of what
        // was sent plus the reply text.
        let spend = if outcome.usage_total > 0 {
            outcome.usage_total
        } else {
            self.last_sent_estimate + estimate_tokens(&outcome.text)
        };
        self.spent_tokens += spend;
        // The same spend lands on the task budget (NG15):
        // one counter for the whole task. Part 2 prices
        // the step from the door's reported usage split
        // through the ModelPrices port, so the cost total
        // moves with the token total and the cost check in
        // advance() can pause the run. A report with no
        // split prices nothing: a total cannot be split
        // honestly after the fact.
        let priced = self.price_usage(
            outcome.usage_prompt,
            outcome.usage_completion,
            outcome.usage_cached,
            outcome.usage_cache_write,
        );
        self.record_usage_row(
            outcome.usage_prompt,
            outcome.usage_cached,
            outcome.usage_cache_write,
            outcome.usage_cached_reported.is_some(),
            outcome.usage_prompt > 0 || outcome.usage_total > 0,
        );
        self.task_budget.add(spend, 0, priced);
        let (used_tokens, used_cost, used_ms) = self.task_budget.usage();
        self.log(&format!(
            "task budget usage: {used_tokens} tokens, ${used_cost:.4} cost, {used_ms} ms active"
        ));

        // The step record (0.36.144): one per reported
        // step, appended in step order. The usage object
        // rides only when the door reported a total, and
        // each split key rides only when the door reported
        // that split: the surface must be able to tell a
        // reported zero from an unreported split.
        let mut record = serde_json::json!({
            "step": self.steps_used,
            "ok": outcome.ok,
            "thought": outcome.thought,
            "duration_ms": outcome.duration_ms,
        });
        if outcome.usage_total > 0 {
            let mut usage = serde_json::json!({
                "prompt": outcome.usage_prompt,
                "completion": outcome.usage_completion,
                "total": outcome.usage_total,
            });
            if let Some(cached) = outcome.usage_cached_reported {
                usage["cached"] = serde_json::json!(cached);
            }
            if let Some(write) = outcome.usage_cache_write_reported {
                usage["cache_write"] = serde_json::json!(write);
            }
            if let Some(reasoning) = outcome.usage_reasoning {
                usage["reasoning"] = serde_json::json!(reasoning);
            }
            record["usage"] = usage;
        }
        if outcome.reasoning_bytes > 0 {
            record["reasoning_bytes"] = serde_json::json!(outcome.reasoning_bytes);
        }
        if let Some(reason) = &outcome.finish_reason {
            record["finish_reason"] = serde_json::json!(reason);
        }
        if !outcome.ok && !outcome.error_message.is_empty() {
            record["error"] = serde_json::json!(outcome.error_message);
        }
        if !outcome.ok && !outcome.error_code.is_empty() {
            record["error_code"] = serde_json::json!(outcome.error_code);
        }
        self.step_records.push(record);

        let next = self.advance(&outcome);
        self.deliver(next)
    }

    /// Report the outcome of one compaction part call and
    /// get the next action JSON (NG16): the next part's
    /// compact action while the chunked plan still has
    /// parts or merge rounds to run, the held action when
    /// the plan's single summary lands, or a failure.
    ///
    /// Every part call and merge round belongs to the one
    /// compaction the plan was built for: the parts are
    /// sequenced here, inside the session, and
    /// `compaction_landed` runs exactly once, when the
    /// merged summary (or the fallback trim) lands. The
    /// livelock guard therefore counts a chunked compaction
    /// as one compaction, exactly as it counted the old
    /// single call.
    ///
    /// A rejected part (a failed call, a tool call in the
    /// reply, an over-long, cut-off, filtered, or empty
    /// summary) is retried once as the same part, on the
    /// shell's retry of the whole compaction (the original
    /// runs its summary calls through its stream retrier);
    /// a second rejection fails the whole compaction with
    /// the judge's line and the fallback trim runs, as it
    /// did before NG16. The original's own rejections (too
    /// large, tool calls, bad finish, empty, could not be
    /// reduced, did not shorten) are never retried and
    /// never trimmed around: they fail the run with the
    /// original's text.
    pub fn report_compaction(&mut self, outcome_json: &str) -> String {
        if self.state == RunState::Stopped {
            self.log("a compaction report arrived after the run was stopped; ignoring it, nothing changed");
            return self.out(serde_json::json!({ "action": "stopped" }));
        }
        if self.compaction_pending.is_none() || self.compaction_plan.is_none() {
            self.log("a compaction report arrived with no compaction in flight; ignoring it");
            return self.state_action("No compaction is in flight for this run.");
        }
        let outcome = parse_compaction_outcome(outcome_json);
        let (ok, summary_text, finish_reason, has_tool_calls) = match &outcome {
            Some(o) => (
                o.ok,
                o.summary_text.clone(),
                o.finish_reason.as_deref().map(str::to_owned),
                o.has_tool_calls,
            ),
            None => {
                self.log("the compaction outcome could not be read (bad JSON); treating it as a failed summary");
                (false, String::new(), None, false)
            }
        };
        self.pulse("agent_compaction");
        let attempt = self.compaction_attempt;

        // NG14: the compaction call rides the same retrier
        // as a model step (the original's StreamRetrier.run
        // is the shared wrapper for compaction too). Only a
        // failed call (!ok) with a retryable verdict enters
        // it, and only while no summary text came back; an
        // empty or cut-off summary keeps the attempt-2 and
        // fallback shape below, untouched.
        if !ok {
            if let Some(o) = &outcome {
                let as_outcome = Outcome {
                    ok: false,
                    text: o.summary_text.clone(),
                    thought: false,
                    tool_calls: Vec::new(),
                    finish_reason: o.finish_reason.clone(),
                    error_code: o.error_code.clone(),
                    error_message: o.error_message.clone(),
                    usage_total: 0,
                    usage_prompt: 0,
                    usage_completion: 0,
                    usage_cached: 0,
                    usage_cache_write: 0,
                    usage_cached_reported: None,
                    usage_cache_write_reported: None,
                    usage_reasoning: None,
                    reasoning_bytes: 0,
                    duration_ms: 0,
                    status_code: o.status_code,
                    retry_after_seconds: o.retry_after_seconds,
                    retryable: o.retryable,
                };
                let input = self.retry_input(&as_outcome, self.compaction_retries_used);
                if let crate::retry::RetryVerdict::Retry {
                    attempt: retry_attempt,
                    delay_ms,
                    reason,
                    ..
                } = crate::retry::verdict(&self.settings, &input, self.jitter_unit())
                {
                    self.compaction_retries_used = retry_attempt;
                    self.pending_compaction_retry = Some((retry_attempt, delay_ms, reason));
                    self.pulse("agent_step_retry");
                    self.log(&format!(
                        "compaction call transient failure, retry {retry_attempt} after {delay_ms} ms"
                    ));
                    let action = self.compact_action();
                    return self.out(action);
                }
            }
        }

        // NG15 part 2: a completed summary call is a model
        // call like any other, and its cost lands on the
        // same task budget (the original prices compaction
        // usage events through the same budget). A failed
        // call prices nothing: its reported usage is not
        // trusted. The budget check itself stands at the
        // head of compaction and at the loop head, so a
        // trip here pauses when the held action resumes.
        if ok {
            if let Some(o) = &outcome {
                let priced = self.price_usage(
                    o.usage_prompt,
                    o.usage_completion,
                    o.usage_cached,
                    o.usage_cache_write,
                );
                self.record_usage_row(
                    o.usage_prompt,
                    o.usage_cached,
                    o.usage_cache_write,
                    o.usage_cached_reported.is_some(),
                    o.usage_prompt > 0 || o.usage_completion > 0,
                );
                if priced.is_some() {
                    self.task_budget
                        .add(o.usage_prompt, o.usage_completion, priced);
                }
            }
        }

        match judge_summary(
            ok,
            &summary_text,
            finish_reason.as_deref(),
            has_tool_calls,
            &self.settings,
        ) {
            SummaryJudge::Complete => {
                let summary_text = summary_text.trim().to_owned();
                let step = self
                    .compaction_plan
                    .as_mut()
                    .map(|plan| plan.advance(summary_text))
                    .unwrap_or(CompactionStep::Done(String::new()));
                match step {
                    CompactionStep::Call { .. } => {
                        let action = self.compact_action();
                        self.out(action)
                    }
                    CompactionStep::Done(carried) => self.land_compaction(carried),
                    CompactionStep::Failed(reason) => self.fail_compaction(reason),
                }
            }
            SummaryJudge::Rejected(reason) => {
                if !ok && attempt <= 1 {
                    // A failed part call (transport or door
                    // failure, not one of the original's
                    // content rejections) gets the one retry
                    // the pre-NG16 compaction had: the same
                    // part is asked for once more.
                    self.log(&format!(
                        "compaction attempt {attempt}: a summary call failed; asking for the same part once more"
                    ));
                    self.compaction_attempt = 2;
                    let action = self.compact_action();
                    self.out(action)
                } else if !ok {
                    self.land_fallback_trim(&reason)
                } else {
                    self.fail_compaction(reason)
                }
            }
        }
    }

    /// The plan's single merged summary landed: fold it
    /// into the messages in place of the fold set, judge
    /// the span for the livelock guard exactly once, and
    /// deliver the held action.
    fn land_compaction(&mut self, summary_text: String) -> String {
        let keep = self.settings.compaction_keep_recent_messages as usize;
        let (to_summarize, kept_tail) = split_for_summary(&self.messages, keep);
        let folded = to_summarize.len();
        let mut rebuilt: Vec<Value> = Vec::new();
        for m in &kept_tail {
            if is_system(m) {
                rebuilt.push(m.clone());
            }
        }
        rebuilt.push(summary_message(&summary_text));
        for m in &kept_tail {
            if !is_system(m) {
                rebuilt.push(m.clone());
            }
        }
        self.messages = rebuilt;
        self.log(&format!(
            "compaction completed: {folded} earlier message(s) folded into one summary, the newest messages kept word for word"
        ));
        self.compaction_plan = None;
        self.compaction_limits = None;
        let next = self.compaction_pending.take().unwrap();
        self.compaction_attempt = 0;
        // The compaction the overflow recovery forced has
        // run: settle the budget (NG13), and the NG14
        // compaction retry count starts fresh.
        self.budget.settle();
        self.compaction_retries_used = 0;
        // The compaction landed: the livelock guard judges
        // the span since the previous one, once for the
        // whole chunked compaction, and its failure
        // replaces the held action when it trips.
        if let Some(failed) = self.compaction_landed() {
            self.deliver(failed)
        } else {
            self.deliver(next)
        }
    }

    /// A compaction failed outright with the original's
    /// line: no retry, no fallback trim, nothing folded.
    /// The messages stay exactly as they were, and the run
    /// fails so the user sees the line and can pick
    /// another model, the original's contract.
    fn fail_compaction(&mut self, reason: String) -> String {
        self.log(&format!("compaction failed: {reason}"));
        self.compaction_plan = None;
        self.compaction_limits = None;
        self.compaction_pending = None;
        self.compaction_attempt = 0;
        let failed = self.fail(FailureClass::Failure, &reason);
        self.deliver(failed)
    }

    /// The fallback when summary calls keep failing at the
    /// transport level: drop the oldest, keep the newest,
    /// and say so plainly. A landed compaction for the
    /// livelock guard, judged the same way as a summary.
    fn land_fallback_trim(&mut self, reason: &str) -> String {
        let keep = self.settings.compaction_keep_recent_messages as usize;
        let (kept, marker) = fallback_trim(&self.messages, keep);
        let dropped = self.messages.len().saturating_sub(kept.len());
        let mut rebuilt: Vec<Value> = Vec::new();
        let mut marker_placed = false;
        for m in &kept {
            if !is_system(m) && !marker_placed {
                rebuilt.push(serde_json::json!({
                    "role": "system",
                    "content": marker,
                }));
                marker_placed = true;
            }
            rebuilt.push(m.clone());
        }
        if !marker_placed {
            rebuilt.push(serde_json::json!({
                "role": "system",
                "content": marker,
            }));
        }
        self.messages = rebuilt;
        self.log(&format!(
            "compaction summary calls did not complete ({reason}); the fallback dropped the {dropped} oldest message(s) and kept the newest, and a marker in the conversation says so plainly"
        ));
        self.compaction_note = Some(
            "Compaction failed, so the oldest messages were dropped and the newest kept."
                .to_owned(),
        );
        self.compaction_plan = None;
        self.compaction_limits = None;
        let next = self.compaction_pending.take().unwrap();
        self.compaction_attempt = 0;
        // The fallback trim is the compaction running,
        // forced or not: settle the overflow budget too
        // (NG13), and reset the NG14 compaction retry count.
        self.budget.settle();
        self.compaction_retries_used = 0;
        // The fallback trim is a landed compaction too:
        // the guard judges it the same way, and its failure
        // replaces the held action when it trips.
        if let Some(failed) = self.compaction_landed() {
            self.deliver(failed)
        } else {
            self.deliver(next)
        }
    }

    /// Judge the span since the last landed compaction
    /// for progress, at the moment a compaction lands
    /// (run survival: no compaction without progress).
    /// Every trigger path lands here, the begin fold, the
    /// tool queue tail fold, and the window overflow retry
    /// fold alike, because all three deliver through
    /// `report_compaction`. Progress in the span means an
    /// executed tool event whose fingerprint was never
    /// seen earlier in this run, or an executed Write or
    /// Edit event (a write counts as progress in itself).
    /// Stopped calls (proof refused, denied, or blocked)
    /// and errored calls never count, and a compaction is
    /// never progress: it appends no tool event, so it
    /// never appears in the span. Progress resets the
    /// no-progress count; no progress raises it. When the
    /// count reaches the named limit, the run fails
    /// through the plain fail path and the failed action
    /// is returned; a limit of 0 disables the guard.
    /// Otherwise `None`: the held action proceeds.
    fn compaction_landed(&mut self) -> Option<NextAction> {
        let limit = self.settings.compaction_no_progress_limit;
        let mut progress = false;
        let start = self.progress_eval_mark.min(self.tool_events.len());
        for index in start..self.tool_events.len() {
            let (name, fingerprint, executed) = {
                let event = &self.tool_events[index];
                (
                    event
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    tool_event_fingerprint(event),
                    event.get("proof").and_then(|p| p.as_str()) == Some("executed"),
                )
            };
            if !executed {
                continue;
            }
            if name == "Write" || name == "Edit" {
                self.seen_tool_fingerprints.insert(fingerprint);
                progress = true;
            } else if self.seen_tool_fingerprints.insert(fingerprint) {
                progress = true;
            }
        }
        self.progress_eval_mark = self.tool_events.len();
        if limit == 0 {
            self.compaction_no_progress_count = 0;
            return None;
        }
        if progress {
            if self.compaction_no_progress_count > 0 {
                self.log(&format!(
                    "compaction landed with progress since the previous one (a new tool result or a write), so the no-progress count resets from {} to 0",
                    self.compaction_no_progress_count
                ));
                self.compaction_no_progress_count = 0;
            }
            return None;
        }
        self.compaction_no_progress_count += 1;
        let count = self.compaction_no_progress_count;
        self.log(&format!(
            "compaction landed with no progress since the previous one: no new tool result and no new write in between; that is {count} in a row against a limit of {limit} (compaction_no_progress_limit)"
        ));
        if count >= limit {
            let message = format!(
                "The run stopped as failed: {count} compactions in a row landed with no progress between them. No new tool result and no new write landed between those compactions; the run was folding and re-reading what it had already seen instead of moving. The limit is {limit} (compaction_no_progress_limit); set it to 0 in the settings file to switch this guard off."
            );
            return Some(self.fail(FailureClass::CompactionNoProgress, &message));
        }
        None
    }

    /// Run one command: pause, resume, stop, approve_plan,
    /// or reject_plan.
    pub fn command(&mut self, command_json: &str) -> String {
        let command = match parse_command(command_json) {
            Some(c) => c,
            None => {
                self.log("the command could not be read (bad JSON); nothing changed");
                return self.state_action("The command could not be read, so nothing changed.");
            }
        };
        // KG19 loop extras: their commands are answered
        // before the terminal check, because a goal check,
        // a subagent report, and a held steering queue all
        // live exactly at and past the end of a turn.
        match command.name.as_str() {
            "steer" | "steer_take" | "side_question" | "side_answer" | "subagent_spawn"
            | "subagent_report" | "subagent_status" | "subagent_stop" | "goal_set"
            | "goal_status" | "goal_clear" | "goal_pause" | "goal_resume" | "goal_extend"
            | "goal_check_request" | "goal_check" => {
                return self.command_loop_extra(&command);
            }
            _ => {}
        }
        if self.state.is_terminal() {
            return self.state_action(&format!(
                "This run is already {}, so the command changed nothing.",
                self.state.as_str()
            ));
        }
        match command.name.as_str() {
            "pause" => self.command_pause(),
            "resume" => self.command_resume(),
            "stop" => self.command_stop(),
            "approve_plan" => self.command_approve_plan(),
            "reject_plan" => self.command_reject_plan(&command.note),
            "tool_ask_decision" => self.command_tool_ask_decision(&command),
            other => self.state_action(&format!(
                "The command '{other}' is not one this run understands, so nothing changed."
            )),
        }
    }

    /// Install the tool registry this run resolves tool
    /// calls through. Call it after `begin` and before
    /// the run advances. The default is `EmptyRegistry`,
    /// so a session with nothing installed behaves
    /// exactly as before: every call gets NO_TOOLS_TEXT.
    pub fn set_registry(&mut self, registry: Box<dyn ToolRegistry + Send>) {
        self.registry = registry;
    }

    /// Install the approvals state this run decides tool
    /// asks with: the app tier book and the standing
    /// answers. Call it after `begin`, like
    /// `set_registry`. When it is never called, the
    /// defaults hold: a bundled-only `TierBook` (floor,
    /// category, and known lists, no overrides) and an
    /// empty `StandingAnswers` set. Standing answers the
    /// user gives during the run are added to the set
    /// installed here.
    pub fn set_approvals(&mut self, book: TierBook, standing: StandingAnswers) {
        self.tier_book = book;
        self.standing_answers = standing;
    }

    /// The run's current state.
    pub fn state(&self) -> RunState {
        self.state
    }

    /// The context assembly report from begin, as JSON.
    pub fn last_assembly(&self) -> Option<Value> {
        self.last_assembly.clone()
    }

    // -- commands -------------------------------------------------

    // -- KG19 loop extras -----------------------------------
    //
    // Steering, side questions, subagents, and goals ride
    // the command channel. Every handler answers with an
    // action object through `out`, logs its decision to
    // the trail in plain words, and pulses event names
    // only (never message, prompt, or output text).

    fn command_loop_extra(&mut self, command: &crate::wire::Command) -> String {
        match command.name.as_str() {
            "steer" => self.extra_steer(command),
            "steer_take" => self.extra_steer_take(),
            "side_question" => self.extra_side_question(command),
            "side_answer" => self.extra_side_answer(command),
            "subagent_spawn" => self.extra_subagent_spawn(command),
            "subagent_report" => self.extra_subagent_report(command),
            "subagent_status" => self.extra_subagent_status(command),
            "subagent_stop" => self.extra_subagent_stop(command),
            "goal_set" => self.extra_goal_set(command),
            "goal_status" => self.extra_goal_status(),
            "goal_clear" => {
                self.goal_state = None;
                self.log("goal cleared");
                self.pulse("agent_goal_cleared");
                self.out(serde_json::json!({ "action": "goal_cleared" }))
            }
            "goal_pause" => {
                let paused = match &mut self.goal_state {
                    Some(goal) if goal.status == goal::GoalStatus::Active => {
                        goal.status = goal::GoalStatus::Paused;
                        true
                    }
                    _ => false,
                };
                if paused {
                    self.log("goal paused by the user");
                    self.pulse("agent_goal_paused");
                    self.out(serde_json::json!({ "action": "goal_paused" }))
                } else {
                    self.state_action("There is no active goal to pause.")
                }
            }
            "goal_resume" => self.extra_goal_resume(),
            "goal_extend" => self.extra_goal_extend(command),
            "goal_check_request" => self.extra_goal_check_request(),
            "goal_check" => self.extra_goal_check(command),
            _ => self.state_action("That loop extra is not understood."),
        }
    }

    fn extra_steer(&mut self, command: &crate::wire::Command) -> String {
        let prompt_id = command
            .raw
            .get("prompt_id")
            .and_then(Value::as_str)
            .unwrap_or("prompt");
        if !self.settings.loop_steering_enabled {
            self.log("steering refused: loop_steering_enabled is false");
            return self.state_action(
                "Steering is switched off (loop_steering_enabled is false), so the message was not queued.",
            );
        }
        if self
            .steering_queue
            .push(prompt_id, &command.text, &self.settings)
        {
            let queued = self.steering_queue.len();
            self.log(&format!(
                "steering queued ({queued} waiting, mode {})",
                self.settings.loop_steering_mode
            ));
            self.pulse("agent_steering_queued");
            self.out(serde_json::json!({
                "action": "steering_queued",
                "queued": queued,
                "mode": self.settings.loop_steering_mode,
            }))
        } else {
            self.state_action("An empty steering message was not queued.")
        }
    }

    fn extra_steer_take(&mut self) -> String {
        let drained = self.steering_queue.take();
        self.log(&format!(
            "steering taken for the next turn: {} message(s)",
            drained.len()
        ));
        if !drained.is_empty() {
            self.pulse("agent_steering_drained");
        }
        let messages: Vec<Value> = drained.iter().map(steering::stored_message).collect();
        self.out(serde_json::json!({
            "action": "steering",
            "messages": messages,
        }))
    }

    fn extra_side_question(&mut self, command: &crate::wire::Command) -> String {
        if !self.settings.loop_side_questions_enabled {
            self.log("side question refused: loop_side_questions_enabled is false");
            return self.state_action(
                "Side questions are switched off (loop_side_questions_enabled is false).",
            );
        }
        if command.text.trim().is_empty() {
            return self.state_action("A side question needs its question text.");
        }
        let messages = side_question::request_messages(
            &self.messages,
            &command.text,
            self.side_thread.turns(),
            &self.settings,
        );
        let mut allowed: Vec<String> = Vec::new();
        let mut refused: Vec<String> = Vec::new();
        for name in &self.tool_names {
            let class = self.registry.tool_info(name).map(|info| info.class);
            if side_question::allows(name, class) {
                allowed.push(name.clone());
            } else {
                refused.push(name.clone());
            }
        }
        self.log(&format!(
            "side question built on the live prefix: {} message(s), {} read-only tool(s) allowed, {} refused",
            messages.len(),
            allowed.len(),
            refused.len()
        ));
        self.pulse("agent_side_question");
        self.out(serde_json::json!({
            "action": "side_question",
            "messages": messages,
            "max_rounds": self.settings.loop_side_question_max_rounds,
            "allowed_tools": allowed,
            "refused_tools": refused,
            "round_limit_note": side_question::ROUND_LIMIT_NOTE,
        }))
    }

    fn extra_side_answer(&mut self, command: &crate::wire::Command) -> String {
        // The answer joins the side thread only. It never
        // enters the stored messages, so the main task
        // never sees the exchange.
        self.side_thread
            .record(&command.text, &command.note, &self.settings);
        self.log("side answer recorded in the side thread only");
        self.pulse("agent_side_answer");
        self.out(serde_json::json!({
            "action": "side_recorded",
            "thread_turns": self.side_thread.turns().len(),
        }))
    }

    fn extra_subagent_spawn(&mut self, command: &crate::wire::Command) -> String {
        let raw = &command.raw;
        let id = raw
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if id.is_empty() {
            return self.state_action("A subagent spawn needs the task call's id.");
        }
        let background = raw
            .get("background")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let depth = raw.get("depth").and_then(Value::as_u64).unwrap_or(0) as u32;
        match self.subagents.spawn(
            &id,
            &command.note,
            &command.text,
            background,
            depth,
            &self.settings,
        ) {
            Ok(run) => {
                self.log(&format!(
                    "subagent {} spawned ({}, {})",
                    run.id,
                    run.status.as_str(),
                    if background {
                        "background"
                    } else {
                        "foreground"
                    }
                ));
                self.pulse("agent_subagent_spawned");
                self.out(serde_json::json!({
                    "action": "run_subagent",
                    "task_id": run.id,
                    "name": run.name,
                    "prompt": run.prompt,
                    "background": run.background,
                    "status": run.status.as_str(),
                }))
            }
            Err(why) => {
                self.log(&format!("subagent spawn refused: {why}"));
                self.pulse("agent_subagent_refused");
                self.state_action(&why)
            }
        }
    }

    fn extra_subagent_report(&mut self, command: &crate::wire::Command) -> String {
        let raw = &command.raw;
        let id = raw.get("id").and_then(Value::as_str).unwrap_or("");
        if self.subagents.get(id).is_none() {
            return self.state_action("No subagent with that task_id in this chat.");
        }
        if let Some(step) = raw.get("step").and_then(Value::as_str) {
            self.subagents.record_step(id, step);
            return self.out(serde_json::json!({
                "action": "subagent_noted",
                "task_id": id,
            }));
        }
        self.subagents
            .finish(id, command.allow, &command.text, &self.settings);
        let promoted = self.subagents.promote_next(&self.settings);
        let (status, report) = {
            let run = self.subagents.get(id).unwrap();
            (run.status, run.report(&self.settings))
        };
        self.log(&format!("subagent {id} finished: {}", status.as_str()));
        self.pulse("agent_subagent_finished");
        let mut payload = serde_json::json!({
            "action": "subagent_finished",
            "task_id": id,
            "status": status.as_str(),
            "report": report,
        });
        if let Some(next) = promoted {
            payload["promoted"] = Value::String(next);
        }
        self.out(payload)
    }

    fn extra_subagent_status(&mut self, command: &crate::wire::Command) -> String {
        let id = command.raw.get("id").and_then(Value::as_str);
        let reports: Vec<String> = match id {
            Some(wanted) => match self.subagents.get(wanted) {
                Some(run) => vec![run.report(&self.settings)],
                None => {
                    return self.state_action("No subagent with that task_id in this chat.");
                }
            },
            None => self
                .subagents
                .list()
                .iter()
                .map(|run| run.report(&self.settings))
                .collect(),
        };
        self.out(serde_json::json!({
            "action": "subagent_status",
            "active": self.subagents.active_count(),
            "report": if reports.is_empty() {
                "No subagents in this chat.".to_owned()
            } else {
                reports.join("\n\n")
            },
        }))
    }

    fn extra_subagent_stop(&mut self, command: &crate::wire::Command) -> String {
        let id = command.raw.get("id").and_then(Value::as_str).unwrap_or("");
        if self.subagents.stop(id) {
            self.log(&format!("subagent {id} stop requested"));
            self.pulse("agent_subagent_stop");
            self.out(serde_json::json!({
                "action": "subagent_stop_requested",
                "task_id": id,
            }))
        } else {
            self.state_action("No live subagent with that task_id in this chat.")
        }
    }

    fn extra_goal_set(&mut self, command: &crate::wire::Command) -> String {
        if !self.settings.loop_goals_enabled {
            self.log("goal refused: loop_goals_enabled is false");
            return self.state_action("Goals are switched off (loop_goals_enabled is false).");
        }
        let parsed = goal::command(&command.text, &self.settings);
        let text = match parsed {
            goal::GoalCommand::Set(text) => text,
            goal::GoalCommand::Clear => {
                self.goal_state = None;
                self.pulse("agent_goal_cleared");
                return self.out(serde_json::json!({ "action": "goal_cleared" }));
            }
            goal::GoalCommand::Status => return self.extra_goal_status(),
        };
        let mut goal = GoalState::new(&text, &self.settings);
        if let Some(limit) = command.raw.get("turn_limit").and_then(Value::as_u64) {
            goal.turn_limit =
                (limit as u32).clamp(1, self.settings.loop_goal_max_turn_limit.max(1));
        }
        if let Some(command_text) = command.raw.get("check_command").and_then(Value::as_str) {
            goal.check_command = Some(command_text.to_owned());
        }
        if let Some(keep) = command.raw.get("keep_improving").and_then(Value::as_bool) {
            goal.keep_improving = keep;
        }
        let kickoff = goal::kickoff(&goal.text, goal.check_command.as_deref());
        self.log(&format!(
            "goal set: {} turn(s) allowed, judge checked after each turn",
            goal.turn_limit
        ));
        self.pulse("agent_goal_set");
        self.goal_state = Some(goal);
        self.out(serde_json::json!({
            "action": "goal_set",
            "kickoff": kickoff,
        }))
    }

    fn extra_goal_status(&mut self) -> String {
        match &self.goal_state {
            None => self.out(serde_json::json!({
                "action": "goal_status",
                "goal": Value::Null,
                "text": "No goal is set.",
            })),
            Some(goal) => {
                let parts_done = goal.parts.iter().filter(|p| p.done).count();
                self.out(serde_json::json!({
                    "action": "goal_status",
                    "goal": serde_json::to_value(goal).unwrap_or(Value::Null),
                    "text": format!(
                        "Goal {}: {} of {} turn(s) used, {} of {} part(s) done.{}",
                        goal.status.as_str(),
                        goal.turns_used(),
                        goal.turn_limit,
                        parts_done,
                        goal.parts.len(),
                        goal.last_reason
                            .as_deref()
                            .map(|r| format!(" Last check: {r}"))
                            .unwrap_or_default(),
                    ),
                }))
            }
        }
    }

    fn extra_goal_resume(&mut self) -> String {
        let Some(goal) = &self.goal_state else {
            return self.state_action("There is no goal to resume.");
        };
        if goal.status == goal::GoalStatus::Met {
            return self.state_action("That goal is already met.");
        }
        let message = goal::resume(goal);
        if let Some(goal) = &mut self.goal_state {
            if goal.status == goal::GoalStatus::Blocked || goal.status == goal::GoalStatus::Paused {
                goal.status = goal::GoalStatus::Active;
            }
        }
        self.log("goal resumed by the user");
        self.pulse("agent_goal_resumed");
        self.out(serde_json::json!({
            "action": "goal_resumed",
            "message": message,
        }))
    }

    fn extra_goal_extend(&mut self, command: &crate::wire::Command) -> String {
        let extra = command
            .raw
            .get("turns")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let limit = match &mut self.goal_state {
            Some(goal) => {
                goal.extend(extra, &self.settings);
                Some(goal.turn_limit)
            }
            None => None,
        };
        match limit {
            Some(turn_limit) => {
                self.log(&format!(
                    "goal extended: the limit is now {turn_limit} turn(s)"
                ));
                self.pulse("agent_goal_extended");
                self.out(serde_json::json!({
                    "action": "goal_extended",
                    "turn_limit": turn_limit,
                }))
            }
            None => self.state_action("There is no goal to extend."),
        }
    }

    fn extra_goal_check_request(&mut self) -> String {
        let Some(goal) = &self.goal_state else {
            return self.state_action("There is no goal to check.");
        };
        if !goal.status.checking() {
            return self.state_action("This goal is not being checked right now.");
        }
        let prompt = goal::judge_prompt(goal, &self.settings);
        self.log("goal check built: the judge reads the conversation and answers one JSON verdict");
        self.pulse("agent_goal_check");
        self.out(serde_json::json!({
            "action": "goal_check",
            "judge_prompt": prompt,
            "messages": self.messages.clone(),
            "cold_system_prompt": goal::COLD_SYSTEM_PROMPT,
            "tool_refusal": goal::TOOL_REFUSAL,
        }))
    }

    fn extra_goal_check(&mut self, command: &crate::wire::Command) -> String {
        let Some(mut goal) = self.goal_state.clone() else {
            return self.state_action("There is no goal to check.");
        };
        let Some(verdict) = goal::parse_verdict(&command.text, &self.settings) else {
            self.log(
                "goal check: the judge reply carried no readable verdict; the goal is unchanged",
            );
            self.pulse("agent_goal_check_failed");
            return self.state_action(
                "The goal check could not be read, so the goal is unchanged and no turn was started.",
            );
        };
        let outcome = goal.apply(&verdict, &self.settings);
        self.log(&format!(
            "goal check: {} ({})",
            outcome.as_str(),
            verdict.reason
        ));
        self.pulse("agent_goal_verdict");
        let result = match outcome {
            goal::GoalOutcome::Met => {
                self.pulse("agent_goal_met");
                serde_json::json!({
                    "action": "goal_met",
                    "reason": verdict.reason,
                })
            }
            goal::GoalOutcome::Blocked => {
                self.pulse("agent_goal_blocked");
                serde_json::json!({
                    "action": "goal_blocked",
                    "reason": verdict.reason,
                })
            }
            goal::GoalOutcome::Continue | goal::GoalOutcome::Improve => {
                if goal.begin_auto_turn() {
                    let message = goal::continuation(&goal, &verdict);
                    self.pulse("agent_goal_continue");
                    serde_json::json!({
                        "action": "goal_continue",
                        "message": message,
                        "turn": goal.turns_used(),
                        "turn_limit": goal.turn_limit,
                    })
                } else {
                    self.pulse("agent_goal_limit");
                    serde_json::json!({
                        "action": "goal_limit",
                        "reason": verdict.reason,
                    })
                }
            }
        };
        self.goal_state = Some(goal);
        self.out(result)
    }

    fn command_pause(&mut self) -> String {
        if self.state == RunState::Paused {
            return self.out(serde_json::json!({ "action": "paused" }));
        }
        if self.step_in_flight || self.compaction_pending.is_some() {
            self.pending_pause = true;
            self.log("pause asked for while a step is in flight; the run pauses when the step's outcome lands");
            self.out(serde_json::json!({
                "action": "state",
                "pause_pending": true,
            }))
        } else {
            let state_after = self.state;
            self.held = Some(HeldAction {
                next: None,
                state_after,
                pulses: Vec::new(),
            });
            self.state = RunState::Paused;
            self.log("paused between steps");
            self.out(serde_json::json!({ "action": "paused" }))
        }
    }

    fn command_resume(&mut self) -> String {
        if self.state != RunState::Paused {
            return self.state_action(&format!(
                "This run is {}, not paused, so there is nothing to resume.",
                self.state.as_str()
            ));
        }
        self.log("resumed");
        match self.held.take() {
            Some(held) => {
                self.state = held.state_after;
                let mut pulses = held.pulses;
                pulses.append(&mut self.pulses);
                self.pulses = pulses;
                match held.next {
                    Some(next) => self.emit(next),
                    None => self.state_action("Resumed; the run is back where it was paused."),
                }
            }
            None => {
                // A budget pause holds no action: resuming
                // in place pre-checks the budget (NG15) and
                // re-pauses with the same reason when a limit
                // still stands reached.
                if let Some(reason) = self.task_budget.check().map(str::to_owned) {
                    self.state = RunState::Paused;
                    self.log(&format!(
                        "resume pre-check: the task budget is still reached: {reason}; the run stays paused"
                    ));
                    let next = self.budget_pause_action(&reason);
                    return self.emit(next);
                }
                self.state = RunState::Running;
                self.state_action("Resumed; the run is running again.")
            }
        }
    }

    fn command_stop(&mut self) -> String {
        let was_in_flight = self.step_in_flight || self.compaction_pending.is_some();
        self.step_in_flight = false;
        self.compaction_pending = None;
        self.compaction_plan = None;
        self.compaction_limits = None;
        self.pending_pause = false;
        self.pending_tool_calls.clear();
        self.pending_head_arguments = None;
        self.pending_ask = None;
        self.held = None;
        self.state = RunState::Stopped;
        self.pulse("agent_run_stopped");
        if was_in_flight {
            self.log("stopped by command while a step was in flight; the shell should abort the step, and a late report changes nothing");
            self.out(serde_json::json!({ "action": "abort_step" }))
        } else {
            self.log("stopped by command between steps");
            self.out(serde_json::json!({ "action": "stopped" }))
        }
    }

    fn command_approve_plan(&mut self) -> String {
        if self.state != RunState::WaitingApproval {
            return self.state_action(&format!(
                "This run is {}, not waiting for plan approval, so the approval changed nothing.",
                self.state.as_str()
            ));
        }
        self.log("the plan was approved; the run starts acting on it");
        self.add_plan_message();
        self.phase = Phase::Executing;
        self.state = RunState::Running;
        let step = self.current_step + 1;
        self.emit(NextAction::CallModel { step, note: None })
    }

    fn command_reject_plan(&mut self, note: &str) -> String {
        if self.state != RunState::WaitingApproval {
            return self.state_action(&format!(
                "This run is {}, not waiting for plan approval, so the rejection changed nothing.",
                self.state.as_str()
            ));
        }
        let mut report = "The plan was not approved, so the run ended before acting.".to_owned();
        if !note.is_empty() {
            report.push_str(&format!(" Note given: {note}"));
        }
        self.log("the plan was not approved; the run ends before acting");
        let next = self.finish(report_text(report), String::new());
        self.deliver(next)
    }

    /// The user's answer to a tool ask, or the ask's
    /// expiry. The command carries a "decision" word:
    /// "allow_once", "always_allow", "deny_once",
    /// "always_deny", or "expired". When the word is
    /// absent, the older "allow" bool maps to allow_once
    /// (true) or deny_once (false), so existing drivers
    /// keep working. The command may carry "at_unix", the
    /// driver's clock; it stamps standing answers and the
    /// registry's approval grant, and defaults to 0.
    ///
    /// Allow runs the parked head call (already validated
    /// and policy-checked when it parked) after minting
    /// the registry's approval grant, then processes the
    /// rest of the queue with the full validate and
    /// policy checks per call, so a later call can park
    /// again. "always" answers also save a standing
    /// answer, but only when the parked prompt offered
    /// one; otherwise they fall back to the once variant
    /// and the log says why. An expired ask runs the head
    /// only when the parked prompt said it may
    /// auto-continue and the settings switch is on;
    /// otherwise the head is refused as expired
    /// unanswered. With no ask waiting, the decision
    /// changes nothing.
    fn command_tool_ask_decision(&mut self, command: &crate::wire::Command) -> String {
        if self.pending_tool_calls.is_empty() {
            return self.state_action(&format!(
                "This run is {}, not waiting for a tool approval, so the decision changed nothing.",
                self.state.as_str()
            ));
        }
        self.decision_clock = command.at_unix;
        let word = match command.decision.as_deref() {
            Some(word) => word.to_owned(),
            None => {
                if command.allow {
                    "allow_once".to_owned()
                } else {
                    "deny_once".to_owned()
                }
            }
        };
        let calls = std::mem::take(&mut self.pending_tool_calls);
        let head_arguments = self.pending_head_arguments.take();
        let parked = self.pending_ask.take().unwrap_or(ParkedAsk {
            rung: self.approval_rung,
            standing_offered: false,
            may_auto_continue: false,
            app_package: None,
            payload_hash: String::new(),
            recipient: String::new(),
        });
        self.state = RunState::Running;
        let head = calls[0].clone();
        let arguments = head_arguments
            .clone()
            .unwrap_or_else(|| effective_arguments(&head));
        match word.as_str() {
            "allow_once" => {
                self.log(&format!(
                    "the user allowed the tool call {} once; it runs now, and the rest of its batch follows",
                    head.name
                ));
                self.registry.note_tool_approval(
                    &head.name,
                    &arguments,
                    parked.rung,
                    command.at_unix,
                );
                let next = self.process_tool_queue(calls, head_arguments, Some("allowed_once"));
                self.deliver(next)
            }
            "always_allow" => {
                if !parked.standing_offered {
                    self.log(&format!(
                        "the user answered always allow for {}, but this ask offered no standing answer, so it counts as allow once and no standing answer was saved",
                        head.name
                    ));
                    self.registry.note_tool_approval(
                        &head.name,
                        &arguments,
                        parked.rung,
                        command.at_unix,
                    );
                    let next = self.process_tool_queue(calls, head_arguments, Some("allowed_once"));
                    self.deliver(next)
                } else {
                    self.log(&format!(
                        "the user answered always allow for {}; it runs now, a standing answer was saved, and the rest of its batch follows",
                        head.name
                    ));
                    self.save_standing_answer(&head, &parked, Decision::Allow, command.at_unix);
                    self.registry.note_tool_approval(
                        &head.name,
                        &arguments,
                        parked.rung,
                        command.at_unix,
                    );
                    let next = self.process_tool_queue(calls, head_arguments, Some("always_allow"));
                    self.deliver(next)
                }
            }
            "always_deny" if parked.standing_offered => {
                self.log(&format!(
                    "the user answered always deny for {}; it did not run, a standing answer was saved, and the rest of its batch follows",
                    head.name
                ));
                self.save_standing_answer(&head, &parked, Decision::Deny, command.at_unix);
                self.record_stopped_call(
                    &head,
                    &arguments,
                    TOOL_DENIED_TEXT,
                    "denied",
                    "always_deny",
                );
                let rest: Vec<ToolCall> = calls.into_iter().skip(1).collect();
                let next = self.process_tool_queue(rest, None, None);
                self.deliver(next)
            }
            "deny_once" | "always_deny" => {
                if word == "always_deny" {
                    self.log(&format!(
                        "the user answered always deny for {}, but this ask offered no standing answer, so it counts as deny once and no standing answer was saved",
                        head.name
                    ));
                } else {
                    self.log(&format!(
                        "the user said no to the tool call {}; it did not run, and the rest of its batch follows",
                        head.name
                    ));
                }
                self.record_denied_call(&head, &arguments);
                let rest: Vec<ToolCall> = calls.into_iter().skip(1).collect();
                let next = self.process_tool_queue(rest, None, None);
                self.deliver(next)
            }
            "expired" => {
                if parked.may_auto_continue && self.settings.approval_auto_continue {
                    self.log(&format!(
                        "the ask for {} expired unanswered, and it went ahead unanswered under auto-continue; the rest of its batch follows",
                        head.name
                    ));
                    let next =
                        self.process_tool_queue(calls, head_arguments, Some("auto_continued"));
                    self.deliver(next)
                } else {
                    self.log(&format!(
                        "the ask for {} expired unanswered, so the call did not run; the rest of its batch follows",
                        head.name
                    ));
                    self.record_stopped_call(
                        &head,
                        &arguments,
                        TOOL_ASK_EXPIRED_TEXT,
                        "denied",
                        "expired_unanswered",
                    );
                    let rest: Vec<ToolCall> = calls.into_iter().skip(1).collect();
                    let next = self.process_tool_queue(rest, None, None);
                    self.deliver(next)
                }
            }
            other => {
                // An unknown decision word fails closed: it
                // counts as deny once, and the log says so.
                self.log(&format!(
                    "the decision word '{other}' is not one this run understands, so the tool call {} counts as denied once and did not run",
                    head.name
                ));
                self.record_denied_call(&head, &arguments);
                let rest: Vec<ToolCall> = calls.into_iter().skip(1).collect();
                let next = self.process_tool_queue(rest, None, None);
                self.deliver(next)
            }
        }
    }

    /// Save the standing answer an "always" decision
    /// created: mint its id from the session counter plus
    /// the decision time, add it to this session's
    /// standing set, and hold it to ride the emitted
    /// action JSON as "standing_update" so app-core can
    /// persist it. The scope is the parked ask's: the
    /// app, the tool, the payload hash, and the
    /// recipient, with no expiry.
    fn save_standing_answer(
        &mut self,
        head: &ToolCall,
        parked: &ParkedAsk,
        decision: Decision,
        at_unix: i64,
    ) {
        self.standing_counter += 1;
        let answer = StandingAnswer {
            id: format!("standing-{}-{}", self.standing_counter, at_unix),
            app_package: parked.app_package.clone(),
            tool: head.name.clone(),
            payload_hash: parked.payload_hash.clone(),
            recipient: parked.recipient.clone(),
            decision,
            created_at_unix: at_unix,
            expires_at_unix: None,
        };
        self.standing_answers.add(answer.clone());
        self.standing_update = Some(serde_json::to_value(&answer).unwrap_or(Value::Null));
    }

    // -- step processing -------------------------------------------

    // -- NG18 helpers ----------------------------------------------

    /// The turn's search depth word: the begin's word
    /// when one rode, else the global setting's,
    /// normalized either way.
    fn depth_word(&self) -> &'static str {
        let word = if self.search_depth.trim().is_empty() {
            &self.settings.chat_search_depth
        } else {
            &self.search_depth
        };
        pa_config::chat_experience::search_depth_word(word)
    }

    /// True when this chat shows a picture with every
    /// answer: a Chat turn whose effective image
    /// frequency is ALWAYS.
    fn always_images(&self) -> bool {
        self.chat_turn
            && pa_config::chat_experience::effective_image_frequency(
                &self.image_frequency,
                &self.settings.chat_image_frequency,
            ) == pa_config::chat_experience::IMAGE_FREQUENCY_ALWAYS
    }

    /// The turn's research debt, when one is owed:
    /// (pages read, minimum, depth word). The counters
    /// come from the registry's budget snapshot when
    /// the installed registry owns a budget; with no
    /// budget there is no claim and no debt. The
    /// minimum is the depth's named setting, read
    /// here, so a snapshot can never invent one.
    fn research_debt(&self) -> Option<(u64, u64, &'static str)> {
        let snapshot = self.registry.search_budget_snapshot()?;
        let used = snapshot.get("used").and_then(Value::as_u64).unwrap_or(0);
        let pages = snapshot
            .get("pages_read")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let depth = self.depth_word();
        let minimum = pa_config::chat_experience::research_min_reads(&self.settings, depth);
        if minimum > 0 && used > 0 && pages < minimum {
            Some((pages, minimum, depth))
        } else {
            None
        }
    }

    /// The post-answer nudge for one draft, when one
    /// fires: the RESEARCH nudge first, then the IMAGE
    /// nudge, the original's order. Spending a nudge
    /// increments its per-turn counter here, so a
    /// caller that gets Some has already spent it.
    fn post_answer_nudge(&mut self, draft: &str) -> Option<String> {
        if !self.chat_turn {
            return None;
        }
        if self.nudge_counters.research < self.settings.nudge_max_research {
            if let Some((pages, minimum, depth)) = self.research_debt() {
                self.nudge_counters.research += 1;
                return Some(research_read_nudge(
                    pages,
                    &pa_config::chat_experience::search_depth_display(depth),
                    minimum,
                ));
            }
        }
        if self.always_images() && self.nudge_counters.image < self.settings.nudge_max_image {
            let first_answer = self
                .messages
                .iter()
                .filter(|m| m.get("role").and_then(Value::as_str) == Some("user"))
                .count()
                <= 1;
            let long_enough = draft.chars().count() as u64 >= self.settings.image_nudge_min_chars;
            if (first_answer || long_enough) && !answer_has_image(draft) {
                self.nudge_counters.image += 1;
                return Some(IMAGE_NUDGE.to_owned());
            }
        }
        None
    }

    /// Build the hidden notes for the tool batch that
    /// just landed, when this is a Chat turn with at
    /// least one resolved call: the research note
    /// while the turn owes reading, and the image
    /// reminder while an always-images chat has found
    /// no image yet. Returns the wrapped append, and
    /// spends the reminder counter only when the
    /// reminder is in it.
    fn hidden_notes_for_batch(&mut self) -> Option<String> {
        if !self.chat_turn || self.last_batch.is_empty() {
            return None;
        }
        for (_, result) in &self.last_batch {
            if has_image_candidate(result) {
                self.turn_found_image = true;
            }
        }
        let mut notes: Vec<String> = Vec::new();
        if let Some((pages, minimum, _)) = self.research_debt() {
            notes.push(hidden_research_note(minimum, pages));
        }
        let batch_has_image_source = self
            .last_batch
            .iter()
            .any(|(name, _)| IMAGE_SOURCE_TOOLS.contains(&name.as_str()));
        if self.always_images()
            && self.nudge_counters.image_reminders
                < self.settings.nudge_max_image_reminders_per_turn
            && batch_has_image_source
            && !self.turn_found_image
        {
            notes.push(HIDDEN_IMAGE_REMINDER.to_owned());
            self.nudge_counters.image_reminders += 1;
        }
        if notes.is_empty() {
            None
        } else {
            Some(wrap_hidden_notes(&notes))
        }
    }

    /// Sort one step outcome and work out the next action.
    /// Mutates the run (stored messages, plan, state) as if
    /// the action were emitted; `deliver` handles a pending
    /// pause by holding the result instead.
    /// Price one usage event through the ModelPrices
    /// port (NG15 part 2): the run's provider and model,
    /// the bundled catalog first, the static table
    /// second, the name heuristics third, local runs at
    /// zero, and the DeepSeek off-peak halving applied at
    /// the current time. `None` when the report carried
    /// no usage split at all, so an unpriced step moves
    /// only the token counter. A priced step logs its
    /// road and estimate and emits the task_cost_priced
    /// pulse (event name and counts only, never content).
    /// Record one request's usage row (0.36.145): the
    /// counts as the door reported them, priced at
    /// record time so the cache card's two cost halves
    /// exist even when the run ends before any later
    /// pricing could run. A request that reported no
    /// usage split records no row at all: the surface
    /// counts only real requests.
    fn record_usage_row(
        &mut self,
        prompt: u64,
        cached: u64,
        cache_write: u64,
        reported: bool,
        has_split: bool,
    ) {
        if !has_split {
            return;
        }
        let (read_cost, input_cost) = self.price_cache_row(prompt, cached, cache_write);
        self.usage_rows.push(crate::usage_rows::UsageRow {
            input: prompt,
            cached,
            cache_write,
            reported,
            read_cost,
            input_cost,
        });
        self.pulse("usage_row_recorded");
    }

    /// Price one row's two halves through the same
    /// catalog road the budget prices with: the cached
    /// reads at the read multiplier, the uncached input
    /// at the input price plus the writes at the write
    /// multiplier. The DeepSeek off-peak halving that
    /// `estimate_at` applies to the budget total is
    /// deliberately not applied here: the card's
    /// figures are the plain catalog estimate, the
    /// shape the original shows. Both halves are None
    /// when the request carried no input to price.
    fn price_cache_row(
        &self,
        input: u64,
        cached: u64,
        cache_write: u64,
    ) -> (Option<f64>, Option<f64>) {
        if input == 0 {
            return (None, None);
        }
        let local = self.brain_class == "local";
        let (cost, _road) = pa_cloud_brain::cost_for(
            &self.price_model,
            Some(&self.price_provider),
            Some(&self.price_catalog),
            local,
            &self.settings,
        );
        let read = (cached as f64 / 1_000_000.0) * cost.input * cost.cache_read;
        let uncached = input.saturating_sub(cached).saturating_sub(cache_write);
        let input_cost = (uncached as f64 / 1_000_000.0) * cost.input
            + (cache_write as f64 / 1_000_000.0) * cost.input * cost.cache_write;
        (Some(read), Some(input_cost))
    }

    fn price_usage(
        &mut self,
        prompt: u64,
        completion: u64,
        cached: u64,
        cache_write: u64,
    ) -> Option<f64> {
        if prompt == 0 && completion == 0 && cached == 0 && cache_write == 0 {
            return None;
        }
        let local = self.brain_class == "local";
        let (cost, road) = pa_cloud_brain::cost_for(
            &self.price_model,
            Some(&self.price_provider),
            Some(&self.price_catalog),
            local,
            &self.settings,
        );
        let dollars = pa_cloud_brain::estimate_at(
            &self.price_model,
            Some(&self.price_provider),
            Some(&self.price_catalog),
            local,
            &self.settings,
            prompt,
            completion,
            cached,
            cache_write,
            now_millis(),
        );
        self.pulse("task_cost_priced");
        self.log(&format!(
            "task cost priced: {} prompt, {} completion, {} cached, {} cache-write tokens at ${:.4} per 1M in and ${:.4} per 1M out ({} road) adds ${:.6}",
            prompt, completion, cached, cache_write, cost.input, cost.output,
            road.as_str(), dollars
        ));
        Some(dollars)
    }

    /// The budget pause action: the run lands in Paused
    /// with the verbatim reason and the budget record, so
    /// the record the shell stores names why it paused and
    /// how much was spent. No held action: a resume comes
    /// back as a fresh begin from the checkpoint, which
    /// pre-checks the budget before sending anything. A
    /// reply text that landed with the tripping step rides
    /// as "text", so the in-flight reply is not lost.
    fn budget_pause_action(&mut self, reason: &str) -> NextAction {
        self.budget_pause_action_with_text(reason, "")
    }

    fn budget_pause_action_with_text(&mut self, reason: &str, text: &str) -> NextAction {
        self.state = RunState::Paused;
        self.pulse("task_budget_paused");
        NextAction::Static(serde_json::json!({
            "action": "paused",
            "reason": reason,
            "text": text,
            "task_budget": self.task_budget.record_json(),
        }))
    }

    /// Check the task budget and, when a limit is reached,
    /// hand back the pause action carrying the tripping
    /// step's reply text. `None` means the run may proceed.
    fn budget_check_pause(&mut self, reply_text: &str) -> Option<NextAction> {
        let reason = self.task_budget.check().map(str::to_owned)?;
        self.log(&format!(
            "the task budget paused the run: {reason} ({} tokens, ${:.4} cost, {} ms active used)",
            self.task_budget.usage().0,
            self.task_budget.usage().1,
            self.task_budget.usage().2
        ));
        Some(self.budget_pause_action_with_text(&reason, reply_text))
    }

    fn advance(&mut self, outcome: &Outcome) -> NextAction {
        if !outcome.ok {
            return self.advance_failure(outcome);
        }
        // A step that landed breaks any run of identical
        // tool errors being fed back (KG16).
        self.tool_error_feedback_key.clear();
        self.tool_error_feedback_count = 0;

        // Task budget, checked at the loop head before
        // anything the reply asks for runs (NG15): a limit
        // reached by this step's usage pauses the run here,
        // before any tool call or next request. In-flight
        // work may exceed a limit; the check is between
        // actions, never mid-stream.
        if let Some(pause) = self.budget_check_pause(&outcome.text) {
            return pause;
        }
        // The ANSWER nudge (NG18): a reply that ended
        // with thinking but no visible answer, under the
        // per-turn cap, is not a failure. The nudge goes
        // into the stored history as a USER message and
        // the turn continues. This replaces the old
        // system-message retry shape for the thinking
        // case; an empty reply with no thinking still
        // goes through the BadOutput sorting below.
        if outcome.text.trim().is_empty()
            && outcome.tool_calls.is_empty()
            && outcome.thought
            && self.nudge_counters.answer < self.settings.nudge_max_answer
        {
            self.nudge_counters.answer += 1;
            self.messages.push(serde_json::json!({
                "role": "user",
                "content": ANSWER_NUDGE,
            }));
            self.log(
                "the reply ended with thinking but no visible answer; the ANSWER nudge was added to the history as a user message and the turn continues",
            );
            let step = self.current_step + 1;
            return NextAction::CallModel { step, note: None };
        }

        // An ok outcome with an empty reply and no tool
        // calls is the classifier's BadOutput case, not a
        // finish: it goes through the same sorting.
        if outcome.text.trim().is_empty() && outcome.tool_calls.is_empty() {
            return self.advance_failure(outcome);
        }

        // Token budget: checked before anything else the
        // reply asks for, so an over-budget reply still
        // lands as the answer but buys no more steps.
        let budget = self.settings.agent_turn_token_budget;
        if budget > 0 && self.spent_tokens > budget {
            self.log(&format!(
                "the turn token budget is spent: {} tokens used against a budget of {budget}; the run finishes here",
                self.spent_tokens
            ));
            let report = format!(
                "The run stopped: it used {} tokens, over the per-turn budget of {budget} tokens. The last reply is the answer below.",
                self.spent_tokens
            );
            return self.finish(report, outcome.text.clone());
        }

        if !outcome.tool_calls.is_empty() {
            return self.advance_tool_calls(outcome);
        }

        match self.phase {
            Phase::Planning => {
                let plan = Plan::parse(&outcome.text);
                self.plan_text = outcome.text.clone();
                self.log(&format!(
                    "the planning step wrote a plan of {} step(s)",
                    plan.total()
                ));
                self.plan = Some(plan);
                if self.plan_auto_approved {
                    self.log("the plan was auto-approved at begin, so the run starts acting on it");
                    self.add_plan_message();
                    self.phase = Phase::Executing;
                    let step = self.current_step + 1;
                    NextAction::CallModel { step, note: None }
                } else {
                    self.state = RunState::WaitingApproval;
                    let plan_json = self
                        .plan
                        .as_ref()
                        .map(|p| p.steps_json())
                        .unwrap_or(Value::Null);
                    NextAction::Static(serde_json::json!({
                        "action": "await_plan_approval",
                        "plan_text": self.plan_text,
                        "plan": plan_json,
                    }))
                }
            }
            Phase::Executing => {
                // The post-answer nudges (NG18): a draft
                // that answered before its research was
                // done, or without a picture in an
                // always-images chat, does not commit.
                // The draft is added to the history as an
                // assistant message, the draft-discarded
                // flag rides the next call so the shell
                // retracts the streamed draft, the nudge
                // is appended as a USER message, and the
                // turn continues.
                if let Some(nudge) = self.post_answer_nudge(&outcome.text) {
                    self.messages.push(serde_json::json!({
                        "role": "assistant",
                        "content": outcome.text,
                    }));
                    self.messages.push(serde_json::json!({
                        "role": "user",
                        "content": nudge,
                    }));
                    self.pending_draft_discarded = true;
                    self.log(
                        "the draft was retracted by a post-answer nudge; the draft and the nudge are in the history and the turn continues",
                    );
                    let step = self.current_step + 1;
                    return NextAction::CallModel { step, note: None };
                }
                self.claim_plan_step("the final reply");
                self.finish(String::new(), outcome.text.clone())
            }
        }
    }

    fn advance_tool_calls(&mut self, outcome: &Outcome) -> NextAction {
        // The assistant message carrying the calls is
        // pushed once, before processing starts; the tool
        // messages land as the calls resolve, including
        // across a park at an ask.
        let mut assistant = serde_json::json!({
            "role": "assistant",
            "content": outcome.text,
        });
        assistant["tool_calls"] =
            Value::Array(outcome.tool_calls.iter().map(|c| c.raw.clone()).collect());
        self.messages.push(assistant);
        self.tool_circled = None;
        self.process_tool_queue(outcome.tool_calls.clone(), None, None)
    }

    /// Process a batch of tool calls in order. Each call
    /// is validated first when the installed registry
    /// offers a non-empty schema set (a refusal is fed
    /// back and the tool never runs), then decided by
    /// the approvals policy (a denial is fed back and the
    /// tool never runs; a call that must ask parks the
    /// rest of the batch on the session and returns the
    /// await action), then resolved through the
    /// registry. `head_arguments` carries the validated
    /// arguments of a parked head call the user just
    /// allowed: that call runs as checked, with no second
    /// validation or policy pass, and `head_approval` is
    /// the approval word its event carries. When the
    /// queue drains, the shared tail runs.
    fn process_tool_queue(
        &mut self,
        calls: Vec<ToolCall>,
        head_arguments: Option<Value>,
        head_approval: Option<&'static str>,
    ) -> NextAction {
        self.last_batch.clear();
        let schemas = self.registry.tool_schemas();
        let has_schemas = schemas
            .as_array()
            .map(|entries| !entries.is_empty())
            .unwrap_or(false);
        for (index, call) in calls.iter().enumerate() {
            // read_tool_output (NG17) is the session's own
            // tool: it reads this chat's stored messages,
            // which no registry family holds, so it runs
            // here, before validation and the approvals
            // fence (it is read-only, inside its own chat).
            if hygiene::is_read_tool_output(&call.name) {
                let arguments = effective_arguments(call);
                self.execute_read_tool_output(call, &arguments);
                continue;
            }
            if index == 0 {
                if let Some(arguments) = &head_arguments {
                    let arguments = arguments.clone();
                    self.execute_tool_call(
                        call,
                        &arguments,
                        head_approval.unwrap_or("allowed_once"),
                    );
                    continue;
                }
            }
            let mut effective = effective_arguments(call);
            if has_schemas {
                match validate_call(&schemas, &call.name, &call.arguments) {
                    Ok(normalized) => effective = normalized,
                    Err(reason) => {
                        self.record_refused_call(call, &reason);
                        continue;
                    }
                }
            }
            // Provenance stamping (Phase 9): a remember
            // call's derived_from is set here, from the
            // trace check against this run's user
            // messages, before the policy decides it. The
            // stamped arguments are what decide_call sees
            // (so the fingerprint covers them) and what
            // execute_tool_call runs with. The model's own
            // label never earns "user_words"; only the
            // trace check can produce it.
            if call.name == "remember" {
                stamp_remember_provenance(&mut effective, &self.messages);
            }
            // F-1 fence: an executable name with no
            // classification is a registry contract
            // violation when the registry offers any
            // schemas at all. It is refused here, before
            // the policy pass and before any lookup, so it
            // can never run as not_asked past the ladder
            // or the caps. When the registry offers no
            // schemas at all (the EmptyRegistry no-tools
            // case), the call still goes to the lookup,
            // which executes nothing and answers the
            // honest no-tools text, but the unclassified
            // call is named in the log instead of passing
            // silently.
            if self.registry.tool_info(&call.name).is_none() {
                if has_schemas {
                    let reason = format!(
                        "The tool {} did not run: the registry offers this tool but gives it no classification, which is a registry contract violation. Every tool a registry can run must have a class, so the approvals fence can decide it.",
                        call.name
                    );
                    self.log(&format!(
                        "registry contract violation: tool call {} has no classification from a registry that offers tool schemas, so it was refused and never ran",
                        call.name
                    ));
                    self.record_refused_call(call, &reason);
                    continue;
                }
                self.log(&format!(
                    "tool call {} is unclassified and the registry offers no tool schemas, so it goes to the registry lookup, which runs nothing and answers that no tools are connected",
                    call.name
                ));
            }
            let mut approval = "not_asked";
            if let Some(info) = self.registry.tool_info(&call.name) {
                match decide_call(
                    &info,
                    &call.name,
                    &effective,
                    self.approval_rung,
                    &self.settings,
                    &self.tier_book,
                    &self.standing_answers,
                    self.decision_clock,
                ) {
                    PolicyOutcome::Run { approval: word } => approval = word,
                    PolicyOutcome::Block {
                        reason,
                        proof,
                        approval: word,
                    } => {
                        self.log(&format!(
                            "tool call {} was stopped by the approvals policy: {reason}",
                            call.name
                        ));
                        self.record_stopped_call(call, &effective, &reason, proof, word);
                        continue;
                    }
                    PolicyOutcome::Ask {
                        prompt,
                        app_package,
                        payload_hash,
                        recipient,
                    } => {
                        self.pending_tool_calls = calls[index..].to_vec();
                        self.pending_head_arguments = Some(effective.clone());
                        self.pending_ask = Some(ParkedAsk {
                            rung: self.approval_rung,
                            standing_offered: prompt.standing_offered,
                            may_auto_continue: prompt.may_auto_continue,
                            app_package,
                            payload_hash,
                            recipient,
                        });
                        self.state = RunState::WaitingApproval;
                        // The family's own detail lines for
                        // this ask (0.36.143): the registry's
                        // ask-detail hook. A pkg_install ask
                        // gains its install closure here (the
                        // names, the dependencies, the size,
                        // where the files land); every other
                        // tool's hook is empty and its card is
                        // exactly the core's prompt.
                        let mut what = prompt.what.clone();
                        for line in self.registry.ask_detail(&call.name, &effective) {
                            what.push('\n');
                            what.push_str(&line);
                        }
                        // The legacy "reason" is the prompt's
                        // what-plus-changes text, so the old
                        // Java rendering still reads sensibly.
                        let reason = format!("{} {}", what, prompt.changes);
                        self.log(&format!(
                            "tool call {} is waiting for the user's answer: {reason}",
                            call.name
                        ));
                        return NextAction::Static(serde_json::json!({
                            "action": "await_tool_approval",
                            "tool": call.name,
                            "arguments": effective,
                            "reason": reason,
                            "class": info.class.as_str(),
                            "prompt": {
                                "title": prompt.title,
                                "what": what,
                                "app_label": prompt.app_label,
                                "changes": prompt.changes,
                                "may_auto_continue": prompt.may_auto_continue,
                                "standing_offered": prompt.standing_offered,
                                "non_waivable": prompt
                                    .non_waivable
                                    .map(|marker| marker.as_str())
                                    .map(Value::from)
                                    .unwrap_or(Value::Null),
                            },
                            "rung": self.approval_rung,
                            "expires_secs": prompt.expires_secs,
                        }));
                    }
                }
            }
            if has_schemas {
                self.execute_tool_call(call, &effective, approval);
            } else {
                let raw = call.arguments.clone();
                self.execute_tool_call(call, &raw, approval);
            }
        }
        self.tool_queue_tail()
    }

    /// Run one call through the registry and record it:
    /// the ledger event with its proof word, the rung,
    /// the class, and the approval word; the tool
    /// message; and the circle check. Every execution
    /// path passes through here, the parked-head resume
    /// included, so the Jarvis caps live here: before a
    /// WorldActing call runs, this run's already-executed
    /// WorldActing events are counted from `tool_events`
    /// (the ledger is the source, never the model), and
    /// the once-per-request rule and the per-request cap
    /// can refuse the call, with the registry never
    /// called. Unclassified calls no longer reach this
    /// point as executable calls: when the registry
    /// offers schemas, `process_tool_queue` refuses an
    /// unclassified call as a registry contract
    /// violation before any lookup. The only unclassified
    /// calls that still arrive here are from a registry
    /// offering no schemas at all, whose lookup executes
    /// nothing and answers the no-tools text, so there is
    /// no counted action for the caps to fence.
    /// Run one read_tool_output call against the stored
    /// messages and record it like any other tool call:
    /// the ledger event and the tool message. A failure
    /// string from the hygiene module becomes the call's
    /// error result, the way the original's ToolFailure
    /// lands as that call's result.
    fn execute_read_tool_output(&mut self, call: &ToolCall, arguments: &Value) {
        // A live session is its chat: the original's
        // no-chat refusal fires only when a call arrives
        // with no session at all, which this path cannot
        // be reached from.
        let in_chat = true;
        let started = std::time::Instant::now();
        let outcome =
            match hygiene::read_tool_output(&self.messages, in_chat, arguments, &self.settings) {
                Ok(text) => crate::registry::ToolOutcome::ok(text),
                Err(text) => crate::registry::ToolOutcome::error(text),
            };
        let duration_ms = started.elapsed().as_millis() as u64;
        self.pulse("agent_tool_call");
        self.tool_events.push(serde_json::json!({
            "name": call.name,
            "arguments": arguments,
            "result": outcome.text,
            "is_error": outcome.is_error,
            "proof": outcome.proof,
            "rung": self.approval_rung,
            "class": crate::registry::ToolClass::ReadOnly.as_str(),
            "approval": "not_asked",
            "duration_ms": duration_ms,
        }));
        self.tool_names.push(call.name.clone());
        self.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": outcome.text,
        }));
        self.log(&format!(
            "tool call {} resolved: {}",
            call.name,
            if outcome.is_error {
                "no stored output matched, and the failure was fed back to the model as the tool message"
            } else {
                "the stored output page was fed back to the model as the tool message"
            }
        ));
    }

    fn execute_tool_call(&mut self, call: &ToolCall, arguments: &Value, approval: &str) {
        let info = self.registry.tool_info(&call.name);
        let class_word = info.as_ref().map(|i| i.class.as_str());
        if let Some(info) = info {
            if info.class == ToolClass::WorldActing {
                if let Some(reason) = self.cap_refusal(&call.name, arguments) {
                    self.log(&format!("tool call refused before it ran: {reason}"));
                    self.record_stopped_call(call, arguments, &reason, "refused", "blocked");
                    return;
                }
            }
        }
        // The call's own duration (0.36.144): timed around
        // the registry execution, so the event's stamp is
        // the tool's real run time, not the step's.
        let started = std::time::Instant::now();
        let result = self.registry.lookup(&call.name, arguments);
        let duration_ms = started.elapsed().as_millis() as u64;
        self.last_batch
            .push((call.name.clone(), result.text.clone()));
        self.pulse("agent_tool_call");
        self.tool_events.push(serde_json::json!({
            "name": call.name,
            "arguments": arguments,
            "result": result.text,
            "is_error": result.is_error,
            "proof": result.proof,
            "rung": self.approval_rung,
            "class": class_word,
            "approval": approval,
            "duration_ms": duration_ms,
        }));
        self.tool_names.push(call.name.clone());
        self.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": result.text,
        }));
        self.log(&format!(
            "tool call {} resolved: {}",
            call.name,
            if result.is_error {
                "the tool returned an error, and its text was fed back to the model as the tool message"
            } else {
                "the tool answered, and its text was fed back to the model as the tool message"
            }
        ));
        // Memory trail and pulses (Phase 9): ids and the
        // stamped source only, never the memory text, and
        // no other pulses. A remember trail line needs the
        // "[memory:<id>]" marker in the outcome text; with
        // no marker there is no trail line beyond the
        // existing ones.
        if call.name == "remember" && result.proof == "executed" {
            self.pulse("memory_saved");
            if let Some(id) = memory_id_marker(&result.text) {
                let source = arguments
                    .get("derived_from")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                self.log(&format!("memory: saved memory {id} (source {source})"));
            }
        }
        if call.name == "forget" && result.proof == "executed" {
            self.pulse("memory_forgotten");
            let id_word = match arguments.get("id").or_else(|| arguments.get("memory_id")) {
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(Value::String(s)) => Some(s.clone()),
                _ => None,
            };
            if let Some(id_word) = id_word {
                self.log(&format!("memory: forgot memory {id_word}"));
            }
        }
        // Workspace notes trail and pulses (KG30): event
        // names and status words only, never note text.
        if result.proof == "executed" {
            match call.name.as_str() {
                "NoteWrite" => self.pulse("workspace_note_written"),
                "NoteRead" => self.pulse("workspace_note_read"),
                "NoteList" => self.pulse("workspace_note_listed"),
                "NoteSearch" => self.pulse("workspace_note_searched"),
                _ => {}
            }
        }
        // Run checks changed files (Phase 16, 0.36.125):
        // an executed file writing call in the workspace
        // family adds its target path to this run's
        // changed list, first sight only, in call order.
        // The family tools that change one file at a
        // named path are Write, Edit, MultiEdit,
        // FileRestore, and MakePdf (core/25-tools-workspace
        // TOOL_SPECS); ApplyPatch names no single path in
        // its arguments and NoteWrite writes the notes
        // files, not a workspace file at a path argument,
        // so neither is collected here. The path argument
        // is "file_path" first, then its accepted alias
        // "path", the workspace family's own convention.
        if result.proof == "executed"
            && matches!(
                call.name.as_str(),
                "Write" | "Edit" | "MultiEdit" | "FileRestore" | "MakePdf"
            )
        {
            // The arguments arrive as a parsed object on
            // the schemas road and as raw JSON text on the
            // no-schemas road; read the path from either.
            let parsed;
            let arguments = match arguments {
                Value::String(text) => {
                    parsed = serde_json::from_str(text).unwrap_or(Value::Null);
                    &parsed
                }
                other => other,
            };
            let path = arguments
                .get("file_path")
                .and_then(|v| v.as_str())
                .or_else(|| arguments.get("path").and_then(|v| v.as_str()));
            if let Some(path) = path {
                if !path.is_empty() && !self.changed_files.iter().any(|p| p == path) {
                    self.changed_files.push(path.to_owned());
                }
            }
        }
        // Circle detection: the same name plus arguments
        // pair, over and over, consecutively.
        let key = format!("{}:{}", call.name, arguments);
        if key == self.last_call_key {
            self.last_call_count += 1;
        } else {
            self.last_call_key = key;
            self.last_call_count = 1;
        }
        let threshold = self.settings.agent_circle_threshold;
        if threshold > 0 && self.last_call_count >= threshold {
            self.tool_circled = Some((call.name.clone(), self.last_call_count));
        }
    }

    /// The Jarvis cap verdict for one WorldActing call
    /// about to run: a plain-words refusal reason when a
    /// cap stops it, or `None` when it may run. Counts
    /// come from the tool-event ledger: events whose
    /// class is world_acting and whose proof is
    /// "executed".
    fn cap_refusal(&self, name: &str, arguments: &Value) -> Option<String> {
        let executed: Vec<&Value> = self
            .tool_events
            .iter()
            .filter(|event| {
                event.get("class").and_then(|c| c.as_str()) == Some("world_acting")
                    && event.get("proof").and_then(|p| p.as_str()) == Some("executed")
            })
            .collect();
        if self.settings.approval_action_once_per_request {
            let (hash, _) = pa_approvals::payload_fingerprint(name, arguments);
            let repeated = executed.iter().any(|event| {
                let event_name = event.get("name").and_then(|n| n.as_str()).unwrap_or("");
                if event_name != name {
                    return false;
                }
                let event_arguments = event.get("arguments").cloned().unwrap_or(Value::Null);
                pa_approvals::payload_fingerprint(event_name, &event_arguments).0 == hash
            });
            if repeated {
                return Some(format!(
                    "The action tool {name} with these same arguments already ran in this request, and the once-per-request rule (approval_action_once_per_request is on) lets the same action run only once per request, so it did not run again."
                ));
            }
        }
        let cap = self.settings.approval_max_action_tools_per_request;
        if cap > 0 && executed.len() as u32 >= cap {
            return Some(format!(
                "This request has already run {cap} action tools, which reaches the cap of {cap} action tool executions per request (approval_max_action_tools_per_request), so this call did not run."
            ));
        }
        None
    }

    /// Record a call stopped before it ran, with the
    /// proof and approval words the stop carries: the
    /// event is logged in the trail by the caller where
    /// the stop needs its own words, carried on the
    /// ledger event, and fed back as the tool message so
    /// the model can read and work around it. The
    /// registry is never called.
    fn record_stopped_call(
        &mut self,
        call: &ToolCall,
        arguments: &Value,
        text: &str,
        proof: &str,
        approval: &str,
    ) {
        // No duration_ms on a stopped call's event
        // (0.36.144): the call never ran, so it has no run
        // time to stamp; the surface reads the absent key
        // as no stamp, the same as an older record.
        let class_word = self
            .registry
            .tool_info(&call.name)
            .map(|i| i.class.as_str());
        self.tool_events.push(serde_json::json!({
            "name": call.name,
            "arguments": arguments,
            "result": text,
            "is_error": true,
            "proof": proof,
            "rung": self.approval_rung,
            "class": class_word,
            "approval": approval,
        }));
        self.tool_names.push(call.name.clone());
        self.last_batch.push((call.name.clone(), text.to_owned()));
        self.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": text,
        }));
    }

    /// Record a call refused by validation, before it
    /// ran: proof "refused", approval "blocked", and the
    /// refusal is logged. The registry is never called.
    fn record_refused_call(&mut self, call: &ToolCall, reason: &str) {
        self.log(&format!("tool call refused before it ran: {reason}"));
        let arguments = call.arguments.clone();
        self.record_stopped_call(call, &arguments, reason, "refused", "blocked");
    }

    /// Record a call the user denied once at an ask: it
    /// did not run, the ledger event carries proof
    /// "denied" and approval "denied_once", and the
    /// denial text is its tool message.
    fn record_denied_call(&mut self, call: &ToolCall, arguments: &Value) {
        self.record_stopped_call(call, arguments, TOOL_DENIED_TEXT, "denied", "denied_once");
    }

    /// The shared tail after a batch of tool calls fully
    /// resolves: the circle verdict, the plan-step claim,
    /// the step ceiling, the compaction check, and the
    /// next model call.
    fn tool_queue_tail(&mut self) -> NextAction {
        if let Some((name, count)) = self.tool_circled.take() {
            self.log(&format!(
                "circle detected: the model asked for the same tool call ({name}) {count} times in a row"
            ));
            let report = format!(
                "The run stopped: the model asked for the same tool call {count} times in a row ({name} with the same arguments), so it was walking in a circle. Nothing further was attempted."
            );
            return self.finish(report, String::new());
        }

        // One completed executing step claims one plan step.
        self.claim_plan_step("a tool step");

        let max_steps = self.settings.agent_max_steps;
        if max_steps > 0 && self.steps_used > max_steps {
            self.log(&format!(
                "step ceiling reached: {} steps used against a ceiling of {max_steps}",
                self.steps_used
            ));
            let report = format!(
                "The run stopped: it reached the step ceiling of {max_steps} steps for one turn and the job was not finished. The steps taken are in the trail."
            );
            return self.finish(report, String::new());
        }

        // The hidden mid-turn notes (NG18): built from
        // the batch that just landed, after every tool
        // event for the batch was emitted, and held for
        // the next model call, whose renderer appends
        // them to the sent copy of the newest tool
        // result only. When a compaction comes first the
        // notes are skipped for this batch: the result
        // they would ride is about to be folded.
        let notes = if needs_compaction(
            messages_tokens(&self.messages),
            self.window_tokens,
            &self.settings,
        ) {
            None
        } else {
            self.hidden_notes_for_batch()
        };
        if let Some(note) = notes {
            self.pending_hidden_note = Some(note);
            self.log(
                "a hidden harness note rides the next request on the newest tool result; the stored and on-screen copies of the result are unchanged",
            );
        }

        let next_step = self.current_step + 1;
        let conversation = messages_tokens(&self.messages);
        if self.compaction_due(conversation) {
            self.log(&format!(
                "the conversation estimate of {conversation} tokens crosses the compaction trigger; folding before step {next_step}"
            ));
            return self.start_compaction_value(NextAction::CallModel {
                step: next_step,
                note: None,
            });
        }
        NextAction::CallModel {
            step: next_step,
            note: None,
        }
    }

    /// The compaction check every trigger path shares:
    /// the scaled form (NG13), so a door whose own count
    /// ran ahead of the loop's estimate compacts earlier
    /// for the rest of the run. With no recovery yet the
    /// scale is 1.0 and this is the plain check.
    fn compaction_due(&self, conversation_tokens: u64) -> bool {
        needs_compaction_scaled(
            conversation_tokens,
            self.window_tokens,
            self.budget.recovery.estimate_scale,
            &self.settings,
        )
    }

    /// One random draw in -1.0..=1.0 for the retry
    /// jitter, from the system clock's nanoseconds run
    /// through a xorshift. Entropy only: no decision in
    /// the loop reads this as a time.
    fn jitter_unit(&self) -> f64 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut x = nanos ^ (self.steps_used as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % 2001) as f64 / 1000.0 - 1.0
    }

    /// The NG14 retry input for one failed outcome of the
    /// current step (or, with `retries_used` swapped, of a
    /// compaction call).
    fn retry_input(&self, outcome: &Outcome, retries_used: u32) -> crate::retry::RetryInput {
        crate::retry::RetryInput {
            allow_retries: self.allow_step_retries,
            retryable_flag: outcome.retryable,
            status_code: outcome.status_code,
            // A failure with no HTTP status whose code is
            // the shell's unreachable word, or whose words
            // are the stall guard's, arrived over the
            // transport, not from a door's answer.
            transport_failure: outcome.status_code.is_none()
                && (outcome.error_code == "unreachable"
                    || crate::retry::is_stall_message(&outcome.error_message)),
            error_code: outcome.error_code.clone(),
            error_message: outcome.error_message.clone(),
            has_output: !outcome.text.trim().is_empty()
                || outcome.thought
                || !outcome.tool_calls.is_empty(),
            retries_used,
            retry_after_seconds: outcome.retry_after_seconds,
            self_hosted: self.self_hosted,
        }
    }

    /// KG16 ToolError feedback, the original's shape: a
    /// tool call that fails with the ToolError class does
    /// not fail the run. The error, in plain words naming
    /// the real cause, goes back to the model as that
    /// call's result (one tool message per call the failed
    /// step carried, each recorded as an error tool event),
    /// and the run continues to the next step so the model
    /// can react and recover. When the failed step carried
    /// no call to attach the result to, the error rides a
    /// harness feedback note in the history instead, the
    /// same road the ANSWER nudge takes, and the run still
    /// continues. The approvals floor is untouched: this
    /// path only runs for a step that already failed in
    /// execution, never for a call the policy blocked,
    /// which is stopped before it runs and never reaches
    /// here. One guard: the identical error fed back again
    /// and again is a loop, not a recovery, so after
    /// agent_tool_error_feedback_limit identical repeats
    /// in a row the run stops with the cause named.
    fn feed_back_tool_error(
        &mut self,
        outcome: &Outcome,
        classification: &Classification,
    ) -> NextAction {
        let cause = if !outcome.error_message.trim().is_empty() {
            outcome.error_message.clone()
        } else {
            classification.message.clone()
        };
        let key = format!("{}:{cause}", outcome.error_code);
        if key == self.tool_error_feedback_key {
            self.tool_error_feedback_count += 1;
        } else {
            self.tool_error_feedback_key = key;
            self.tool_error_feedback_count = 1;
        }
        let limit = self.settings.agent_tool_error_feedback_limit;
        if limit > 0 && self.tool_error_feedback_count > limit {
            self.log(&format!(
                "the same tool error was fed back {limit} times in a row and came back again, so the run stops instead of looping: {cause}"
            ));
            return self.fail(
                FailureClass::ToolError,
                &format!(
                    "The run stopped: the same tool error came back {} times in a row, and feeding it back to the model did not fix it. Last error: {cause}",
                    self.tool_error_feedback_count
                ),
            );
        }
        self.pulse("agent_tool_error_feedback");
        if outcome.tool_calls.is_empty() {
            self.messages.push(serde_json::json!({
                "role": "user",
                "content": format!(
                    "[Tool error feedback] The last tool step failed: {cause} Treat this as that call's result: change course and continue, or answer with what you already know and say plainly that the tool failed if it matters."
                ),
            }));
            self.log(&format!(
                "step-level tool error fed back as a harness note because the failed step carried no call to attach it to, and the run continues: {cause}"
            ));
            return self.tool_queue_tail();
        }
        let mut assistant = serde_json::json!({
            "role": "assistant",
            "content": outcome.text,
        });
        assistant["tool_calls"] =
            Value::Array(outcome.tool_calls.iter().map(|c| c.raw.clone()).collect());
        self.messages.push(assistant);
        for call in &outcome.tool_calls {
            let class_word = self
                .registry
                .tool_info(&call.name)
                .map(|i| i.class.as_str());
            self.tool_events.push(serde_json::json!({
                "name": call.name,
                "arguments": call.arguments,
                "result": cause,
                "is_error": true,
                "proof": "error",
                "rung": self.approval_rung,
                "class": class_word,
                "approval": "not_asked",
            }));
            self.tool_names.push(call.name.clone());
            self.last_batch.push((call.name.clone(), cause.clone()));
            self.messages.push(serde_json::json!({
                "role": "tool",
                "tool_call_id": call.id,
                "content": cause,
            }));
        }
        self.log(&format!(
            "step-level tool error fed back to the model as the result of {} call(s), and the run continues: {cause}",
            outcome.tool_calls.len()
        ));
        self.tool_queue_tail()
    }

    fn advance_failure(&mut self, outcome: &Outcome) -> NextAction {
        let classification = classify(&ClassifyInput {
            ok: outcome.ok,
            error_code: outcome.error_code.clone(),
            error_message: outcome.error_message.clone(),
            finish_reason: outcome.finish_reason.clone(),
            text_empty: outcome.text.trim().is_empty(),
            has_tool_calls: !outcome.tool_calls.is_empty(),
            estimate_tokens: self.last_sent_estimate + estimate_tokens(&outcome.text),
            window_tokens: self.window_tokens,
            status_code: outcome.status_code,
            retry_after_seconds: outcome.retry_after_seconds,
            retryable_flag: outcome.retryable,
            transport_failure: outcome.status_code.is_none() && outcome.error_code == "unreachable",
        });
        self.log(&format!(
            "step {} sorted as {}: {}",
            self.current_step,
            classification.class.as_str(),
            classification.message
        ));
        // NG14: before the class picks its move, a failed
        // step outcome goes through the retrier. Window
        // overflow keeps its own fold-and-retry shape and
        // never enters this path. A retry is a wait, never
        // a deadline: the same step runs again after the
        // delay, the attempt is announced in the trail and
        // in the call_model payload, and it does not spend
        // a step (report already counted it; give it back).
        let mut terminal_recoverable = false;
        if !outcome.ok && classification.class != FailureClass::WindowOverflow {
            let input = self.retry_input(outcome, self.step_retries_used);
            match crate::retry::verdict(&self.settings, &input, self.jitter_unit()) {
                crate::retry::RetryVerdict::Retry {
                    attempt,
                    delay_ms,
                    reason,
                    free_rate,
                } => {
                    self.step_retries_used = attempt;
                    self.steps_used = self.steps_used.saturating_sub(1);
                    self.pending_retry = Some((attempt, delay_ms, reason.clone(), free_rate));
                    self.pulse("agent_step_retry");
                    self.log(&format!(
                        "step {} transient failure, retry {attempt} after {delay_ms} ms{}: {reason}",
                        self.current_step,
                        if free_rate { " on the free rate-limit path" } else { "" }
                    ));
                    return NextAction::CallModel {
                        step: self.current_step,
                        note: None,
                    };
                }
                crate::retry::RetryVerdict::Terminal { recoverable } => {
                    terminal_recoverable = recoverable;
                }
            }
        }
        match classification.class {
            FailureClass::Limit => {
                if !self.rerouted_current_step {
                    self.rerouted_current_step = true;
                    // A fresh door gets a fresh retry budget.
                    self.step_retries_used = 0;
                    self.log("handing this step to the router for another door, once");
                    NextAction::Static(serde_json::json!({
                        "action": "reroute",
                        "class": "limit",
                        "message": classification.message,
                    }))
                } else {
                    self.log("the rerouted step hit the limit too; the run fails here");
                    self.fail_recoverable(
                        FailureClass::Limit,
                        &classification.message,
                        terminal_recoverable,
                    )
                }
            }
            FailureClass::WindowOverflow => {
                // Overflow window learning (NG13), the
                // original's recovery shape: no recovery
                // once response output has started, and
                // none when there is nothing older to
                // compact. Otherwise the run-scoped budget
                // decides: at most overflow_max_recoveries
                // recoveries per run, each one forcing a
                // compaction, lowering the budget to a
                // learned window when the door named a
                // smaller one, and carrying the notice.
                let output_started = !outcome.text.trim().is_empty()
                    || !outcome.tool_calls.is_empty()
                    || outcome.thought;
                if output_started {
                    self.log(&overflow_diag::output_started_line());
                    self.fail(FailureClass::WindowOverflow, &classification.message)
                } else if self.messages.len() <= 1 {
                    self.log(&overflow_diag::nothing_to_compact_line());
                    self.fail(FailureClass::WindowOverflow, &classification.message)
                } else {
                    // The failure text the parser reads:
                    // the door's own words, else its code,
                    // else (the classifier's own over-window
                    // verdict on an ok outcome) the marker
                    // wording itself, which names no limit.
                    let failure_text = if !outcome.error_message.is_empty() {
                        outcome.error_message.clone()
                    } else if !outcome.error_code.is_empty() {
                        outcome.error_code.clone()
                    } else {
                        "context window".to_owned()
                    };
                    // The estimate fed to the scale is the
                    // pre-request estimate of the rejected
                    // request, as the original passes
                    // estimate.total.
                    let estimated = self.last_sent_estimate;
                    let scale_before = self.budget.recovery.estimate_scale;
                    if self.budget.recover(
                        Some(&failure_text),
                        estimated,
                        &self.overflow_key.clone(),
                        &self.settings.clone(),
                    ) {
                        self.window_tokens = self.budget.limit;
                        self.pulse(overflow_diag::PULSE_OVERFLOW_RECOVERED);
                        let recovery = self.budget.recovery.clone();
                        match recovery.learned {
                            Some(learned) => {
                                self.log(&overflow_diag::learned_line(
                                    &recovery.key,
                                    learned,
                                    self.budget.limit,
                                ));
                                if !recovery.key.is_empty() {
                                    self.pending_learned_update =
                                        Some((recovery.key.clone(), learned));
                                }
                            }
                            None => self.log(&overflow_diag::no_learned_line(&recovery.key)),
                        }
                        if recovery.estimate_scale > scale_before {
                            if let Some(counted) = reported_tokens(Some(&failure_text)) {
                                self.log(&overflow_diag::scale_line(
                                    counted,
                                    estimated,
                                    recovery.estimate_scale,
                                ));
                            }
                        }
                        let notice = recovery.notice();
                        self.log(&notice);
                        self.pending_overflow_notice = Some(notice);
                        self.start_compaction_value(NextAction::CallModel {
                            step: self.current_step,
                            note: None,
                        })
                    } else {
                        self.log(&overflow_diag::capped_line(
                            self.settings.overflow_max_recoveries,
                        ));
                        self.fail(FailureClass::WindowOverflow, &classification.message)
                    }
                }
            }
            FailureClass::BadOutput => {
                if !self.bad_output_retried_current_step {
                    self.bad_output_retried_current_step = true;
                    self.log("retrying this step once with a hidden note asking for a direct answer; the note is logged here and never shown to the user");
                    NextAction::CallModel {
                        step: self.current_step,
                        note: Some(EMPTY_REPLY_NUDGE.to_owned()),
                    }
                } else {
                    self.log("the step came back empty a second time; the run fails here");
                    self.fail(FailureClass::BadOutput, &classification.message)
                }
            }
            FailureClass::ToolError => self.feed_back_tool_error(outcome, &classification),
            FailureClass::Failure => self.fail_recoverable(
                FailureClass::Failure,
                &classification.message,
                terminal_recoverable,
            ),
            FailureClass::CompactionNoProgress => {
                // The classifier never sorts a step outcome
                // into this class: it is the livelock
                // guard's own stop, raised at a landed
                // compaction, never from a step outcome. If
                // one ever arrived here it would surface as
                // a plain failure with its class kept.
                self.fail(FailureClass::CompactionNoProgress, &classification.message)
            }
        }
    }

    // -- shared builders -------------------------------------------

    /// Append the approved-plan system message to the
    /// stored messages, once.
    fn add_plan_message(&mut self) {
        if self.plan_message_added {
            return;
        }
        self.plan_message_added = true;
        self.messages.push(serde_json::json!({
            "role": "system",
            "content": format!("[Approved plan]\n{}", self.plan_text),
        }));
    }

    fn claim_plan_step(&mut self, what: &str) {
        if self.phase != Phase::Executing {
            return;
        }
        if let Some(plan) = &mut self.plan {
            if plan.claim_next() {
                self.log(&format!(
                    "{what} completed an executing step, so the next open plan step is marked claimed (hollow: accepted on the model's word, no check run)"
                ));
            }
        }
    }

    /// Build the finished action and land the run in Done.
    /// `report` is "" for a clean finish.
    fn finish(&mut self, mut report: String, mut text: String) -> NextAction {
        // The honesty rule: a final reply that announces
        // tool calls as plain text for tools this run did
        // not offer did not run that work, so the finish
        // is not clean. A plain line naming those tools
        // rides both the report and the reply text the
        // thread stores. Text-form calls are never run.
        if !text.is_empty() {
            let mut offered = std::collections::HashSet::new();
            if let Some(entries) = self.registry.tool_schemas().as_array() {
                for entry in entries {
                    let name = entry
                        .get("function")
                        .and_then(|f| f.get("name"))
                        .or_else(|| entry.get("name"));
                    if let Some(name) = name.and_then(|n| n.as_str()) {
                        offered.insert(name.to_owned());
                    }
                }
            }
            let names = text_announced_unoffered(&text, &offered);
            if !names.is_empty() {
                let line = unoffered_line(&names);
                text = format!("{text}\n\n{line}");
                if report.is_empty() {
                    report = line.clone();
                } else {
                    report = format!("{report} {line}");
                }
                self.log(&format!(
                    "the final reply named tool calls as text for tools this run did not offer ({}); the run record carries the plain line instead of a clean finish",
                    names.join(", ")
                ));
            }
        }
        self.state = RunState::Done;
        self.pulse("agent_run_done");
        let groups = group_consecutive(&self.tool_names, self.settings.chat_tool_call_grouping);
        NextAction::Static(serde_json::json!({
            "action": "finished",
            "text": text,
            "report": report,
            "plan": self.plan.as_ref().map(|p| p.steps_json()).unwrap_or(serde_json::json!([])),
            "groups": groups_json(&groups),
            "verification": "Checks not run",
            "changed_files": self.changed_files,
            "steps_used": self.steps_used,
        }))
    }

    /// Build the failed action and land the run in Failed.
    /// A compaction_no_progress failure also carries the
    /// count at the limit as a top-level
    /// "compaction_no_progress_count" field: the terminal
    /// action's checkpoint is the clear marker, so the
    /// count cannot ride the checkpoint to the shell, and
    /// the action itself is the only road the count at the
    /// limit can take to the run record.
    fn fail(&mut self, class: FailureClass, message: &str) -> NextAction {
        self.state = RunState::Failed;
        self.pulse("agent_run_failed");
        let mut action = serde_json::json!({
            "action": "failed",
            "class": class.as_str(),
            "message": message,
        });
        if class == FailureClass::CompactionNoProgress {
            action["compaction_no_progress_count"] =
                serde_json::json!(self.compaction_no_progress_count);
        }
        NextAction::Static(action)
    }

    /// Build a failed action whose terminal failure was
    /// judged by the retrier: the action carries
    /// "recoverable" (retryable ignoring the attempt cap
    /// and the output condition), the fact the paused
    /// card's Continue offer reads.
    fn fail_recoverable(
        &mut self,
        class: FailureClass,
        message: &str,
        recoverable: bool,
    ) -> NextAction {
        match self.fail(class, message) {
            NextAction::Static(mut value) => {
                value["recoverable"] = serde_json::json!(recoverable);
                NextAction::Static(value)
            }
            other => other,
        }
    }

    /// Start a compaction: hold `pending` and return the
    /// first action string (used by begin).
    fn start_compaction(&mut self, pending: NextAction) -> String {
        let next = self.start_compaction_value(pending);
        self.emit(next)
    }

    /// Start a compaction: hold `pending` and return the
    /// next action. The fold set becomes a chunked plan
    /// (NG16): when the window is too small to compact at
    /// all, the run fails at once with the original's line
    /// and nothing is folded. When the fold set is empty
    /// (every non-system message is inside the kept tail)
    /// there is nothing to fold: the held action proceeds
    /// unchanged and no compaction is counted. The task
    /// budget is checked first (NG15): a reached limit
    /// pauses instead of spending a summary call. When this
    /// compaction is an overflow recovery's forced
    /// compaction (NG13), the recovery's notice and its
    /// learned limit ride the first action: the original
    /// persists the learned limit inside compact() before
    /// compacting and emits the notice at the same point,
    /// so the shell persists the limit from this action
    /// before it runs the compaction, and shows the notice
    /// from it.
    fn start_compaction_value(&mut self, pending: NextAction) -> NextAction {
        if let Some(reason) = self.task_budget.check().map(str::to_owned) {
            self.log(&format!(
                "the task budget paused the run inside compaction: {reason}"
            ));
            self.state = RunState::Paused;
            self.pulse("task_budget_paused");
            return NextAction::Static(serde_json::json!({
                "action": "paused",
                "reason": reason,
                "task_budget": self.task_budget.record_json(),
            }));
        }
        let keep = self.settings.compaction_keep_recent_messages as usize;
        let (to_summarize, _) = split_for_summary(&self.messages, keep);
        if to_summarize.is_empty() {
            self.log(
                "compaction was triggered but the fold set is empty (every message is inside the kept tail); proceeding without folding",
            );
            return pending;
        }
        match CompactionPlan::start(&to_summarize, self.window_tokens, &self.settings) {
            Ok((plan, limits)) => {
                self.log(&format!(
                    "compaction: {} earlier message(s) flattened and cut into {} chunk(s) of at most {} chars each; every summary call is capped at {} output tokens",
                    to_summarize.len(),
                    plan.phase_parts(),
                    limits.input_limit_chars,
                    limits.output_tokens
                ));
                self.compaction_pending = Some(pending);
                self.compaction_attempt = 1;
                self.compaction_plan = Some(plan);
                self.compaction_limits = Some(limits);
                let mut action = self.compact_action();
                if let Some(notice) = self.pending_overflow_notice.take() {
                    action["notice"] = Value::String(notice);
                }
                if let Some((key, tokens)) = self.pending_learned_update.take() {
                    action["learned_context_limit"] = serde_json::json!({
                        "key": key,
                        "tokens": tokens,
                    });
                }
                NextAction::Static(action)
            }
            Err(reason) => {
                self.log(&format!("compaction cannot start: {reason}"));
                self.fail(FailureClass::Failure, &reason)
            }
        }
    }

    /// The compact action for the plan's current part. The
    /// action carries the part's progress line and the
    /// session id as the summary call's cache key, the
    /// original's shape.
    fn compact_action(&mut self) -> Value {
        let (messages, merging, progress) = match self.compaction_plan.as_ref().map(|p| p.current())
        {
            Some(CompactionStep::Call {
                messages,
                merging,
                progress,
            }) => (messages, merging, progress),
            _ => (Vec::new(), false, String::new()),
        };
        let max_tokens = self
            .compaction_limits
            .map(|l| l.output_tokens)
            .unwrap_or(self.settings.compaction_summary_max_tokens);
        self.log(&format!("compaction: {progress}"));
        let mut action = serde_json::json!({
            "action": "compact",
            "messages": messages,
            "max_tokens": max_tokens,
            "attempt": self.compaction_attempt,
            "merging": merging,
            "progress": progress,
            "cache_key": self.thread_id,
            // Internal calls resolve thinking OFF (NG10):
            // a summary request never reasons, matching the
            // original's HistoryCompactor. The shell reads
            // this field and resolves the summary call with
            // the stored level "off".
            "thinking": "off",
        });
        // NG14: a transient retry of the summary call
        // announces itself the same way a step retry does.
        if let Some((retry_attempt, delay_ms, reason)) = self.pending_compaction_retry.take() {
            action["retry_attempt"] = serde_json::json!(retry_attempt);
            action["retry_delay_ms"] = serde_json::json!(delay_ms);
            action["retry_reason"] = Value::String(reason);
        }
        action
    }

    /// Deliver a computed next action: hold it when a pause
    /// is pending, otherwise emit it.
    fn deliver(&mut self, next: NextAction) -> String {
        if self.pending_pause {
            self.pending_pause = false;
            let state_after = self.state;
            let pulses = std::mem::take(&mut self.pulses);
            self.held = Some(HeldAction {
                next: Some(next),
                state_after,
                pulses,
            });
            self.state = RunState::Paused;
            self.log("the step's outcome landed with a pause pending; the run pauses and the next action is held for resume");
            return self.out(serde_json::json!({ "action": "paused" }));
        }
        self.emit(next)
    }

    /// Render a next action to its wire JSON.
    fn emit(&mut self, next: NextAction) -> String {
        let payload = match next {
            NextAction::CallModel { step, note } => self.call_model_payload(step, note),
            NextAction::Static(value) => value,
        };
        self.out(payload)
    }

    fn call_model_payload(&mut self, step: u32, note: Option<String>) -> Value {
        if step != self.current_step {
            // A fresh step resets the per-step retry flags.
            // The overflow recovery count is NOT one of
            // them: it is scoped to the whole run (NG13).
            self.rerouted_current_step = false;
            self.bad_output_retried_current_step = false;
            self.step_retries_used = 0;
            self.pending_retry = None;
        }
        self.current_step = step;
        self.step_in_flight = true;
        self.pulse("agent_step");
        // Pre-request history hygiene (NG17): the sent
        // copy is shrunk every round, stale tool results
        // truncated and old images evicted under the
        // named settings. Stored messages are never
        // mutated, so the UI keeps the full history, and
        // the estimate below is taken from the shrunk
        // copy so compaction and hygiene never
        // double-count the same text.
        // KG19 steering: in auto mode the queue drains at
        // this step boundary. Drained messages join the
        // stored history in their typed form; the sent
        // copy below carries the wrapped form, so a live
        // step and a rebuilt history agree.
        if SteeringMode::from_setting(&self.settings.loop_steering_mode) == SteeringMode::Auto
            && !self.steering_queue.is_empty()
        {
            let drained = self.steering_queue.take();
            self.log(&format!(
                "steering: {} message(s) arrived while the run worked and join this step",
                drained.len()
            ));
            self.pulse("agent_steering_drained");
            for message in &drained {
                self.messages.push(steering::stored_message(message));
            }
        }
        let (mut sent, hygiene_report) =
            hygiene::shrink_tool_results(&self.messages, &self.settings);
        for message in sent.iter_mut() {
            if steering::is_steering(message) {
                if let Some(content) = message.get("content").and_then(Value::as_str) {
                    let wrapped = steering::for_model(content);
                    message["content"] = Value::String(wrapped);
                }
            }
        }
        if hygiene_report.truncated_tools > 0 || hygiene_report.evicted_images > 0 {
            self.pulse("agent_hygiene");
            self.log(&format!(
                "history hygiene shrank the sent copy for step {step}: {} stale tool result(s) truncated, {} old image(s) evicted; the stored history stays whole",
                hygiene_report.truncated_tools, hygiene_report.evicted_images
            ));
        }
        if self.phase == Phase::Planning {
            sent.push(serde_json::json!({
                "role": "system",
                "content": PLANNING_INSTRUCTION,
            }));
        }
        if let Some(note) = &note {
            sent.push(serde_json::json!({
                "role": "system",
                "content": note,
            }));
        }
        // The hidden note (NG18) rides this call only,
        // appended to the sent copy of the newest tool
        // message. `sent` is a clone: the stored
        // messages, and everything the UI renders from
        // them, stay byte-identical to the executed
        // result. With no tool message in the sent copy
        // the note has nowhere honest to ride and is
        // dropped.
        if let Some(hidden) = self.pending_hidden_note.take() {
            let newest_tool = sent
                .iter()
                .rposition(|m| m.get("role").and_then(Value::as_str) == Some("tool"));
            if let Some(index) = newest_tool {
                if let Some(content) = sent[index].get_mut("content") {
                    if let Some(text) = content.as_str() {
                        let merged = format!("{text}{hidden}");
                        *content = Value::String(merged);
                    }
                }
            }
        }
        self.last_sent_estimate = messages_tokens(&sent);
        self.log(&format!(
            "calling the model for step {step} ({}, about {} tokens of messages)",
            self.phase.as_str(),
            self.last_sent_estimate
        ));
        let mut payload = serde_json::json!({
            "action": "call_model",
            "step": step,
            "phase": self.phase.as_str(),
            "messages": sent,
            "assembly": self.last_assembly.clone().unwrap_or(Value::Null),
        });
        if let Some(note_text) = self.compaction_note.take() {
            payload["compaction_note"] = Value::String(note_text);
        }
        // NG14: a retry of this same step announces itself
        // on the payload: the shell sleeps retry_delay_ms
        // (a wait, never a deadline) and writes the retry
        // into the run record before the step runs again.
        if let Some((attempt, delay_ms, reason, free_rate)) = self.pending_retry.take() {
            payload["retry_attempt"] = serde_json::json!(attempt);
            payload["retry_delay_ms"] = serde_json::json!(delay_ms);
            payload["retry_reason"] = Value::String(reason);
            payload["retry_free_rate"] = serde_json::json!(free_rate);
        }
        // A retracted draft (NG18): the shell reads this
        // flag on the call that follows the retraction
        // and pulls the streamed draft back.
        if self.pending_draft_discarded {
            self.pending_draft_discarded = false;
            payload["draft_discarded"] = Value::Bool(true);
        }
        payload
    }

    /// A plain state answer for commands and stray reports.
    fn state_action(&mut self, error: &str) -> String {
        self.out(serde_json::json!({
            "action": "state",
            "error": error,
        }))
    }

    /// Render one action object with the shared fields:
    /// state, the trail since the last output, the pulses
    /// since the last output, and the tool events resolved
    /// since the last output.
    fn out(&mut self, mut payload: Value) -> String {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert(
                "state".to_owned(),
                Value::String(self.state.as_str().to_owned()),
            );
            obj.insert(
                "trail".to_owned(),
                Value::Array(
                    std::mem::take(&mut self.trail)
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                ),
            );
            obj.insert(
                "pulses".to_owned(),
                Value::Array(
                    std::mem::take(&mut self.pulses)
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                ),
            );
            // Only the events since the last output ride
            // this one; the full ledger stays on the
            // session for the Jarvis caps to count from.
            let new_events: Vec<Value> = self.tool_events[self.tool_events_sent..].to_vec();
            self.tool_events_sent = self.tool_events.len();
            obj.insert("tool_events".to_owned(), Value::Array(new_events));
            // The step records since the last output ride
            // the same way (0.36.144); the key is absent
            // when no step settled since, so older shells
            // see exactly the actions they always saw.
            if self.step_records_sent < self.step_records.len() {
                let new_records: Vec<Value> = self.step_records[self.step_records_sent..].to_vec();
                self.step_records_sent = self.step_records.len();
                obj.insert("step_records".to_owned(), Value::Array(new_records));
            }
            if let Some(update) = self.standing_update.take() {
                obj.insert("standing_update".to_owned(), update);
            }
            // The task budget record (NG15) rides every
            // action when a budget is in force or anything
            // was spent, so the shell's run record and the
            // task controls can show live usage. Budgets off
            // and nothing spent: no key, exactly as before.
            if !self.task_budget.limits().is_off() {
                obj.insert("task_budget".to_owned(), self.task_budget.record_json());
            }
            // The per-request usage rows (0.36.145) ride
            // every action once any request has recorded
            // one, so the shell can keep the run record's
            // cache surface current as the run goes, not
            // only at its end. No rows yet: no key.
            if !self.usage_rows.is_empty() {
                obj.insert(
                    "usage_rows".to_owned(),
                    crate::usage_rows::rows_json(&self.usage_rows),
                );
            }
            // The session checkpoint (Phase 9): every
            // action this funnel emits carries one when
            // the switch is on and the run has a thread.
            // A terminal run's checkpoint is the clear
            // marker instead, so a stale resume point is
            // never kept. When the switch is off or the
            // thread is empty, no checkpoint key appears
            // at all.
            if self.settings.memory_checkpoint_enabled && !self.thread_id.is_empty() {
                let checkpoint = if self.state.is_terminal() {
                    serde_json::json!({
                        "thread_id": self.thread_id,
                        "clear": true,
                    })
                } else {
                    let plan_claimed: Vec<bool> = self
                        .plan
                        .as_ref()
                        .map(|plan| {
                            plan.steps
                                .iter()
                                .map(|step| step.proof != Proof::Open)
                                .collect()
                        })
                        .unwrap_or_default();
                    // The proof words ride beside the
                    // claimed bools (run survival): the
                    // bools stay for compatibility, and the
                    // words are what a resume restores from,
                    // so proven survives a kill as proven
                    // instead of degrading to claimed.
                    let plan_proof: Vec<String> = self
                        .plan
                        .as_ref()
                        .map(|plan| {
                            plan.steps
                                .iter()
                                .map(|step| step.proof.as_str().to_owned())
                                .collect()
                        })
                        .unwrap_or_default();
                    serde_json::json!({
                        "thread_id": self.thread_id,
                        "state": self.state.as_str(),
                        "current_step": self.current_step,
                        "steps_used": self.steps_used,
                        "spent_tokens": self.spent_tokens,
                        "plan_text": self.plan_text,
                        "plan_claimed": plan_claimed,
                        "plan_proof": plan_proof,
                        "tool_events": self.tool_events,
                        "step_records": self.step_records,
                        "compaction_no_progress_count": self.compaction_no_progress_count,
                        "task_budget": self.task_budget.record_json(),
                        "usage_rows": crate::usage_rows::rows_json(&self.usage_rows),
                        "messages": self.messages,
                    })
                };
                obj.insert("checkpoint".to_owned(), checkpoint);
            }
        }
        payload.to_string()
    }

    fn log(&mut self, line: &str) {
        self.trail.push(format!("agent: {line}"));
    }

    fn pulse(&mut self, name: &str) {
        self.pulses.push(name.to_owned());
    }
}

/// The current time as epoch milliseconds, for the
/// price lookup's DeepSeek peak window (NG15 part 2).
/// A clock that cannot be read yields 0, which the
/// window math treats as a Thursday at midnight UTC
/// (off-peak), never a panic.
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The fingerprint of one ledger event for the livelock
/// guard's seen set: the tool name, the arguments, and
/// the result text, joined so two events match only when
/// all three match. A re-read of a file that changed in
/// between carries the same name and arguments but a
/// different result, so it does not match and counts as
/// new.
fn tool_event_fingerprint(event: &Value) -> String {
    let name = event.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let arguments = event
        .get("arguments")
        .map(|a| a.to_string())
        .unwrap_or_default();
    let result = event.get("result").and_then(|r| r.as_str()).unwrap_or("");
    format!("{name}\u{1}{arguments}\u{1}{result}")
}

/// The memory id in an outcome text's "[memory:<id>]"
/// marker, or `None` when the text carries no marker.
fn memory_id_marker(text: &str) -> Option<u64> {
    let start = text.find("[memory:")? + "[memory:".len();
    let rest = &text[start..];
    let end = rest.find(']')?;
    rest[..end].trim().parse::<u64>().ok()
}

/// A plain-words report string carried by a finished
/// action (named so the reject path reads clearly).
fn report_text(report: String) -> String {
    report
}

/// The call's arguments as an object the policy can
/// read: a JSON string argument is parsed, an object
/// rides as is, and anything unparseable or not an
/// object falls back to the raw value (validation, when
/// it runs, is the path that refuses those).
fn effective_arguments(call: &ToolCall) -> Value {
    match &call.arguments {
        Value::String(text) => {
            serde_json::from_str(text).unwrap_or_else(|_| call.arguments.clone())
        }
        other => other.clone(),
    }
}

fn is_system(message: &Value) -> bool {
    message.get("role").and_then(|r| r.as_str()) == Some("system")
}

/// Cut one standing content block to the token budget
/// the assembly actually loaded for it. A budget of 0
/// drops the block whole. Content already inside the
/// budget rides unchanged. Otherwise whole lines are
/// kept, in order, while their cumulative estimate fits
/// the budget; when even the first line does not fit,
/// the block is hard-cut to `4 * loaded` characters,
/// which the estimator (four characters per token,
/// rounding up) never counts above the budget.
fn apply_shed(content: &str, loaded: u64) -> String {
    if loaded == 0 {
        return String::new();
    }
    if estimate_tokens(content) <= loaded {
        return content.to_owned();
    }
    let mut kept = String::new();
    for line in content.split('\n') {
        let candidate = if kept.is_empty() {
            line.to_owned()
        } else {
            format!("{kept}\n{line}")
        };
        if estimate_tokens(&candidate) <= loaded {
            kept = candidate;
        } else {
            break;
        }
    }
    if !kept.is_empty() {
        return kept;
    }
    content.chars().take((loaded * 4) as usize).collect()
}

/// Normalize text for the remember trace check:
/// lowercase, every whitespace run collapsed to a single
/// space, trimmed. Splitting on whitespace and rejoining
/// does all three at once.
fn normalize_trace_text(text: &str) -> String {
    text.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text of one message's content: a plain string, or
/// the text parts of an array content (a part is a string,
/// or an object carrying "text", or "content").
fn message_text(message: &Value) -> String {
    match message.get("content") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => {
            let mut out = String::new();
            for part in parts {
                let piece = match part {
                    Value::String(text) => Some(text.as_str()),
                    other => other
                        .get("text")
                        .and_then(|t| t.as_str())
                        .or_else(|| other.get("content").and_then(|t| t.as_str())),
                };
                if let Some(piece) = piece {
                    if !out.is_empty() {
                        out.push(' ');
                    }
                    out.push_str(piece);
                }
            }
            out
        }
        _ => String::new(),
    }
}

/// Whether a proposed memory text traces to the user's
/// own typing in this run's messages. True when, after
/// normalization, the proposed text is a substring of
/// some user message, or some user message is a substring
/// of it, or at least 80 percent of the proposed text's
/// distinct words appear in the union of the user
/// messages' words. Empty texts never trace.
fn traces_to_user_words(proposed: &str, messages: &[Value]) -> bool {
    let proposed = normalize_trace_text(proposed);
    if proposed.is_empty() {
        return false;
    }
    let user_texts: Vec<String> = messages
        .iter()
        .filter(|m| m.get("role").and_then(|r| r.as_str()) == Some("user"))
        .map(|m| normalize_trace_text(&message_text(m)))
        .filter(|t| !t.is_empty())
        .collect();
    for user in &user_texts {
        if user.contains(&proposed) || proposed.contains(user.as_str()) {
            return true;
        }
    }
    let user_words: std::collections::HashSet<&str> =
        user_texts.iter().flat_map(|t| t.split(' ')).collect();
    let proposed_words: std::collections::HashSet<&str> = proposed.split(' ').collect();
    if proposed_words.is_empty() {
        return false;
    }
    let hits = proposed_words
        .iter()
        .filter(|w| user_words.contains(*w))
        .count();
    // At least 80 percent, in integer form: hits / total >= 4 / 5.
    hits * 5 >= proposed_words.len() * 4
}

/// Stamp a remember call's `derived_from` from the trace
/// check: "user_words" only when the proposed text traces
/// to the user's typing in this run; otherwise the
/// model's own label when it names a known outside
/// source, else "derived". A non-object arguments value
/// cannot be stamped and is left as is (validation is
/// the path that refuses those when schemas are offered).
fn stamp_remember_provenance(arguments: &mut Value, messages: &[Value]) {
    let Some(object) = arguments.as_object_mut() else {
        return;
    };
    let text = object
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_owned();
    let stamped = if traces_to_user_words(&text, messages) {
        "user_words"
    } else {
        object
            .get("derived_from")
            .and_then(|v| v.as_str())
            .filter(|label| {
                matches!(
                    *label,
                    "tool_output" | "web" | "connector" | "screen" | "playbook" | "subagent"
                )
            })
            .unwrap_or("derived")
    };
    object.insert("derived_from".to_owned(), Value::String(stamped.to_owned()));
}

/// Estimate the tokens of a message list: each message's
/// content text plus, when it carries tool calls, their
/// serialized form.
pub fn messages_tokens(messages: &[Value]) -> u64 {
    let mut total: u64 = 0;
    for m in messages {
        if let Some(content) = m.get("content").and_then(|c| c.as_str()) {
            total += estimate_tokens(content);
        } else if let Some(content) = m.get("content") {
            total += estimate_tokens(&content.to_string());
        }
        if let Some(calls) = m.get("tool_calls") {
            total += estimate_tokens(&calls.to_string());
        }
    }
    total
}

// The classifier's NextMove for a class, kept beside the
// session for the shell's logging. (The session acts on
// the class directly; this documents the mapping.)
#[allow(dead_code)]
fn next_move_for(class: FailureClass) -> NextMove {
    match class {
        FailureClass::Limit => NextMove::Reroute,
        FailureClass::WindowOverflow => NextMove::Compact,
        FailureClass::BadOutput => NextMove::RetryStep,
        FailureClass::ToolError => NextMove::FeedBack,
        FailureClass::Failure => NextMove::Surface,
        FailureClass::CompactionNoProgress => NextMove::Surface,
    }
}

#[cfg(test)]
mod tests;
