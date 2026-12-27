//! Module 07-agent-loop: the Phase 5 agent loop, a
//! transport-free decision core the shell drives with
//! begin / report / report_compaction / command JSON
//! calls, exactly the RouterSession pattern.
//!
//! The loop runs a turn in two phases (plan, then
//! execute) inside a hard context budget: it assembles
//! the context under the per-class caps in 01-config,
//! classifies every failed step and lets the class pick
//! the next move, detects its own circles, folds the
//! conversation when it outgrows its reserve, folds
//! consecutive tool calls for the chat view, and keeps
//! plan steps with proof states (open, claimed hollow,
//! proven). Every limit comes from `pa_config::Settings`.
//! A real tool family registers through the `ToolRegistry`
//! trait and is installed with `AgentSession::set_registry`;
//! with nothing installed the registry is the honest empty
//! one.

pub mod announce;
pub mod assembly;
pub mod budget;
pub mod classify;
pub mod compact;
pub mod estimate;
pub mod grouping;
pub mod hygiene;
pub mod nudges;
pub mod overflow;
pub mod plain_compact;
pub mod plan;
pub mod policy;
pub mod registry;
pub mod retry;
pub mod session;
pub mod state;
pub mod validate;
pub mod wire;

pub use announce::{text_announced_unoffered, unoffered_line};
pub use assembly::{assemble, AssemblyInput, AssemblyReport, Part, PartReport};
pub use budget::{TaskBudget, TaskLimits, REASON_COST, REASON_TIME, REASON_TOKEN};
pub use classify::{classify, Classification, ClassifyInput, FailureClass, NextMove};
pub use compact::{
    compaction_limits, fallback_trim, flatten_transcript, judge_summary, needs_compaction,
    needs_compaction_scaled, split_for_summary, summary_message, summary_request_messages,
    transcript_chunks, CompactionLimits, CompactionPlan, CompactionStep, SummaryJudge,
    SUMMARY_PROMPT,
};
pub use estimate::estimate_tokens;
pub use grouping::{group_consecutive, Group, ToolCallRef};
pub use hygiene::{
    for_model as hygiene_for_model, is_read_tool_output, read_tool_output, read_tool_output_schema,
    shrink_tool_results, truncate_tool_text, HygieneReport, READ_TOOL_OUTPUT_NAME,
};
pub use overflow::{
    format_token_count, is_overflow, reported_limit, reported_tokens, ContextBudget, Recovery,
};
pub use pa_approvals::{StandingAnswer, StandingAnswers, TierBook};
pub use plain_compact::{
    history_tokens as plain_history_tokens, local_prompt as plain_local_prompt, LocalPrompt,
    PlainCompaction, PlainStart, PlainStep, FALLBACK_NOTE as PLAIN_FALLBACK_NOTE,
    TOO_LARGE_LINE as PLAIN_TOO_LARGE_LINE,
};
pub use plan::{Plan, PlanStep, Proof};
pub use policy::{
    action_class, app_package, decide_call, interim_ask_reason, non_waivable_for,
    non_waivable_for_call, PolicyOutcome,
};
pub use registry::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry, NO_TOOLS_TEXT};
pub use retry::{is_retryable, is_retryable_code, RetryInput, RetryVerdict};
pub use session::AgentSession;
pub use state::{can_move, RunState};
pub use validate::validate_call;
