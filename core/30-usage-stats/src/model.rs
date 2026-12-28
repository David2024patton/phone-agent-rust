//! The input facts and the output shape for one Usage
//! aggregation. The shell gathers both record families
//! exactly as its stores hold them (thread message text
//! is never included: role and timestamp only), and this
//! crate reads the fields it counts from, ignoring the
//! rest, so a record written before a field existed reads
//! with that field absent, never as a fabricated zero
//! where the distinction matters.

use serde_json::Value;

/// The named settings slice for this screen, read from
/// core/01-config by app-core: the period lengths in
/// days and the cap on by-model rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsageConfig {
    /// Days in the Today period (the original: 1).
    pub today_days: i64,
    /// Days in the 1 week period (the original: 7).
    pub week_days: i64,
    /// Days in the 1 month period (the original: 30).
    pub month_days: i64,
    /// Most by-model rows the screen lists; rows past the
    /// cap fold into a counted remainder line.
    pub max_model_rows: usize,
}

impl Default for UsageConfig {
    fn default() -> Self {
        UsageConfig {
            today_days: 1,
            week_days: 7,
            month_days: 30,
            max_model_rows: 20,
        }
    }
}

/// One aggregation request: the gathered records, the
/// instant to anchor the period at, and the device's
/// UTC offset in minutes (local time is UTC plus the
/// offset), so windows follow the device's calendar
/// like the original's do.
#[derive(Debug, Clone)]
pub struct UsageInput {
    /// Milliseconds since the epoch, passed in by the
    /// shell; this crate never reads a clock.
    pub now_ms: i64,
    /// The device's UTC offset in minutes at `now_ms`.
    pub tz_offset_minutes: i64,
    /// Thread records as JSON objects: id, providerId,
    /// modelId, modelFile, createdMs, updatedMs, and
    /// messages as {role, tsMs} objects (no text).
    pub threads: Vec<Value>,
    /// Run records as JSON objects, exactly as the run
    /// store holds them.
    pub records: Vec<Value>,
}

/// One period's figures, as the screen renders them.
/// Token and cost totals carry a `known` flag: when no
/// run record in the window carries a task budget, the
/// totals are unknown (plain chats record no usage), and
/// the screen shows Unavailable instead of a zero dressed
/// as data.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageReport {
    /// The period key: today, week, month, or lifetime.
    pub period: String,
    /// The period label in the original's words.
    pub period_label: String,
    /// Window start in ms (0 for Lifetime).
    pub since_ms: i64,
    /// Window end in ms (exclusive; i64::MAX for Lifetime).
    pub until_ms: i64,
    /// True when the window holds any thread or run activity.
    pub has_data: bool,
    /// Distinct threads with a message in the window.
    pub sessions: u64,
    /// User-role messages in the window.
    pub turns: u64,
    /// All messages in the window.
    pub messages: u64,
    /// Run records started in the window.
    pub runs: u64,
    /// Sum of stepsUsed over those runs.
    pub steps: u64,
    /// Sum of durationMs over those runs.
    pub run_time_ms: u64,
    /// Sum of taskBudget.used_tokens over runs in the
    /// window that carry a task budget.
    pub tokens: u64,
    /// True when at least one run in the window carries
    /// a task budget, so `tokens` is a real total.
    pub tokens_known: bool,
    /// Sum of taskBudget.used_cost_usd over the same runs.
    pub cost_usd: f64,
    /// True under the same condition as `tokens_known`.
    pub cost_known: bool,
    /// By-model rows, busiest first, capped by the named
    /// setting; `models_omitted` counts the folded rows.
    pub models: Vec<ModelRow>,
    /// By-model rows folded past the cap.
    pub models_omitted: u64,
    /// The figures this screen cannot source from our
    /// records, named so the screen can say so plainly.
    pub gaps: Vec<String>,
}

/// One by-model row: a thread group keyed by its
/// provider and model fields, with the run figures of
/// its threads joined through the run records'
/// threadId.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelRow {
    /// The thread's providerId, or "Local" when empty.
    pub provider: String,
    /// The thread's modelId, else its modelFile, else a
    /// plain unspecified label.
    pub model: String,
    /// Threads in this group with a message in the window.
    pub sessions: u64,
    /// User-role messages in this group in the window.
    pub turns: u64,
    /// All messages in this group in the window.
    pub messages: u64,
    /// Run records of this group's threads in the window.
    pub runs: u64,
    /// Task budget tokens of those runs.
    pub tokens: u64,
    /// Task budget estimated cost of those runs.
    pub cost_usd: f64,
    /// True when any of those runs carries a task budget.
    pub tokens_known: bool,
}

impl UsageReport {
    /// The report as the JSON document the shell renders.
    pub fn to_json(&self) -> Value {
        let models: Vec<Value> = self
            .models
            .iter()
            .map(|m| {
                serde_json::json!({
                    "provider": m.provider,
                    "model": m.model,
                    "sessions": m.sessions,
                    "turns": m.turns,
                    "messages": m.messages,
                    "runs": m.runs,
                    "tokens": m.tokens,
                    "costUsd": m.cost_usd,
                    "tokensKnown": m.tokens_known,
                })
            })
            .collect();
        serde_json::json!({
            "period": self.period,
            "periodLabel": self.period_label,
            "sinceMs": self.since_ms,
            "untilMs": self.until_ms,
            "hasData": self.has_data,
            "sessions": self.sessions,
            "turns": self.turns,
            "messages": self.messages,
            "runs": self.runs,
            "steps": self.steps,
            "runTimeMs": self.run_time_ms,
            "tokens": self.tokens,
            "tokensKnown": self.tokens_known,
            "costUsd": self.cost_usd,
            "costKnown": self.cost_known,
            "models": models,
            "modelsOmitted": self.models_omitted,
            "gaps": self.gaps,
        })
    }
}
