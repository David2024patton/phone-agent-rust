//! Task-level budgets (NG15): the per-task limits record,
//! the shared usage counters, and the check that pauses a
//! run when a limit is reached. This is the Rust shape of
//! the original's TaskLimits, TaskBudget, and TaskPaused
//! (TaskControl.kt).
//!
//! Part 1 (0.36.31) enforces the token budget and the
//! minute (active time) budget. The cost fields are part
//! of the record from birth: limits carry `cost_usd`,
//! usage carries `used_cost_usd`, and `add` prices a step
//! when a price is supplied.
//!
//! Part 2 (0.36.40) feeds it prices: the session prices
//! every reported usage split through the ModelPrices
//! port in core/16-cloud-brain (catalog first, static
//! rate table second, name heuristics third, local models
//! at zero, DeepSeek off-peak halving) and passes the
//! estimate to `add`, so the cost counter moves with real
//! usage and the cost check below pauses the run with
//! the same plain reason as the other two limits. A
//! report with no usage split passes None and moves only
//! the token counter.
//!
//! David's reconciliation, recorded in DRIFT-0.36.31:
//! budgets default OFF (every limit 0, meaning unlimited)
//! and are set by the user per task. A budget that trips
//! ends the run segment in the Paused state with the
//! plain named reason on the record; that is the budget
//! doing its job, not a hidden clock killing a run. No
//! other timer in this module stops anything.

use std::time::Instant;

use serde_json::Value;

/// The three verbatim pause reasons, in check order.
pub const REASON_TOKEN: &str = "Token limit reached";
/// The cost pause reason (part 2 enforces it once prices land).
pub const REASON_COST: &str = "Estimated cost limit reached";
/// The time pause reason.
pub const REASON_TIME: &str = "Time limit reached";

/// One task's limits. Zero means unlimited for each field,
/// so the default record is budgets off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaskLimits {
    /// Total tokens for the whole task, 0 = unlimited.
    pub tokens: u64,
    /// Estimated cost ceiling in USD, 0.0 = unlimited.
    /// Carried and checked; part 1 feeds it no prices.
    pub cost_usd: f64,
    /// Active minutes for the whole task, 0 = unlimited.
    pub minutes: u64,
}

impl Default for TaskLimits {
    fn default() -> Self {
        TaskLimits {
            tokens: 0,
            cost_usd: 0.0,
            minutes: 0,
        }
    }
}

impl TaskLimits {
    /// Validate against the original's rules: tokens >= 0
    /// (structural for u64), cost finite and >= 0, minutes
    /// in 0..=max_minutes (the named settings cap, one year
    /// at the original's 525600). Returns a plain-words
    /// refusal naming the bad field.
    pub fn validate(&self, max_minutes: u64) -> Result<(), String> {
        if !self.cost_usd.is_finite() || self.cost_usd < 0.0 {
            return Err(format!(
                "the task cost limit must be a finite number at or above 0, not {}",
                self.cost_usd
            ));
        }
        if self.minutes > max_minutes {
            return Err(format!(
                "the task time limit of {} minutes is over the most allowed, {max_minutes} minutes",
                self.minutes
            ));
        }
        Ok(())
    }

    /// True when every limit is 0: budgets off.
    pub fn is_off(&self) -> bool {
        self.tokens == 0 && self.cost_usd == 0.0 && self.minutes == 0
    }

    /// The limits as a JSON object for the task record.
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "tokens": self.tokens,
            "cost_usd": self.cost_usd,
            "minutes": self.minutes,
        })
    }

    /// Read limits from a record object. Absent or malformed
    /// fields read as 0 (unlimited), so a record written
    /// before budgets existed loads with budgets off.
    pub fn from_json(v: &Value) -> TaskLimits {
        TaskLimits {
            tokens: v.get("tokens").and_then(|x| x.as_u64()).unwrap_or(0),
            cost_usd: v.get("cost_usd").and_then(|x| x.as_f64()).unwrap_or(0.0),
            minutes: v.get("minutes").and_then(|x| x.as_u64()).unwrap_or(0),
        }
    }
}

/// The shared budget for one task: one counter set the
/// parent run, compaction, and any subagent all add to and
/// check against. Elapsed is active run time: the prior
/// segments' elapsed (seeded on resume) plus this
/// segment's time since construction, never the wall-clock
/// age of the chat.
#[derive(Debug)]
pub struct TaskBudget {
    limits: TaskLimits,
    used_tokens: u64,
    used_cost_usd: f64,
    prior_elapsed_ms: u64,
    segment_started: Instant,
    /// The reason the budget last tripped with, or empty.
    /// The session reads it when a pause lands so the
    /// record carries the reason even when the pause is
    /// delivered through the held-action path.
    tripped_reason: String,
}

impl TaskBudget {
    /// Build a budget from a task's limits and its already
    /// used values (zeroed for a fresh run, kept on resume).
    pub fn new(
        limits: TaskLimits,
        used_tokens: u64,
        used_cost_usd: f64,
        prior_elapsed_ms: u64,
    ) -> TaskBudget {
        TaskBudget {
            limits,
            used_tokens,
            used_cost_usd: if used_cost_usd.is_finite() && used_cost_usd > 0.0 {
                used_cost_usd
            } else {
                0.0
            },
            prior_elapsed_ms,
            segment_started: Instant::now(),
            tripped_reason: String::new(),
        }
    }

    /// Budgets off: no limits, no usage.
    pub fn off() -> TaskBudget {
        TaskBudget::new(TaskLimits::default(), 0, 0.0, 0)
    }

    /// The task's limits.
    pub fn limits(&self) -> TaskLimits {
        self.limits
    }

    /// Replace the limits (the resume remedy: the user
    /// raised a reached limit, then resumed).
    pub fn set_limits(&mut self, limits: TaskLimits) {
        self.limits = limits;
    }

    /// Add one usage event: input plus output tokens, and
    /// the priced cost when a price is known. A report
    /// with no usage split passes `None`, so the token
    /// counter moves and the cost counter does not.
    pub fn add(&mut self, input_tokens: u64, output_tokens: u64, dollars: Option<f64>) {
        self.used_tokens = self
            .used_tokens
            .saturating_add(input_tokens)
            .saturating_add(output_tokens);
        if let Some(d) = dollars {
            if d.is_finite() && d > 0.0 {
                self.used_cost_usd += d;
            }
        }
    }

    /// Elapsed active milliseconds: prior segments plus
    /// this segment so far.
    pub fn elapsed_ms(&self) -> u64 {
        self.prior_elapsed_ms
            .saturating_add(self.segment_started.elapsed().as_millis() as u64)
    }

    /// The usage triple: (tokens, cost USD, elapsed ms).
    pub fn usage(&self) -> (u64, f64, u64) {
        (self.used_tokens, self.used_cost_usd, self.elapsed_ms())
    }

    /// Check the limits in the original's priority order
    /// (token, then cost, then time), each compared with
    /// >=. Returns the verbatim pause reason when a limit
    /// is reached, and remembers it on the budget.
    pub fn check(&mut self) -> Option<&'static str> {
        let (tokens, cost, elapsed) = self.usage();
        let reason = if self.limits.tokens > 0 && tokens >= self.limits.tokens {
            Some(REASON_TOKEN)
        } else if self.limits.cost_usd > 0.0 && cost >= self.limits.cost_usd {
            Some(REASON_COST)
        } else if self.limits.minutes > 0 && elapsed >= self.limits.minutes.saturating_mul(60_000) {
            Some(REASON_TIME)
        } else {
            None
        };
        self.tripped_reason = reason.unwrap_or("").to_owned();
        reason
    }

    /// The reason from the most recent check, or "".
    pub fn tripped_reason(&self) -> &str {
        &self.tripped_reason
    }

    /// The full budget record as JSON: limits, used tokens,
    /// used cost, elapsed ms, and the trip reason when one
    /// stands. This object is what the checkpoint and the
    /// run record persist, so a resumed run keeps its spent
    /// totals.
    pub fn record_json(&self) -> Value {
        let (tokens, cost, elapsed) = self.usage();
        serde_json::json!({
            "limits": self.limits.to_json(),
            "used_tokens": tokens,
            "used_cost_usd": cost,
            "elapsed_ms": elapsed,
            "reason": self.tripped_reason,
        })
    }

    /// Seed values from a persisted record object: (limits,
    /// used tokens, used cost, elapsed ms). Absent fields
    /// read as the off defaults.
    pub fn seed_from_json(v: &Value) -> (TaskLimits, u64, f64, u64) {
        let limits = v
            .get("limits")
            .map(TaskLimits::from_json)
            .unwrap_or_default();
        let used_tokens = v.get("used_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
        let used_cost = v
            .get("used_cost_usd")
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        let elapsed = v.get("elapsed_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        (limits, used_tokens, used_cost, elapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(tokens: u64, cost: f64, minutes: u64) -> TaskLimits {
        TaskLimits {
            tokens,
            cost_usd: cost,
            minutes,
        }
    }

    #[test]
    fn defaults_are_off_and_never_trip() {
        let mut b = TaskBudget::off();
        b.add(1_000_000, 1_000_000, Some(50.0));
        assert_eq!(b.check(), None);
        assert!(TaskLimits::default().is_off());
    }

    #[test]
    fn token_limit_trips_at_the_limit_with_the_verbatim_reason() {
        let mut b = TaskBudget::new(limits(100, 0.0, 0), 0, 0.0, 0);
        b.add(60, 39, None);
        assert_eq!(b.check(), None);
        b.add(1, 0, None);
        assert_eq!(b.check(), Some(REASON_TOKEN));
        assert_eq!(b.tripped_reason(), "Token limit reached");
    }

    #[test]
    fn check_order_is_token_then_cost_then_time() {
        // All three reached: token wins.
        let mut b = TaskBudget::new(limits(10, 0.50, 1), 10, 0.75, 60_000);
        assert_eq!(b.check(), Some(REASON_TOKEN));
        // Token clear, cost and time reached: cost wins.
        let mut b = TaskBudget::new(limits(0, 0.50, 1), 10, 0.75, 60_000);
        assert_eq!(b.check(), Some(REASON_COST));
        // Only time reached.
        let mut b = TaskBudget::new(limits(0, 0.0, 1), 10, 0.0, 60_000);
        assert_eq!(b.check(), Some(REASON_TIME));
        // Just under each: nothing trips.
        let mut b = TaskBudget::new(limits(11, 0.80, 2), 10, 0.75, 60_000);
        assert_eq!(b.check(), None);
    }

    #[test]
    fn cost_adds_only_when_priced() {
        let mut b = TaskBudget::new(limits(0, 1.0, 0), 0, 0.0, 0);
        b.add(10, 5, None);
        assert_eq!(b.usage().1, 0.0);
        b.add(10, 5, Some(0.25));
        assert_eq!(b.usage().0, 30);
        assert!((b.usage().1 - 0.25).abs() < 1e-9);
        assert_eq!(b.check(), None);
        b.add(0, 0, Some(0.75));
        assert_eq!(b.check(), Some(REASON_COST));
    }

    #[test]
    fn elapsed_is_prior_plus_segment_and_record_round_trips() {
        let mut b = TaskBudget::new(limits(500, 2.50, 30), 120, 0.5, 90_000);
        b.add(30, 10, Some(0.25));
        let record = b.record_json();
        assert_eq!(record["used_tokens"], 160);
        assert!((record["used_cost_usd"].as_f64().unwrap() - 0.75).abs() < 1e-9);
        assert!(record["elapsed_ms"].as_u64().unwrap() >= 90_000);
        let (lim, tokens, cost, elapsed) = TaskBudget::seed_from_json(&record);
        assert_eq!(lim, limits(500, 2.50, 30));
        assert_eq!(tokens, 160);
        assert!((cost - 0.75).abs() < 1e-9);
        assert!(elapsed >= 90_000);
        // A resumed budget seeded from the record keeps the
        // spent totals and trips on the kept count.
        let mut resumed = TaskBudget::new(lim, tokens, cost, elapsed);
        resumed.add(340, 0, None);
        assert_eq!(resumed.check(), Some(REASON_TOKEN));
    }

    #[test]
    fn validation_matches_the_original_rules() {
        assert!(limits(0, 0.0, 525_600).validate(525_600).is_ok());
        assert!(limits(0, 0.0, 525_601).validate(525_600).is_err());
        assert!(limits(0, -1.0, 0).validate(525_600).is_err());
        assert!(limits(0, f64::NAN, 0).validate(525_600).is_err());
        assert!(limits(0, f64::INFINITY, 0).validate(525_600).is_err());
    }

    #[test]
    fn old_records_load_with_budgets_off() {
        let (lim, tokens, cost, elapsed) = TaskBudget::seed_from_json(&serde_json::json!({}));
        assert!(lim.is_off());
        assert_eq!((tokens, elapsed), (0, 0));
        assert_eq!(cost, 0.0);
        assert_eq!(
            TaskLimits::from_json(&serde_json::json!({})),
            TaskLimits::default()
        );
    }
}
