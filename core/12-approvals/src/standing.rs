//! Standing answers: per-app, per-action answers David
//! gives once (always allow, always deny) instead of being
//! asked every time.
//!
//! A standing answer is scoped to the payload shape and the
//! recipient it was given for: the payload fingerprint
//! decides the match, so a changed recipient or payload
//! simply does not match and the caller asks again. Each
//! answer may carry an expiry; an expired answer does not
//! match. Answers can be reviewed and revoked one by one.
//!
//! Non-waivable asks never reach this store: `crate::decide`
//! checks the non-waivable marker before standing answers.

use serde::{Deserialize, Serialize};

use crate::record::Decision;

/// One standing answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingAnswer {
    /// The answer id, unique per answer.
    pub id: String,
    /// The app package the answer is scoped to, or None when
    /// it is scoped to the tool call alone.
    pub app_package: Option<String>,
    /// The tool the answer covers.
    pub tool: String,
    /// The payload fingerprint hash the answer was given for.
    pub payload_hash: String,
    /// The recipient the answer was given for, or empty.
    pub recipient: String,
    /// The standing decision.
    pub decision: Decision,
    /// When the answer was given, seconds since the epoch,
    /// supplied by the caller. This crate never reads a clock.
    pub created_at_unix: i64,
    /// When the answer stops matching, seconds since the
    /// epoch, or None for no expiry.
    pub expires_at_unix: Option<i64>,
}

impl StandingAnswer {
    /// True when this answer has expired at `now_unix`. An
    /// answer with no expiry never expires. The expiry
    /// moment itself counts as expired.
    pub fn is_expired(&self, now_unix: i64) -> bool {
        match self.expires_at_unix {
            Some(expires) => expires <= now_unix,
            None => false,
        }
    }

    /// True when this answer covers exactly this app, tool,
    /// payload, and recipient at `now_unix`.
    pub fn matches(
        &self,
        app_package: Option<&str>,
        tool: &str,
        payload_hash: &str,
        recipient: &str,
        now_unix: i64,
    ) -> bool {
        !self.is_expired(now_unix)
            && self.app_package.as_deref() == app_package
            && self.tool == tool
            && self.payload_hash == payload_hash
            && self.recipient == recipient
    }
}

/// The in-memory standing answers store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandingAnswers {
    entries: Vec<StandingAnswer>,
}

impl StandingAnswers {
    /// An empty store.
    pub fn new() -> StandingAnswers {
        StandingAnswers {
            entries: Vec::new(),
        }
    }

    /// A store carrying the given entries, in order.
    pub fn from_entries(entries: Vec<StandingAnswer>) -> StandingAnswers {
        StandingAnswers { entries }
    }

    /// The standing decision for one call, or None when no
    /// unexpired answer matches and the caller must ask.
    pub fn find(
        &self,
        app_package: Option<&str>,
        tool: &str,
        payload_hash: &str,
        recipient: &str,
        now_unix: i64,
    ) -> Option<Decision> {
        self.entries
            .iter()
            .find(|entry| entry.matches(app_package, tool, payload_hash, recipient, now_unix))
            .map(|entry| entry.decision)
    }

    /// Add one standing answer. An answer with the same id
    /// replaces the old one, so re-answering updates in place.
    pub fn add(&mut self, answer: StandingAnswer) {
        if let Some(slot) = self.entries.iter_mut().find(|e| e.id == answer.id) {
            *slot = answer;
            return;
        }
        self.entries.push(answer);
    }

    /// Revoke one standing answer by id. Returns whether one
    /// was there to revoke.
    pub fn revoke(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.entries.len() != before
    }

    /// Every standing answer, in the order given.
    pub fn list(&self) -> &[StandingAnswer] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(id: &str, decision: Decision) -> StandingAnswer {
        StandingAnswer {
            id: id.to_owned(),
            app_package: Some("com.example.app".to_owned()),
            tool: "send_message".to_owned(),
            payload_hash: "hash1".to_owned(),
            recipient: "mom@example.com".to_owned(),
            decision,
            created_at_unix: 100,
            expires_at_unix: None,
        }
    }

    #[test]
    fn find_matches_the_exact_scope() {
        let mut store = StandingAnswers::new();
        store.add(answer("a", Decision::Allow));
        let found = store.find(
            Some("com.example.app"),
            "send_message",
            "hash1",
            "mom@example.com",
            200,
        );
        assert_eq!(found, Some(Decision::Allow));
    }

    #[test]
    fn changed_recipient_or_payload_does_not_match() {
        let mut store = StandingAnswers::new();
        store.add(answer("a", Decision::Allow));
        assert_eq!(
            store.find(
                Some("com.example.app"),
                "send_message",
                "hash1",
                "other@example.com",
                200
            ),
            None
        );
        assert_eq!(
            store.find(
                Some("com.example.app"),
                "send_message",
                "hash2",
                "mom@example.com",
                200
            ),
            None
        );
        assert_eq!(
            store.find(None, "send_message", "hash1", "mom@example.com", 200),
            None
        );
    }

    #[test]
    fn expired_answer_does_not_match() {
        let mut entry = answer("a", Decision::Deny);
        entry.expires_at_unix = Some(300);
        let mut store = StandingAnswers::new();
        store.add(entry);
        assert_eq!(
            store.find(
                Some("com.example.app"),
                "send_message",
                "hash1",
                "mom@example.com",
                299
            ),
            Some(Decision::Deny)
        );
        assert_eq!(
            store.find(
                Some("com.example.app"),
                "send_message",
                "hash1",
                "mom@example.com",
                300
            ),
            None
        );
    }

    #[test]
    fn revoke_removes_one_answer() {
        let mut store = StandingAnswers::new();
        store.add(answer("a", Decision::Allow));
        store.add(answer("b", Decision::Deny));
        assert!(store.revoke("a"));
        assert!(!store.revoke("a"));
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.list()[0].id, "b");
    }
}
