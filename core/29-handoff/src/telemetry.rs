//! Diagnostics and telemetry for the handoff module.
//!
//! Beacon pulses (https://pulse.itak.live/pulse) and diag
//! lines from this module carry event names, counts, sizes,
//! and reason names only. Never chat content, context
//! payloads, file contents, addresses, or secrets: the
//! builders here take only the decision, the counts, and the
//! sizes, so there is no payload in reach to leak.

use crate::decide::HandoffDecision;

/// Beacon event name for one handoff decision.
pub const TELEMETRY_EVENT_DECISION: &str = "handoff_decision";
/// Beacon event name for one context package built.
pub const TELEMETRY_EVENT_PACKAGE: &str = "handoff_package_built";
/// Beacon event name for one approval relayed to the phone.
pub const TELEMETRY_EVENT_APPROVAL: &str = "handoff_approval_relayed";

/// The diag line for one decision: event name, the stable
/// reason name, and the run's tool result count. Nothing else.
pub fn decision_diag(decision: HandoffDecision, tool_results_so_far: u32) -> String {
    format!(
        "handoff: decision reason={} tool_results={}",
        decision.reason_name(),
        tool_results_so_far
    )
}

/// The diag line for one built package: event name, message
/// count, and byte size. Never the package itself.
pub fn package_diag(message_count: u32, byte_len: u64) -> String {
    format!("handoff: package messages={message_count} bytes={byte_len}")
}

/// The diag line for one relayed approval: event name and
/// how many asks are waiting on the phone. Never the prompt.
pub fn approval_diag(pending_count: usize) -> String {
    format!("handoff: approval relayed pending={pending_count}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decide::StayReason;

    #[test]
    fn diag_lines_carry_names_and_counts_only() {
        let line = decision_diag(HandoffDecision::Stay(StayReason::ServerAbsent), 4);
        assert_eq!(
            line,
            "handoff: decision reason=server_absent tool_results=4"
        );
        assert_eq!(
            package_diag(3, 120),
            "handoff: package messages=3 bytes=120"
        );
        assert_eq!(approval_diag(1), "handoff: approval relayed pending=1");
    }
}
