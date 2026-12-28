//! The Harness free-limit normalization, the original's
//! HarnessFreeLimit.kt shape: only the anonymous free
//! transport creates these codes. A failure is rewritten
//! only when its HTTP status is 429 or absent. A quota
//! result (the free allowance is used up) becomes
//! [`QUOTA_CODE`] with `retryable = false`, so it never
//! enters the retrier's free-rate path; a temporary limit
//! becomes [`RATE_CODE`] and keeps its retryable flag.

/// The normalized code for a used-up free allowance.
pub const QUOTA_CODE: &str = "harness_free_quota_exhausted";
/// The normalized code for a temporary free rate limit.
pub const RATE_CODE: &str = "harness_free_rate_limited";

const QUOTA_TITLE: &str = "Harness free quota limit has been exhausted.";
const RATE_TITLE: &str = "Harness free models are temporarily rate limited.";

/// Which kind of free limit a failure normalized to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeLimitKind {
    /// The allowance is used up; retrying cannot help yet.
    Quota,
    /// A short throttle window; the slow ladder applies.
    Temporary,
}

/// One normalized free-limit failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeLimit {
    /// Quota or temporary.
    pub kind: FreeLimitKind,
    /// The stable code: [`QUOTA_CODE`] or [`RATE_CODE`].
    pub code: &'static str,
    /// The friendly notice text, the original's wording.
    pub message: String,
    /// The Retry-After the failure carried, when any.
    pub retry_after_seconds: Option<u64>,
    /// False for quota (never retried), otherwise the
    /// failure's own flag carried through.
    pub retryable: Option<bool>,
}

/// True when the text carries the free-quota wordings of
/// the original's regex: `free-model (usage )limit
/// reached|exceeded`, `rate limit exceeded for free
/// models`, or `free-model` within 40 chars of `quota`
/// within 20 chars of `exhausted|exceeded`. Matched on
/// the lowercased text with the dash and space spellings
/// both accepted, as the original's `free[- ]model` does.
fn quota_text_matches(lower: &str) -> bool {
    let flat = lower.replace('-', " ");
    if flat.contains("rate limit exceeded for free models") {
        return true;
    }
    for stem in ["free model limit ", "free model usage limit "] {
        if let Some(rest) = flat.split(stem).nth(1) {
            if rest.starts_with("reached") || rest.starts_with("exceeded") {
                return true;
            }
        }
    }
    // free model .{0,40} quota .{0,20} (exhausted|exceeded)
    if let Some(start) = flat.find("free model") {
        let after = &flat[start + "free model".len()..];
        // The window is measured from the stem: search the
        // first 40 chars for "quota", then 20 for the verb.
        let window: String = after.chars().take(40).collect();
        if let Some(q) = window.find("quota") {
            let tail: String = window[q + "quota".len()..].chars().take(20).collect();
            if tail.contains("exhausted") || tail.contains("exceeded") {
                return true;
            }
        }
    }
    false
}

/// Normalize one failure, or `None` when it is not a
/// free-limit failure at all. `status` is the HTTP status
/// when known; `error_code` is the door's own code (the
/// pre-normalization one, for example the classify code
/// or a body code like `PROMOTION_MODEL_LIMIT_REACHED`);
/// `retryable` is the failure's own flag when it set one.
pub fn normalize(
    status: Option<u32>,
    error_code: &str,
    message: &str,
    retry_after_seconds: Option<u64>,
    retryable: Option<bool>,
) -> Option<FreeLimit> {
    // A known non-429 status is never rewritten.
    if let Some(s) = status {
        if s != 429 {
            return None;
        }
    }
    let lower = message.to_lowercase();
    let quota = error_code.eq_ignore_ascii_case("PROMOTION_MODEL_LIMIT_REACHED")
        || error_code == QUOTA_CODE
        || quota_text_matches(&lower);
    if !quota && status != Some(429) {
        return None;
    }
    let kind = if quota {
        FreeLimitKind::Quota
    } else {
        FreeLimitKind::Temporary
    };
    let mut text = if quota { QUOTA_TITLE } else { RATE_TITLE }.to_owned();
    if let Some(seconds) = retry_after_seconds {
        text.push_str(&format!("\nTry again in {seconds} seconds."));
    }
    text.push_str(if quota {
        "\nThe free allowance renews over an hourly window. Please wait for it to reset, or switch providers to continue."
    } else {
        "\nPlease try again shortly, or switch providers to continue."
    });
    Some(FreeLimit {
        kind,
        code: if quota { QUOTA_CODE } else { RATE_CODE },
        message: text,
        retry_after_seconds,
        retryable: if quota { Some(false) } else { retryable },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_wordings_normalize_to_quota_code_not_retryable() {
        for msg in [
            "Free-model limit reached for this model",
            "free model usage limit exceeded",
            "Rate limit exceeded for free models",
            "Free-model daily quota exhausted",
        ] {
            let f = normalize(None, "", msg, None, None).expect(msg);
            assert_eq!(f.kind, FreeLimitKind::Quota, "{msg}");
            assert_eq!(f.code, QUOTA_CODE);
            assert_eq!(f.retryable, Some(false));
            assert!(f.message.starts_with(QUOTA_TITLE));
        }
    }

    #[test]
    fn promotion_code_is_quota_under_any_429_or_absent_status() {
        let f = normalize(Some(429), "PROMOTION_MODEL_LIMIT_REACHED", "x", None, None).unwrap();
        assert_eq!(f.code, QUOTA_CODE);
        assert_eq!(
            normalize(Some(500), "PROMOTION_MODEL_LIMIT_REACHED", "x", None, None),
            None
        );
    }

    #[test]
    fn plain_429_is_temporary_and_keeps_its_flag() {
        let f = normalize(Some(429), "rate_limited", "slow down", Some(25), None).unwrap();
        assert_eq!(f.kind, FreeLimitKind::Temporary);
        assert_eq!(f.code, RATE_CODE);
        assert_eq!(f.retryable, None);
        assert!(f.message.contains("Try again in 25 seconds."));
        let f = normalize(Some(429), "", "slow down", None, Some(true)).unwrap();
        assert_eq!(f.retryable, Some(true));
    }

    #[test]
    fn non_limit_failures_do_not_normalize() {
        assert_eq!(
            normalize(Some(500), "server_error", "boom", None, None),
            None
        );
        assert_eq!(normalize(None, "", "some other failure", None, None), None);
        assert_eq!(normalize(Some(400), "", "bad request", None, None), None);
    }
}
