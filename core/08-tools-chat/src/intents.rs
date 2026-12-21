//! The intent tool wrappers: draft_email, draft_sms,
//! set_alarm, set_reminder, open_app, get_time, and
//! get_location.
//!
//! Each wrapper validates its arguments in plain words, calls
//! the IntentHost, and maps the answer onto an outcome: drafts
//! carry proof "drafted", the rest carry "executed", and a
//! host failure carries the host sentence as an error.

use serde_json::Value;

use crate::config::ToolsConfig;
use crate::datetime::format_epoch_ms;
use crate::host::IntentHost;
use crate::tools::ChatToolOutcome;

fn required_str(arguments: &Value, key: &str, tool: &str) -> Result<String, ChatToolOutcome> {
    match arguments.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.to_string()),
        _ => Err(ChatToolOutcome::error(format!(
            "The {tool} tool needs a {key}."
        ))),
    }
}

fn optional_str(arguments: &Value, key: &str) -> String {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn host_result(result: Result<String, String>, proof: &'static str) -> ChatToolOutcome {
    match result {
        Ok(sentence) => ChatToolOutcome {
            text: sentence,
            is_error: false,
            proof,
        },
        Err(sentence) => ChatToolOutcome::error(sentence),
    }
}

/// Draft an email in the mail app, unsent.
pub fn draft_email(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let body = match required_str(arguments, "body", "draft_email") {
        Ok(v) => v,
        Err(outcome) => return outcome,
    };
    let to = optional_str(arguments, "to");
    let subject = optional_str(arguments, "subject");
    host_result(host.draft_email(&to, &subject, &body), "drafted")
}

/// Draft a text message, unsent.
pub fn draft_sms(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let body = match required_str(arguments, "body", "draft_sms") {
        Ok(v) => v,
        Err(outcome) => return outcome,
    };
    let to = optional_str(arguments, "to");
    host_result(host.draft_sms(&to, &body), "drafted")
}

/// Read the phone clock.
pub fn get_time(host: &dyn IntentHost) -> ChatToolOutcome {
    match host.phone_time() {
        Ok(time) => {
            let local = format_epoch_ms(time.epoch_ms, time.offset_minutes);
            let utc = format_epoch_ms(time.epoch_ms, 0);
            ChatToolOutcome::ok(format!(
                "The phone time is {local} ({}), which is {utc} UTC.",
                time.zone
            ))
        }
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

/// Set an alarm, after range checking hour and minute.
pub fn set_alarm(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let (Some(hour), Some(minute)) = (
        arguments.get("hour").and_then(Value::as_i64),
        arguments.get("minute").and_then(Value::as_i64),
    ) else {
        return ChatToolOutcome::error("The set_alarm tool needs an hour and a minute.");
    };
    if !(0..=23).contains(&hour) {
        return ChatToolOutcome::refused(format!(
            "An alarm hour of {hour} is not a real hour. Hours run from 0 to 23."
        ));
    }
    if !(0..=59).contains(&minute) {
        return ChatToolOutcome::refused(format!(
            "An alarm minute of {minute} is not a real minute. Minutes run from 0 to 59."
        ));
    }
    let label = optional_str(arguments, "label");
    host_result(
        host.set_alarm(hour as u32, minute as u32, &label),
        "executed",
    )
}

/// Add a calendar reminder.
pub fn set_reminder(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let title = match required_str(arguments, "title", "set_reminder") {
        Ok(v) => v,
        Err(outcome) => return outcome,
    };
    let Some(start) = arguments.get("start_epoch_ms").and_then(Value::as_i64) else {
        return ChatToolOutcome::error(
            "The set_reminder tool needs a start time as start_epoch_ms.",
        );
    };
    let notes = optional_str(arguments, "notes");
    host_result(host.set_reminder(&title, start, &notes), "executed")
}

/// Open a web link or an app package id.
pub fn open_app(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let target = match required_str(arguments, "target", "open_app") {
        Ok(v) => v,
        Err(outcome) => return outcome,
    };
    host_result(host.open_app(&target), "executed")
}

/// Read the approximate location, rounded by the config rule.
pub fn get_location(config: &ToolsConfig, host: &dyn IntentHost) -> ChatToolOutcome {
    match host.location() {
        Ok(loc) => {
            let places = if config.location_coarse { 1 } else { 2 };
            let lat = format!("{:.*}", places, loc.lat);
            let lon = format!("{:.*}", places, loc.lon);
            let label = if loc.label.is_empty() {
                String::new()
            } else {
                format!(" near {}", loc.label)
            };
            ChatToolOutcome::ok(format!(
                "Approximate location: {lat}, {lon}{label}. This location is approximate only."
            ))
        }
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn drafts_carry_drafted_proof() {
        let host = FakeHost::new();
        let out = draft_email(
            &serde_json::json!({"to": "a@example.com", "subject": "Hi", "body": "Body text"}),
            &host,
        );
        assert_eq!(out.proof, "drafted");
        assert!(!out.is_error);
        assert!(out.text.contains("draft"), "{}", out.text);
        let out = draft_sms(&serde_json::json!({"body": "hello"}), &host);
        assert_eq!(out.proof, "drafted");
        // Calls reached the host with the right values.
        assert_eq!(
            host.calls.borrow().as_slice(),
            ["draft_email:a@example.com:Hi:Body text", "draft_sms::hello",]
        );
    }

    #[test]
    fn drafts_require_a_body() {
        let host = FakeHost::new();
        let out = draft_email(&serde_json::json!({"to": "a@example.com"}), &host);
        assert!(out.is_error);
        let out = draft_sms(&serde_json::json!({}), &host);
        assert!(out.is_error);
        assert!(host.calls.borrow().is_empty());
    }

    #[test]
    fn alarm_range_checks_refuse_plainly() {
        let host = FakeHost::new();
        let out = set_alarm(&serde_json::json!({"hour": 24, "minute": 0}), &host);
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("0 to 23"), "{}", out.text);
        let out = set_alarm(&serde_json::json!({"hour": 7, "minute": 75}), &host);
        assert_eq!(out.proof, "refused");
        let out = set_alarm(
            &serde_json::json!({"hour": 7, "minute": 30, "label": "wake"}),
            &host,
        );
        assert_eq!(out.proof, "executed");
        assert_eq!(host.calls.borrow().as_slice(), ["set_alarm:7:30:wake"]);
    }

    #[test]
    fn reminder_and_open_app_reach_the_host() {
        let host = FakeHost::new();
        let out = set_reminder(
            &serde_json::json!({"title": "Call", "start_epoch_ms": 1798000000000i64, "notes": "n"}),
            &host,
        );
        assert_eq!(out.proof, "executed");
        let out = open_app(&serde_json::json!({"target": "https://example.com"}), &host);
        assert_eq!(out.proof, "executed");
        let out = open_app(&serde_json::json!({}), &host);
        assert!(out.is_error);
    }

    #[test]
    fn time_comes_from_the_host() {
        let host = FakeHost::new();
        let out = get_time(&host);
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("America/New_York"), "{}", out.text);
    }

    #[test]
    fn location_rounding_follows_config() {
        let host = FakeHost::new();
        let coarse = ToolsConfig::default();
        assert!(coarse.location_coarse);
        let out = get_location(&coarse, &host);
        assert!(out.text.contains("38.0, -85.5"), "{}", out.text);
        assert!(out.text.contains("approximate"), "{}", out.text);
        let fine = ToolsConfig {
            location_coarse: false,
            ..ToolsConfig::default()
        };
        let out = get_location(&fine, &host);
        assert!(out.text.contains("38.04, -85.49"), "{}", out.text);
    }

    #[test]
    fn host_failure_is_an_error_with_its_sentence() {
        let mut host = FakeHost::new();
        host.fail_with = Some("The clock app is not available.".to_string());
        let out = set_alarm(&serde_json::json!({"hour": 6, "minute": 0}), &host);
        assert!(out.is_error);
        assert_eq!(out.text, "The clock app is not available.");
    }
}
