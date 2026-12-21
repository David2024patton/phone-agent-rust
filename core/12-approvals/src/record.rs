//! The decision words and the approval record: one line of
//! history per verdict the user actually gave, so the fence
//! can be audited after the fact.

use serde::{Deserialize, Serialize};

/// The answer to an approval ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Decision {
    /// The action may run.
    #[serde(rename = "allow")]
    Allow,
    /// The action may not run.
    #[serde(rename = "deny")]
    Deny,
}

impl Decision {
    /// The wire word for this decision.
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Allow => "allow",
            Decision::Deny => "deny",
        }
    }
}

/// One recorded approval verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRecord {
    /// The record id, unique per record.
    pub id: String,
    /// The tool that was asked about.
    pub tool: String,
    /// The stage of the ask within its flow, as the caller
    /// numbers it.
    pub stage: u8,
    /// The payload fingerprint hash the verdict was for.
    pub payload_hash: String,
    /// The recipient the payload was aimed at, or empty.
    pub recipient: String,
    /// The verdict given.
    pub decision: Decision,
    /// The rung in force when the verdict was given, as its
    /// stored number.
    pub rung: u32,
    /// When the verdict was given, seconds since the epoch,
    /// supplied by the caller. This crate never reads a clock.
    pub at_unix: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_words_and_record_round_trip() {
        assert_eq!(Decision::Allow.as_str(), "allow");
        assert_eq!(Decision::Deny.as_str(), "deny");
        let record = ApprovalRecord {
            id: "r1".to_owned(),
            tool: "send_message".to_owned(),
            stage: 1,
            payload_hash: "0123456789abcdef".to_owned(),
            recipient: "mom@example.com".to_owned(),
            decision: Decision::Deny,
            rung: 1,
            at_unix: 1_700_000_000,
        };
        let text = serde_json::to_string(&record).expect("ser");
        assert!(text.contains("\"decision\":\"deny\""), "{text}");
        let back: ApprovalRecord = serde_json::from_str(&text).expect("de");
        assert_eq!(back, record);
    }
}
