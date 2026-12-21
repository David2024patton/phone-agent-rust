//! The tool-ask policy: which tool calls stop and ask
//! the user before they run, in this phase. This is the
//! interim ask path Phase 6 defines; the permission
//! ladder itself (Phase 7) owns which rungs waive what,
//! and in this phase no rung waives any rule here.
//!
//! The rules, from docs/HARNESS-PLAN.md Phase 6:
//!
//! - A world-acting tool asks first, always: until the
//!   approvals stage, anything that changes the phone
//!   asks through the prompt.
//! - A sensitive tool asks first, always: location asks
//!   at every permission rung, Full access included.
//! - A network read whose arguments say it was built
//!   from context (`source` is "context") asks first,
//!   because the fetch itself is the leak: the model
//!   composing a query or a URL out of recalled memory,
//!   screen content, or connector content is not a
//!   check. A network read from the user's own words
//!   (`source` is "user_words", or no source is named)
//!   runs without asking.
//! - Every other class runs without asking.

use serde_json::Value;

use crate::registry::{ToolClass, ToolInfo};

/// Why this call must ask before it runs, as a
/// plain-words sentence the prompt can show, or `None`
/// when the call may run without asking. `rung` is the
/// approval rung in force; in this phase no rung waives
/// any rule, so it is accepted and deliberately unused
/// until Phase 7 owns the ladder.
pub fn ask_reason(info: &ToolInfo, rung: u32, arguments: &Value) -> Option<String> {
    let _ = rung;
    match info.class {
        ToolClass::WorldActing => Some(
            "This tool changes the phone, so it asks first: until the approvals stage, anything that changes the phone asks through the prompt."
                .to_owned(),
        ),
        ToolClass::Sensitive => Some(
            "This tool touches sensitive information, and location asks at every permission rung, Full access included, so this call asks first before it runs."
                .to_owned(),
        ),
        ToolClass::NetworkRead => {
            if arguments.get("source").and_then(|s| s.as_str()) == Some("context") {
                Some(
                    "The fetch or search was built from context, not the user's own words, and the fetch itself is the leak, so it asks first."
                        .to_owned(),
                )
            } else {
                None
            }
        }
        ToolClass::ReadOnly | ToolClass::DraftIntent | ToolClass::PhoneRead => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(class: ToolClass) -> ToolInfo {
        ToolInfo {
            family: "test".to_owned(),
            class,
        }
    }

    #[test]
    fn world_acting_asks_at_every_rung() {
        for rung in 0..=3 {
            let reason = ask_reason(&info(ToolClass::WorldActing), rung, &serde_json::json!({}));
            assert!(reason.is_some(), "rung {rung}");
        }
    }

    #[test]
    fn sensitive_asks_at_every_rung_including_full_access() {
        for rung in 0..=3 {
            let reason = ask_reason(&info(ToolClass::Sensitive), rung, &serde_json::json!({}));
            let reason = reason.expect("sensitive asks");
            assert!(reason.contains("every permission rung"), "{reason}");
        }
    }

    #[test]
    fn network_read_from_context_asks_but_user_words_runs() {
        let from_context = serde_json::json!({ "url": "https://example.com", "source": "context" });
        assert!(ask_reason(&info(ToolClass::NetworkRead), 3, &from_context).is_some());
        let from_user = serde_json::json!({ "url": "https://example.com", "source": "user_words" });
        assert!(ask_reason(&info(ToolClass::NetworkRead), 0, &from_user).is_none());
        let no_source = serde_json::json!({ "url": "https://example.com" });
        assert!(ask_reason(&info(ToolClass::NetworkRead), 0, &no_source).is_none());
    }

    #[test]
    fn plain_classes_never_ask() {
        for class in [
            ToolClass::ReadOnly,
            ToolClass::DraftIntent,
            ToolClass::PhoneRead,
        ] {
            assert!(ask_reason(&info(class), 0, &serde_json::json!({})).is_none());
        }
    }
}
