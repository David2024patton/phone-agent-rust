//! The outcome of one attempt, as the shell reports it,
//! and the router's reading of what kind of outcome it was.

use serde::Deserialize;

/// What the shell tells the router after an attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The attempt produced a full reply.
    pub ok: bool,
    /// The classifier's stable code ("quota", "rate_limited",
    /// "bad_key", "refused", ...), or "" when there is none.
    pub code: String,
    /// Plain-words message, shown as-is when the turn fails.
    pub message: String,
    /// The door produced at least one reply token before the
    /// outcome. A failure after this point is mid-stream and
    /// is never switched or resent.
    pub got_first_token: bool,
    /// Milliseconds to the first token, when measured.
    pub first_token_ms: u64,
}

/// The wire shape of one outcome report, camelCase keys.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct OutcomeWire {
    ok: bool,
    code: String,
    message: String,
    got_first_token: bool,
    first_token_ms: u64,
}

impl From<OutcomeWire> for Outcome {
    fn from(w: OutcomeWire) -> Self {
        Self {
            ok: w.ok,
            code: w.code,
            message: w.message,
            got_first_token: w.got_first_token,
            first_token_ms: w.first_token_ms,
        }
    }
}

/// Parse one outcome report. Returns `None` when the JSON
/// cannot be read at all; the caller treats that as a plain
/// failure and says so in the trail.
pub fn parse_outcome(json: &str) -> Option<Outcome> {
    let wire: OutcomeWire = serde_json::from_str(json).ok()?;
    Some(wire.into())
}

/// Which rule of the router an outcome falls under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    /// Full reply: the turn is done.
    Served,
    /// Failed after the first token: never switch, never
    /// resend a partial reply.
    MidStream,
    /// No first token inside the named timeout: the door is
    /// slow; back it off and switch.
    FirstTokenTimeout,
    /// The free plan is used up: the whole provider is out
    /// for the session; switch at once, never retry.
    Quota,
    /// Ordinary rate limit: bounded same-door retries first.
    RateLimited,
    /// The door refused the content itself: fail at once.
    Refused,
    /// Any other failure before the first token: switch.
    Failure,
}

/// Read an outcome into its kind.
///
/// Order matters: a served turn outranks everything, a
/// failure after the first token is mid-stream whatever its
/// code says, and a rate limit whose own words say "quota"
/// is quota exhaustion, not an ordinary rate limit.
pub fn kind_of(outcome: &Outcome) -> OutcomeKind {
    if outcome.ok {
        return OutcomeKind::Served;
    }
    if outcome.got_first_token {
        return OutcomeKind::MidStream;
    }
    match outcome.code.as_str() {
        "first_token_timeout" => OutcomeKind::FirstTokenTimeout,
        "quota" => OutcomeKind::Quota,
        "rate_limited" => {
            if outcome.message.to_lowercase().contains("quota") {
                OutcomeKind::Quota
            } else {
                OutcomeKind::RateLimited
            }
        }
        "refused" => OutcomeKind::Refused,
        _ => OutcomeKind::Failure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(code: &str, message: &str, got_first_token: bool) -> Outcome {
        Outcome {
            ok: false,
            code: code.to_owned(),
            message: message.to_owned(),
            got_first_token,
            first_token_ms: 0,
        }
    }

    #[test]
    fn parses_the_shells_outcome_shape() {
        let o = parse_outcome(
            r#"{"ok":false,"code":"rate_limited","message":"slow down","gotFirstToken":false,"firstTokenMs":0}"#,
        )
        .expect("valid JSON parses");
        assert_eq!(o.code, "rate_limited");
        assert!(!o.got_first_token);
        assert!(parse_outcome("nope").is_none());
    }

    #[test]
    fn kind_reading_follows_the_order() {
        let mut served = outcome("server_error", "", true);
        served.ok = true;
        assert_eq!(kind_of(&served), OutcomeKind::Served);
        // Mid-stream outranks the code, even a quota code.
        assert_eq!(kind_of(&outcome("quota", "", true)), OutcomeKind::MidStream);
        assert_eq!(
            kind_of(&outcome("first_token_timeout", "", false)),
            OutcomeKind::FirstTokenTimeout
        );
        assert_eq!(kind_of(&outcome("quota", "", false)), OutcomeKind::Quota);
        assert_eq!(
            kind_of(&outcome("rate_limited", "Your quota is gone", false)),
            OutcomeKind::Quota
        );
        assert_eq!(
            kind_of(&outcome("rate_limited", "QUOTA reached", false)),
            OutcomeKind::Quota
        );
        assert_eq!(
            kind_of(&outcome("rate_limited", "slow down", false)),
            OutcomeKind::RateLimited
        );
        assert_eq!(
            kind_of(&outcome("refused", "", false)),
            OutcomeKind::Refused
        );
        for code in [
            "server_error",
            "http_error",
            "bad_request",
            "unreachable",
            "no_provider",
            "request_failed",
            "load_failed",
            "bad_key",
            "something_new",
            "",
        ] {
            assert_eq!(
                kind_of(&outcome(code, "", false)),
                OutcomeKind::Failure,
                "{code}"
            );
        }
    }
}
