//! Sorting one failed or empty step outcome into a class,
//! and the class into the loop's next move. The wording
//! rules follow the cloud brain's error codes
//! (core/16-cloud-brain/src/errors.rs): quota and
//! rate-limit wordings are limits, context-length wordings
//! are window overflow. The overflow wording itself is
//! judged by the overflow module's parser (NG13), the
//! one-for-one copy of the original's ContextOverflow:
//! its rate limit exclusions run before its markers, so
//! "too many tokens per minute" is never an overflow.

/// Which kind of failure this outcome was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureClass {
    /// Quota used up or rate limited: another door may serve.
    Limit,
    /// The step failed in some other way.
    Failure,
    /// The model answered with nothing usable.
    BadOutput,
    /// A tool call itself errored.
    ToolError,
    /// The conversation no longer fits the window.
    WindowOverflow,
    /// Compactions kept landing with no progress between
    /// them (the run survival livelock guard): the run was
    /// folding and re-reading instead of moving.
    CompactionNoProgress,
}

impl FailureClass {
    /// The wire word: "limit", "failure", "bad_output",
    /// "tool_error", "window_overflow".
    pub fn as_str(&self) -> &'static str {
        match self {
            FailureClass::Limit => "limit",
            FailureClass::Failure => "failure",
            FailureClass::BadOutput => "bad_output",
            FailureClass::ToolError => "tool_error",
            FailureClass::WindowOverflow => "window_overflow",
            FailureClass::CompactionNoProgress => "compaction_no_progress",
        }
    }
}

/// What the loop does with a classified outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextMove {
    /// Run the same step again.
    RetryStep,
    /// Hand the step to the router to try another door.
    Reroute,
    /// Fold the conversation, then retry the step.
    Compact,
    /// Stop and show the message.
    Surface,
    /// Feed the error back into the loop as a tool result.
    FeedBack,
}

impl NextMove {
    /// The wire word for the move.
    pub fn as_str(&self) -> &'static str {
        match self {
            NextMove::RetryStep => "retry_step",
            NextMove::Reroute => "reroute",
            NextMove::Compact => "compact",
            NextMove::Surface => "surface",
            NextMove::FeedBack => "feed_back",
        }
    }
}

/// Everything the classifier looks at for one step outcome.
#[derive(Debug, Clone, Default)]
pub struct ClassifyInput {
    /// The step reported success.
    pub ok: bool,
    /// Stable machine error code, or "" when none.
    pub error_code: String,
    /// The door's own error words, or "" when none.
    pub error_message: String,
    /// How the model stopped, when reported.
    pub finish_reason: Option<String>,
    /// The reply text was empty.
    pub text_empty: bool,
    /// The reply carried tool calls.
    pub has_tool_calls: bool,
    /// Estimated tokens of what was sent (plus the reply).
    pub estimate_tokens: u64,
    /// The brain's window, in tokens; 0 means unknown.
    pub window_tokens: u64,
    /// Numeric HTTP status of the failure, when reported
    /// (NG14).
    pub status_code: Option<u32>,
    /// The door's Retry-After, in seconds, when reported
    /// (NG14).
    pub retry_after_seconds: Option<u64>,
    /// The failure's own retryable flag, when it set one
    /// (NG14).
    pub retryable_flag: Option<bool>,
    /// The failure arrived over the transport with no
    /// HTTP status (NG14).
    pub transport_failure: bool,
}

/// One sorted outcome: its class, the loop's next move, and
/// a plain-words message safe to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// Which kind of failure this was.
    pub class: FailureClass,
    /// What the loop does next.
    pub next_move: NextMove,
    /// Plain-words message.
    pub message: String,
    /// NG14: the failure is transient per the retry
    /// policy (status code, transport, or message
    /// wordings), judged beside the class. The session's
    /// retrier makes the final call with caps and output.
    pub transient_retryable: bool,
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// Sort one step outcome. Order matters: limit wordings
/// first (a used-up quota is reported under several codes),
/// then window wordings, then a successful outcome that
/// still overflows the window, then an empty success, then
/// tool-worded codes, then everything else as a failure.
pub fn classify(input: &ClassifyInput) -> Classification {
    let mut c = classify_class(input);
    c.transient_retryable = !input.ok
        && crate::retry::is_retryable(
            input.status_code,
            input.transport_failure,
            &input.error_message,
        );
    c
}

fn classify_class(input: &ClassifyInput) -> Classification {
    let code = input.error_code.to_lowercase();
    let message = input.error_message.to_lowercase();
    let detail = if input.error_message.is_empty() {
        String::new()
    } else {
        format!(" It reported: {}", input.error_message)
    };

    if contains_any(&code, &["quota", "rate_limit", "rate-limit", "ratelimit"])
        || contains_any(
            &message,
            &["quota", "rate limit", "rate-limit", "too many requests"],
        )
    {
        return Classification {
            transient_retryable: false,
            class: FailureClass::Limit,
            next_move: NextMove::Reroute,
            message: format!(
                "This door hit its limit for now, so the step moves to another door.{detail}"
            ),
        };
    }

    // Overflow is judged by the overflow module's parser
    // on the door's own words first, then on the code:
    // the parser's rate limit exclusions run before its
    // markers, so a per-minute token message that is not
    // already sorted as a limit above is not misread as
    // an overflow here either.
    if crate::overflow::is_overflow(Some(&input.error_message))
        || crate::overflow::is_overflow(Some(&input.error_code))
    {
        return Classification {
            transient_retryable: false,
            class: FailureClass::WindowOverflow,
            next_move: NextMove::Compact,
            message: format!(
                "The conversation no longer fits this brain's window, so it will be folded smaller and the step tried again.{detail}"
            ),
        };
    }

    if input.ok && input.window_tokens > 0 && input.estimate_tokens > input.window_tokens {
        return Classification {
            transient_retryable: false,
            class: FailureClass::WindowOverflow,
            next_move: NextMove::Compact,
            message: format!(
                "This conversation of about {} tokens is bigger than the window of {} tokens, so it will be folded smaller and the step tried again.",
                input.estimate_tokens, input.window_tokens
            ),
        };
    }

    if input.ok && input.text_empty && !input.has_tool_calls {
        return Classification {
            transient_retryable: false,
            class: FailureClass::BadOutput,
            next_move: NextMove::RetryStep,
            message: "The model answered with nothing at all, so the step runs once more."
                .to_owned(),
        };
    }

    if !input.ok && code.contains("tool") {
        return Classification {
            transient_retryable: false,
            class: FailureClass::ToolError,
            next_move: NextMove::FeedBack,
            message: format!(
                "A tool call failed, so the error goes back to the model as the call's result.{detail}"
            ),
        };
    }

    Classification {
        transient_retryable: false,
        class: FailureClass::Failure,
        next_move: NextMove::Surface,
        message: if input.error_message.is_empty() {
            if input.error_code.is_empty() {
                "The step failed and the door gave no reason.".to_owned()
            } else {
                format!("The step failed ({}).", input.error_code)
            }
        } else {
            format!("The step failed.{detail}")
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(ok: bool, code: &str, message: &str) -> ClassifyInput {
        ClassifyInput {
            ok,
            error_code: code.to_owned(),
            error_message: message.to_owned(),
            finish_reason: None,
            text_empty: false,
            has_tool_calls: false,
            estimate_tokens: 0,
            window_tokens: 0,
            status_code: None,
            retry_after_seconds: None,
            retryable_flag: None,
            transport_failure: false,
        }
    }

    #[test]
    fn quota_and_rate_limit_wordings_are_limits() {
        for (code, msg) in [
            ("quota", ""),
            ("rate_limited", ""),
            ("", "Quota for this IP is gone"),
            ("http_error", "Rate limit reached, slow down"),
            ("", "Too many requests right now"),
        ] {
            let c = classify(&input(false, code, msg));
            assert_eq!(c.class, FailureClass::Limit, "{code} {msg}");
            assert_eq!(c.next_move, NextMove::Reroute);
            assert_eq!(c.class.as_str(), "limit");
        }
    }

    #[test]
    fn context_wordings_are_window_overflow() {
        for (code, msg) in [
            ("context_length_exceeded", ""),
            ("", "This model's maximum context length is 4096 tokens"),
            (
                "bad_request",
                "the context length exceeded for this request",
            ),
        ] {
            let c = classify(&input(false, code, msg));
            assert_eq!(c.class, FailureClass::WindowOverflow, "{code} {msg}");
            assert_eq!(c.next_move, NextMove::Compact);
            assert_eq!(c.class.as_str(), "window_overflow");
        }
    }

    #[test]
    fn overflow_wordings_beyond_context_length_are_window_overflow() {
        // The overflow parser's full marker list (NG13),
        // not only the context length wordings.
        for (code, msg) in [
            ("", "prompt is too long: 210345 tokens > 200000 maximum"),
            (
                "",
                "the request exceeds the available context size (32768 tokens)",
            ),
            ("", "please reduce the length of the messages"),
            ("max_input_tokens", ""),
        ] {
            let c = classify(&input(false, code, msg));
            assert_eq!(c.class, FailureClass::WindowOverflow, "{code} {msg}");
            assert_eq!(c.next_move, NextMove::Compact);
        }
    }

    #[test]
    fn per_minute_token_wording_is_not_window_overflow() {
        // "Too many tokens per minute" is a rate limit:
        // the overflow parser's exclusions run first, so
        // even an overflow-shaped sentence carrying a
        // per-minute marker never compacts (NG13).
        let c = classify(&input(
            false,
            "bad_request",
            "maximum context length is 32768 tokens; too many tokens per minute on this key",
        ));
        assert_ne!(c.class, FailureClass::WindowOverflow);
        let c = classify(&input(
            false,
            "http_error",
            "Too many tokens per minute, rate limit exceeded",
        ));
        assert_eq!(c.class, FailureClass::Limit);
    }

    #[test]
    fn ok_outcome_over_the_window_is_window_overflow() {
        let mut i = input(true, "", "");
        i.estimate_tokens = 5000;
        i.window_tokens = 4096;
        let c = classify(&i);
        assert_eq!(c.class, FailureClass::WindowOverflow);
        assert_eq!(c.next_move, NextMove::Compact);
    }

    #[test]
    fn ok_empty_without_tool_calls_is_bad_output() {
        let mut i = input(true, "", "");
        i.text_empty = true;
        let c = classify(&i);
        assert_eq!(c.class, FailureClass::BadOutput);
        assert_eq!(c.next_move, NextMove::RetryStep);
        assert_eq!(c.class.as_str(), "bad_output");
        // Empty text with tool calls is a normal tool step.
        i.has_tool_calls = true;
        let c = classify(&i);
        assert_eq!(c.class, FailureClass::Failure);
    }

    #[test]
    fn tool_worded_codes_are_tool_errors() {
        let c = classify(&input(false, "tool_call_failed", "the tool broke"));
        assert_eq!(c.class, FailureClass::ToolError);
        assert_eq!(c.next_move, NextMove::FeedBack);
        assert_eq!(c.class.as_str(), "tool_error");
    }

    #[test]
    fn everything_else_is_a_failure_that_surfaces() {
        let c = classify(&input(false, "server_error", "boom"));
        assert_eq!(c.class, FailureClass::Failure);
        assert_eq!(c.next_move, NextMove::Surface);
        assert_eq!(c.class.as_str(), "failure");
        assert!(c.message.contains("boom"));
        let c = classify(&input(false, "", ""));
        assert_eq!(c.class, FailureClass::Failure);
        assert!(c.message.contains("no reason"));
    }
}
