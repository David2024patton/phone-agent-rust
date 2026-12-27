//! Classifying an HTTP failure from a provider door into a
//! small set of classes with plain-words messages.
//!
//! The shell shows the message as-is, so every message here
//! is written for the person holding the phone: what went
//! wrong and, where the door told us, its own words carried
//! through. The class and code are the machine side: the
//! shell switches on them (ask for a key again, back off and
//! retry, show the refusal) without parsing message text.

/// Which kind of failure this was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// The key was missing or refused: 401 or 403.
    Auth,
    /// Rate limit or quota: slow down, or the plan is used up.
    Limit,
    /// The request or the door failed in some other way.
    Failure,
    /// The door refused the content itself.
    Refusal,
}

impl ErrorClass {
    /// The wire word: "auth", "limit", "failure", "refusal".
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorClass::Auth => "auth",
            ErrorClass::Limit => "limit",
            ErrorClass::Failure => "failure",
            ErrorClass::Refusal => "refusal",
        }
    }
}

/// One classified failure: class, stable code, plain message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    /// Which kind of failure this was.
    pub class: ErrorClass,
    /// Stable machine code, for example "bad_key".
    pub code: &'static str,
    /// Plain-words message, safe to show as-is.
    pub message: String,
}

/// Classify one failed response from its status and body.
///
/// Order matters: a quota marker in the body outranks the
/// status (doors report a used-up free plan under several
/// statuses), and a content refusal marker outranks a plain
/// bad request.
pub fn classify(status: u16, body: &str) -> Classified {
    if body.contains("PROMOTION_MODEL_LIMIT_REACHED") {
        return Classified {
            class: ErrorClass::Limit,
            code: "quota",
            message: door_message(body).unwrap_or_else(|| {
                "This door's free plan limit has been reached. Wait, or pick another door."
                    .to_owned()
            }),
        };
    }
    if body.contains("content_filter") || body.contains("content_policy") {
        return Classified {
            class: ErrorClass::Refusal,
            code: "refused",
            message: door_message(body).unwrap_or_else(|| {
                "The door refused this message. Try wording it differently.".to_owned()
            }),
        };
    }
    // A tool-worded door code keeps the stable tool_error
    // code whatever the status: the session layer sorts on
    // the code, and a status-only rewrite (a 400 becoming
    // bad_request) would bury the tool failure as a plain
    // failure and fail the whole run instead of feeding
    // the error back as the call's result (KG16). The
    // door's own words still carry through as the message.
    if let Some(code) = door_code(body) {
        if code.to_lowercase().contains("tool") {
            return Classified {
                class: ErrorClass::Failure,
                code: "tool_error",
                message: door_message(body).unwrap_or_else(|| {
                    "A tool call failed at the door and it gave no reason.".to_owned()
                }),
            };
        }
    }
    match status {
        401 | 403 => Classified {
            class: ErrorClass::Auth,
            code: "bad_key",
            message: door_message(body).unwrap_or_else(|| {
                "The door refused the API key. Check the key for this provider and try again."
                    .to_owned()
            }),
        },
        429 => Classified {
            class: ErrorClass::Limit,
            code: "rate_limited",
            message: door_message(body).unwrap_or_else(|| {
                "Too many requests right now. Wait a bit and try again.".to_owned()
            }),
        },
        400 => Classified {
            class: ErrorClass::Failure,
            code: "bad_request",
            message: door_message(body)
                .unwrap_or_else(|| "The door could not accept that request.".to_owned()),
        },
        500..=599 => Classified {
            class: ErrorClass::Failure,
            code: "server_error",
            message: door_message(body).unwrap_or_else(|| {
                "The door had a problem on its side. Try again in a bit.".to_owned()
            }),
        },
        _ => Classified {
            class: ErrorClass::Failure,
            code: "http_error",
            message: door_message(body)
                .unwrap_or_else(|| format!("The door answered with HTTP {status}.")),
        },
    }
}

/// The door's own error code, when the body carries one:
/// `{"error": {"code": ...}}`. `None` when the body has
/// none.
fn door_code(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    v.get("error")
        .and_then(|e| e.get("code"))
        .and_then(|c| c.as_str())
        .map(str::to_owned)
}

/// The door's own error words, when the body carries them:
/// `{"error": {"message": ...}}`, a bare `{"error": "..."}`,
/// or a top-level `{"message": ...}`. `None` when the body
/// has none, so the caller falls back to its own plain words.
fn door_message(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    if let Some(msg) = v
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(|m| m.as_str())
    {
        return Some(msg.to_owned());
    }
    if let Some(msg) = v.get("error").and_then(|e| e.as_str()) {
        return Some(msg.to_owned());
    }
    v.get("message").and_then(|m| m.as_str()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn itak_401_shape_is_auth_with_door_message() {
        let body = r#"{"error":{"message":"invalid or missing API key","type":"authentication_error","code":"invalid_api_key"}}"#;
        let c = classify(401, body);
        assert_eq!(c.class, ErrorClass::Auth);
        assert_eq!(c.code, "bad_key");
        assert_eq!(c.message, "invalid or missing API key");
    }

    #[test]
    fn forbidden_is_auth_too() {
        let c = classify(403, "");
        assert_eq!(c.class, ErrorClass::Auth);
        assert_eq!(c.code, "bad_key");
        assert!(c.message.contains("API key"));
    }

    #[test]
    fn too_many_requests_is_rate_limited() {
        let c = classify(429, r#"{"error":{"message":"slow down"}}"#);
        assert_eq!(c.class, ErrorClass::Limit);
        assert_eq!(c.code, "rate_limited");
        assert_eq!(c.message, "slow down");
    }

    #[test]
    fn promotion_quota_marker_outranks_status() {
        let body =
            r#"{"error":{"code":"PROMOTION_MODEL_LIMIT_REACHED","message":"free plan used up"}}"#;
        for status in [400, 403, 429] {
            let c = classify(status, body);
            assert_eq!(c.class, ErrorClass::Limit, "status {status}");
            assert_eq!(c.code, "quota", "status {status}");
        }
    }

    #[test]
    fn bad_request_and_server_error_are_failures() {
        let bad = classify(400, "");
        assert_eq!(bad.class, ErrorClass::Failure);
        assert_eq!(bad.code, "bad_request");
        for status in [500, 502, 503] {
            let c = classify(status, "");
            assert_eq!(c.class, ErrorClass::Failure, "status {status}");
            assert_eq!(c.code, "server_error", "status {status}");
        }
    }

    #[test]
    fn content_filter_is_a_refusal() {
        let c = classify(
            400,
            r#"{"error":{"code":"content_filter","message":"blocked"}}"#,
        );
        assert_eq!(c.class, ErrorClass::Refusal);
        assert_eq!(c.code, "refused");
    }

    #[test]
    fn other_statuses_are_plain_failures() {
        let c = classify(418, "");
        assert_eq!(c.class, ErrorClass::Failure);
        assert_eq!(c.code, "http_error");
        assert!(c.message.contains("418"));
    }

    #[test]
    fn tool_worded_door_code_keeps_the_tool_error_code() {
        // KG16: whatever the status, a tool-worded door
        // code reaches the session layer as tool_error so
        // the failure can be fed back as the call's
        // result; the door's own words carry through.
        for status in [400, 500] {
            let c = classify(
                status,
                r#"{"error":{"message":"tool execution failed: the weather service is unreachable","type":"tool_error","code":"tool_call_failed"}}"#,
            );
            assert_eq!(c.class, ErrorClass::Failure, "status {status}");
            assert_eq!(c.code, "tool_error", "status {status}");
            assert_eq!(
                c.message,
                "tool execution failed: the weather service is unreachable"
            );
        }
        // A non-tool code keeps the status mapping.
        let c = classify(
            400,
            r#"{"error":{"message":"nope","code":"invalid_api_key"}}"#,
        );
        assert_eq!(c.code, "bad_request");
    }

    #[test]
    fn class_wire_words() {
        assert_eq!(ErrorClass::Auth.as_str(), "auth");
        assert_eq!(ErrorClass::Limit.as_str(), "limit");
        assert_eq!(ErrorClass::Failure.as_str(), "failure");
        assert_eq!(ErrorClass::Refusal.as_str(), "refusal");
    }
}
