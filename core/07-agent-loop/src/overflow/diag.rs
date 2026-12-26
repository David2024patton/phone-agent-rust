//! The overflow module's diagnostic seam: the telemetry
//! pulse name its recoveries ride and the plain-words
//! log lines the session records for each verdict, so a
//! recovery, a refusal to recover, and a learned window
//! can all be pulled back out of the run record and the
//! Beacon collector after the fact. Debugging and
//! telemetry are built in from birth, per David's rule:
//! no overflow verdict passes in silence.

/// The telemetry pulse emitted once per overflow
/// recovery. Pulses ride to our own collector only
/// (pulse_url in settings, system name Beacon) and
/// carry no chat content, only the event name.
pub const PULSE_OVERFLOW_RECOVERED: &str = "agent_overflow_recovered";

/// The line recorded when a recovery learns a window.
pub fn learned_line(key: &str, learned: u64, budget_limit: u64) -> String {
    format!(
        "overflow learning: the door named a window of {learned} tokens for {key}; the run budget is now {budget_limit} tokens and the learned window is persisted before compacting"
    )
}

/// The line recorded when a recovery learns no window
/// (the error named none, or none smaller than the
/// budget): the run still compacts and retries.
pub fn no_learned_line(key: &str) -> String {
    format!(
        "overflow learning: the door named no smaller window for {key}; compacting and sending again at the current budget"
    )
}

/// The line recorded when the door's own count of the
/// rejected request ran ahead of the loop's estimate
/// and the estimate scale grew.
pub fn scale_line(counted: u64, estimated: u64, scale: f64) -> String {
    format!(
        "overflow learning: the door counted {counted} tokens for the rejected request against the loop estimate of {estimated}; the estimate scale is now {scale:.2} and the compaction trigger moves down to match"
    )
}

/// The line recorded when a run has used every
/// recovery and another overflow lands: the run fails.
pub fn capped_line(max_recoveries: u32) -> String {
    format!(
        "overflow learning: the run has already recovered {max_recoveries} time(s) from overflow rejections, so this one fails the run"
    )
}

/// The line recorded when an overflow arrives after
/// response output already started: the original never
/// recovers then, because the user has already seen
/// part of the answer.
pub fn output_started_line() -> String {
    "overflow learning: the rejection arrived after response output had started, so the run does not compact and retry".to_owned()
}

/// The line recorded when an overflow arrives with
/// nothing older to compact.
pub fn nothing_to_compact_line() -> String {
    "overflow learning: the rejection arrived with nothing older to compact, so the run does not compact and retry".to_owned()
}
