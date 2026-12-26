//! Step-level transient retry with backoff, NG14: the
//! original's RetryPolicy.kt (which failures are worth
//! another attempt, and how long to wait) plus the
//! StreamRetrier.kt verdict shape (when a retry may fire,
//! and what a terminal failure reports). The session owns
//! the loop; this module owns the decisions, so every rule
//! is testable without a session.
//!
//! A retry here is a wait, never a deadline: nothing in
//! this module can end a run, it only says "wait this
//! long and try the same step again" or "this failure is
//! terminal", plus whether the terminal failure would
//! have been retryable (the paused card's Continue offer
//! reads that, as in the original).

use pa_config::Settings;

/// The normalized free rate-limit code, the key of the
/// slow path (mirrors core/16-cloud-brain's RATE_CODE;
/// the shell's normalization stamps it into error_code).
pub const FREE_RATE_CODE: &str = "harness_free_rate_limited";
/// The normalized free quota code: retryable = false by
/// construction, so it never enters either path.
pub const FREE_QUOTA_CODE: &str = "harness_free_quota_exhausted";

/// HTTP codes worth another attempt: request timeout,
/// rate limit, and server errors. Exactly the original's
/// set.
pub fn is_retryable_code(code: u32) -> bool {
    code == 408 || code == 429 || (500..=599).contains(&code)
}

/// The transient message wordings of the original's
/// regex, matched case-insensitively:
/// `overloaded|rate.?limit|timeout|timed out|temporarily|
/// try again|connection reset|connection refused|
/// ECONNRESET|socket closed|JSON error injected into SSE
/// stream`. The `rate.?limit` arm accepts "rate limit",
/// "rate-limit", and "ratelimit".
pub fn message_is_transient(message: &str) -> bool {
    let m = message.to_lowercase();
    if m.contains("overloaded")
        || m.contains("timeout")
        || m.contains("timed out")
        || m.contains("temporarily")
        || m.contains("try again")
        || m.contains("connection reset")
        || m.contains("connection refused")
        || m.contains("econnreset")
        || m.contains("socket closed")
        || m.contains("json error injected into sse stream")
    {
        return true;
    }
    m.contains("rate limit") || m.contains("rate-limit") || m.contains("ratelimit")
}

/// Whether one failure is retryable at all, ignoring caps
/// and output. Precedence, the original's order: an
/// explicit status code wins and is judged by
/// [`is_retryable_code`] (so an HTTP 400 arriving as a
/// transport-flavored error still does not retry); with
/// no status, a transport failure (the door could not be
/// reached, the stream dropped) is retryable outright;
/// otherwise the message must match the transient
/// wordings.
pub fn is_retryable(status_code: Option<u32>, transport_failure: bool, message: &str) -> bool {
    if let Some(code) = status_code {
        return is_retryable_code(code);
    }
    if transport_failure {
        return true;
    }
    message_is_transient(message)
}

/// True when the failure words are the stall guard's: a
/// stream silent for the whole window. Stall failures
/// route into this same policy (KNOWN GAP 18 owns the
/// guard itself; NG14 owns the routing contract), except
/// on self-hosted doors, where resending only restarts
/// prompt processing, so a stall there is final.
pub fn is_stall_message(message: &str) -> bool {
    message.starts_with("Stream stalled - no data received for")
}

/// The stall failure message, the original's format:
/// `"Stream stalled - no data received for X (timed out)"`
/// with X as whole seconds under a minute, else minutes
/// and seconds (`"2m 5s"` style is the original's
/// formatStall shape for longer windows: whole minutes
/// plus the remaining seconds when non-zero).
pub fn stall_message(silent_ms: u64) -> String {
    let secs = silent_ms / 1000;
    let human = if secs < 60 {
        format!("{secs}s")
    } else if secs.is_multiple_of(60) {
        format!("{}m", secs / 60)
    } else {
        format!("{}m {}s", secs / 60, secs % 60)
    };
    format!("Stream stalled - no data received for {human} (timed out)")
}

/// The normal-path delay for a 1-based attempt:
/// base shifted by attempt-1 (exponent clamped 0..4),
/// with jitter of +/- the settings' jitter fraction.
/// `jitter_unit` is the caller's random draw in
/// `-1.0..=1.0`, injected so tests are exact.
pub fn delay_ms(settings: &Settings, attempt: u32, jitter_unit: f64) -> u64 {
    let exp = attempt.saturating_sub(1).min(4);
    let base = settings.retry_base_delay_ms.saturating_mul(1u64 << exp);
    let jitter =
        (base as f64 * settings.retry_jitter_fraction * jitter_unit.clamp(-1.0, 1.0)) as i64;
    (base as i64 + jitter).max(0) as u64
}

/// The free-path delay for a 1-based attempt: the fixed
/// ladder entry (the last entry repeats past the ladder),
/// raised to the door's Retry-After when that is larger,
/// with the Retry-After itself capped at the settings'
/// free-path max delay.
pub fn free_rate_delay_ms(
    settings: &Settings,
    attempt: u32,
    retry_after_seconds: Option<u64>,
) -> u64 {
    let ladder = &settings.retry_free_rate_delays_ms;
    let planned = if ladder.is_empty() {
        0
    } else {
        let idx = (attempt.saturating_sub(1) as usize).min(ladder.len() - 1);
        ladder[idx]
    };
    let cap_seconds = settings.retry_free_rate_max_delay_ms / 1000;
    let asked = retry_after_seconds
        .filter(|s| *s > 0)
        .map(|s| s.min(cap_seconds) * 1000)
        .unwrap_or(0);
    planned.max(asked)
}

/// Everything the retrier verdict looks at for one failed
/// step outcome.
#[derive(Debug, Clone)]
pub struct RetryInput {
    /// Retries allowed by the call site: false for
    /// local-model runs and router-managed fallback runs.
    pub allow_retries: bool,
    /// The failure's own retryable flag: Some(false)
    /// vetoes retry outright (the free-quota case).
    pub retryable_flag: Option<bool>,
    /// Numeric HTTP status, when the door reported one.
    pub status_code: Option<u32>,
    /// The failure was a transport failure with no HTTP
    /// status (unreachable door, dropped stream).
    pub transport_failure: bool,
    /// Stable machine error code, or "".
    pub error_code: String,
    /// The door's own error words, or "".
    pub error_message: String,
    /// The attempt produced output: any text, thinking,
    /// or tool calls. Any output makes a failure terminal.
    pub has_output: bool,
    /// Retries already spent on this step.
    pub retries_used: u32,
    /// The door's Retry-After, in seconds, when reported.
    pub retry_after_seconds: Option<u64>,
    /// The step's door is self-hosted (localhost or LAN):
    /// a stall failure is final there.
    pub self_hosted: bool,
}

/// The retrier's verdict for one failed step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryVerdict {
    /// Run the same step again after `delay_ms`; this is
    /// retry number `attempt` (1-based). `reason` is the
    /// announcement text, already truncated per the path.
    Retry {
        /// 1-based retry number.
        attempt: u32,
        /// How long to wait before the attempt.
        delay_ms: u64,
        /// Announcement reason (truncated; first line only
        /// on the free-rate path).
        reason: String,
        /// The free rate-limit path took this retry.
        free_rate: bool,
    },
    /// The failure is terminal. `recoverable` says it
    /// would have been retryable ignoring the attempt cap
    /// and the output condition (the original's
    /// onTerminalFailure computation).
    Terminal {
        /// Retryable-but-for-cap/output, per the original.
        recoverable: bool,
    },
}

/// Judge one failed step outcome. `jitter_unit` is the
/// caller's random draw for the normal path (see
/// [`delay_ms`]).
pub fn verdict(settings: &Settings, input: &RetryInput, jitter_unit: f64) -> RetryVerdict {
    let free_rate = input.error_code == FREE_RATE_CODE;
    // Stall routing: a stall on a self-hosted door is
    // final even though its message names a timeout.
    let stall_blocked = input.self_hosted && is_stall_message(&input.error_message);
    let retryable_ignoring_cap = input.allow_retries
        && input.retryable_flag != Some(false)
        && !stall_blocked
        && is_retryable(
            input.status_code,
            input.transport_failure,
            &input.error_message,
        );
    let cap = if free_rate {
        settings.retry_free_rate_retries
    } else {
        settings.retry_max_retries
    };
    if retryable_ignoring_cap && !input.has_output && input.retries_used < cap {
        let attempt = input.retries_used + 1;
        let delay = if free_rate {
            free_rate_delay_ms(settings, attempt, input.retry_after_seconds)
        } else {
            delay_ms(settings, attempt, jitter_unit)
        };
        let reason = announce_reason(settings, &input.error_message, free_rate);
        RetryVerdict::Retry {
            attempt,
            delay_ms: delay,
            reason,
            free_rate,
        }
    } else {
        RetryVerdict::Terminal {
            recoverable: retryable_ignoring_cap,
        }
    }
}

/// The announcement reason: the failure's words truncated
/// to the settings' character cap; on the free-rate path
/// only the first line (the free notice already counts
/// down, per the original).
pub fn announce_reason(settings: &Settings, message: &str, free_rate: bool) -> String {
    let text = if free_rate {
        message.lines().next().unwrap_or("")
    } else {
        message
    };
    let cap = settings.retry_reason_max_chars as usize;
    if text.chars().count() <= cap {
        text.to_owned()
    } else {
        text.chars().take(cap).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    fn input() -> RetryInput {
        RetryInput {
            allow_retries: true,
            retryable_flag: None,
            status_code: Some(500),
            transport_failure: false,
            error_code: "server_error".to_owned(),
            error_message: "the door had a problem".to_owned(),
            has_output: false,
            retries_used: 0,
            retry_after_seconds: None,
            self_hosted: false,
        }
    }

    #[test]
    fn retryable_codes_are_exactly_the_original_set() {
        for code in [408, 429, 500, 502, 599] {
            assert!(is_retryable_code(code), "{code}");
        }
        for code in [200, 400, 401, 403, 404, 422, 600] {
            assert!(!is_retryable_code(code), "{code}");
        }
    }

    #[test]
    fn explicit_status_wins_over_transport_and_message() {
        // A 400 that arrived as a transport-flavored error
        // must not retry.
        assert!(!is_retryable(Some(400), true, "timeout overloaded"));
        assert!(is_retryable(Some(503), false, "bad request"));
    }

    #[test]
    fn transport_without_status_retries_and_message_is_the_last_resort() {
        assert!(is_retryable(None, true, "whatever happened"));
        assert!(is_retryable(None, false, "Service temporarily unavailable"));
        assert!(is_retryable(None, false, "connection reset by peer"));
        assert!(is_retryable(
            None,
            false,
            "JSON error injected into SSE stream"
        ));
        assert!(!is_retryable(None, false, "invalid api key"));
    }

    #[test]
    fn normal_delays_double_with_jitter_band() {
        let s = settings();
        assert_eq!(delay_ms(&s, 1, 0.0), 1000);
        assert_eq!(delay_ms(&s, 2, 0.0), 2000);
        assert_eq!(delay_ms(&s, 3, 0.0), 4000);
        assert_eq!(delay_ms(&s, 1, 1.0), 1300);
        assert_eq!(delay_ms(&s, 1, -1.0), 700);
        assert_eq!(delay_ms(&s, 3, 1.0), 5200);
    }

    #[test]
    fn free_ladder_and_retry_after_raise_with_cap() {
        let s = settings();
        assert_eq!(free_rate_delay_ms(&s, 1, None), 2000);
        assert_eq!(free_rate_delay_ms(&s, 4, None), 12000);
        assert_eq!(free_rate_delay_ms(&s, 6, None), 20000);
        assert_eq!(free_rate_delay_ms(&s, 9, None), 20000);
        // Retry-After larger than planned wins, capped at 30s.
        assert_eq!(free_rate_delay_ms(&s, 1, Some(25)), 25000);
        assert_eq!(free_rate_delay_ms(&s, 1, Some(90)), 30000);
        assert_eq!(free_rate_delay_ms(&s, 3, Some(2)), 8000);
    }

    #[test]
    fn verdict_retries_three_times_then_terminal_recoverable() {
        let s = settings();
        let mut i = input();
        for want_attempt in 1..=3 {
            match verdict(&s, &i, 0.0) {
                RetryVerdict::Retry {
                    attempt, delay_ms, ..
                } => {
                    assert_eq!(attempt, want_attempt);
                    assert_eq!(delay_ms, 1000u64 << (want_attempt - 1));
                }
                other => panic!("expected retry, got {other:?}"),
            }
            i.retries_used += 1;
        }
        match verdict(&s, &i, 0.0) {
            RetryVerdict::Terminal { recoverable } => assert!(recoverable),
            other => panic!("expected terminal, got {other:?}"),
        }
    }

    #[test]
    fn output_and_veto_and_opt_out_each_block_retry() {
        let s = settings();
        let mut i = input();
        i.has_output = true;
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: true }
        );
        let mut i = input();
        i.retryable_flag = Some(false);
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: false }
        );
        let mut i = input();
        i.allow_retries = false;
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: false }
        );
        let mut i = input();
        i.status_code = Some(400);
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: false }
        );
    }

    #[test]
    fn free_rate_path_uses_ladder_and_first_line_reason() {
        let s = settings();
        let mut i = input();
        i.error_code = FREE_RATE_CODE.to_owned();
        i.error_message =
            "Harness free models are temporarily rate limited.\nTry again in 25 seconds."
                .to_owned();
        i.status_code = Some(429);
        i.retry_after_seconds = Some(25);
        match verdict(&s, &i, 0.0) {
            RetryVerdict::Retry {
                attempt,
                delay_ms,
                reason,
                free_rate,
            } => {
                assert_eq!(attempt, 1);
                assert!(free_rate);
                assert_eq!(delay_ms, 25000);
                assert_eq!(reason, "Harness free models are temporarily rate limited.");
            }
            other => panic!("expected retry, got {other:?}"),
        }
        // Six retries on this path, not three.
        i.retry_after_seconds = None;
        i.retries_used = 5;
        assert!(matches!(verdict(&s, &i, 0.0), RetryVerdict::Retry { .. }));
        i.retries_used = 6;
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: true }
        );
    }

    #[test]
    fn quota_code_never_retries_because_the_flag_vetoes() {
        let s = settings();
        let mut i = input();
        i.error_code = FREE_QUOTA_CODE.to_owned();
        i.retryable_flag = Some(false);
        i.status_code = Some(429);
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: false }
        );
    }

    #[test]
    fn stall_routes_in_except_on_self_hosted_doors() {
        let s = settings();
        let mut i = input();
        i.status_code = None;
        i.error_message = stall_message(900_000);
        assert!(matches!(verdict(&s, &i, 0.0), RetryVerdict::Retry { .. }));
        i.self_hosted = true;
        assert_eq!(
            verdict(&s, &i, 0.0),
            RetryVerdict::Terminal { recoverable: false }
        );
        assert_eq!(
            stall_message(45_000),
            "Stream stalled - no data received for 45s (timed out)"
        );
        assert_eq!(
            stall_message(900_000),
            "Stream stalled - no data received for 15m (timed out)"
        );
    }

    #[test]
    fn reason_truncates_at_the_named_cap() {
        let s = settings();
        let long = "x".repeat(250);
        assert_eq!(announce_reason(&s, &long, false).chars().count(), 200);
        assert_eq!(announce_reason(&s, "short", false), "short");
    }
}
