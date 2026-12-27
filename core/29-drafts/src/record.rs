//! One held draft: the finished content of an outward
//! action the Assistant prepared, its target, the Pro
//! that prepared it, and the run it came from
//! (Phase 21 step 4). A draft is a held action, not a
//! side door: it carries the exact tool name and the
//! exact arguments the preparing call used, so approval
//! can run that same call through core/12-approvals.

use serde::{Deserialize, Serialize};

/// What kind of outward action a draft holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftKind {
    /// An email the chat tools drafted.
    #[serde(rename = "email")]
    Email,
    /// A message (SMS or chat) the tools drafted.
    #[serde(rename = "message")]
    Message,
    /// A forge write staged through a connector's
    /// two-stage grant.
    #[serde(rename = "forge_write")]
    ForgeWrite,
    /// Any other outward action.
    #[serde(rename = "outward_action")]
    OutwardAction,
}

impl DraftKind {
    /// The wire word for this kind.
    pub fn as_str(self) -> &'static str {
        match self {
            DraftKind::Email => "email",
            DraftKind::Message => "message",
            DraftKind::ForgeWrite => "forge_write",
            DraftKind::OutwardAction => "outward_action",
        }
    }

    /// Read a kind back from its wire word.
    pub fn from_word(word: &str) -> Option<DraftKind> {
        match word {
            "email" => Some(DraftKind::Email),
            "message" => Some(DraftKind::Message),
            "forge_write" => Some(DraftKind::ForgeWrite),
            "outward_action" => Some(DraftKind::OutwardAction),
            _ => None,
        }
    }

    /// The kind for a tool name, from the tool families
    /// the harness has today. Forge write tools are the
    /// connector write tools (their names carry the
    /// forge family prefix or the write verbs the
    /// connectors use); the chat draft tools are email
    /// and message; anything else that reached an ask is
    /// a plain outward action.
    pub fn for_tool(tool: &str) -> DraftKind {
        if tool == "draft_email" {
            return DraftKind::Email;
        }
        if tool == "draft_sms" {
            return DraftKind::Message;
        }
        if tool.contains('_')
            && (tool.starts_with("github_")
                || tool.starts_with("gitlab_")
                || tool.starts_with("forgejo_")
                || tool.starts_with("bitbucket_")
                || tool.starts_with("azuredevops_")
                || tool.starts_with("sourcehut_"))
        {
            return DraftKind::ForgeWrite;
        }
        DraftKind::OutwardAction
    }
}

/// Why a prepared action became a draft instead of
/// running or dying at its ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoldReason {
    /// The user refused the approval ask.
    #[serde(rename = "refused")]
    Refused,
    /// The approval ask expired unanswered.
    #[serde(rename = "expired")]
    Expired,
    /// The user deferred the ask (not now).
    #[serde(rename = "deferred")]
    Deferred,
    /// The action was prepared for holding directly,
    /// with no live ask in front of it.
    #[serde(rename = "prepared")]
    Prepared,
}

impl HoldReason {
    /// The wire word for this reason.
    pub fn as_str(self) -> &'static str {
        match self {
            HoldReason::Refused => "refused",
            HoldReason::Expired => "expired",
            HoldReason::Deferred => "deferred",
            HoldReason::Prepared => "prepared",
        }
    }

    /// Read a reason back from its wire word or from an
    /// agent loop decision word: deny words read as
    /// refused, the expired word as expired, and a
    /// defer word as deferred.
    pub fn from_decision_word(word: &str) -> Option<HoldReason> {
        match word {
            "refused" | "deny_once" | "always_deny" | "deny" => Some(HoldReason::Refused),
            "expired" => Some(HoldReason::Expired),
            "deferred" | "defer" | "not_now" => Some(HoldReason::Deferred),
            "prepared" => Some(HoldReason::Prepared),
            _ => None,
        }
    }
}

/// Where a draft stands. Drafts carry no expiry in
/// this phase: a held draft waits until the user
/// approves it or discards it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftStatus {
    /// Waiting for the user's tap.
    #[serde(rename = "held")]
    Held,
    /// The user discarded it. Final. The record keeps
    /// who discarded it and when, in the draft's own
    /// discard fields.
    #[serde(rename = "discarded")]
    Discarded,
    /// Approved and executed through the approvals
    /// path. The record keeps when.
    #[serde(rename = "executed")]
    Executed,
    /// Approved, but executing it failed because the
    /// target had gone stale. The draft is kept, marked
    /// with what failed, and can be approved again.
    #[serde(rename = "stale")]
    Stale,
}

impl DraftStatus {
    /// The wire word for this status.
    pub fn as_str(self) -> &'static str {
        match self {
            DraftStatus::Held => "held",
            DraftStatus::Discarded => "discarded",
            DraftStatus::Executed => "executed",
            DraftStatus::Stale => "stale",
        }
    }

    /// True while the draft can still be edited,
    /// approved, or discarded: held, or stale after a
    /// failed execution.
    pub fn is_open(self) -> bool {
        matches!(self, DraftStatus::Held | DraftStatus::Stale)
    }
}

/// One held draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// The draft id, assigned by the store: draft-1,
    /// draft-2, and so on.
    pub id: String,
    /// What kind of action this holds.
    pub kind: DraftKind,
    /// The tool or connector call that prepared it,
    /// and the only call approval will run.
    pub tool: String,
    /// The exact arguments of the preparing call, as
    /// JSON. Editing the content edits the body fields
    /// inside this object (see `crate::edit`).
    pub arguments: serde_json::Value,
    /// The finished content, in plain text: the email
    /// or message body, or the staged write summary.
    pub content: String,
    /// Where the action is aimed: the recipient, the
    /// repo, or the target the preparing call named.
    pub target: String,
    /// The subject line, for an email draft. Empty for
    /// the other kinds.
    #[serde(default)]
    pub subject: String,
    /// The Pro (Pal) that prepared it, by id.
    pub pal_id: String,
    /// The Pro that prepared it, by display name.
    pub pal_name: String,
    /// The run the draft came from, by run id. Empty
    /// when the preparing work carried no run id.
    pub run_id: String,
    /// Why the action was held.
    pub hold_reason: HoldReason,
    /// When the draft was held, seconds since the
    /// epoch, supplied by the caller. This crate never
    /// reads a clock.
    pub created_at_unix: i64,
    /// Where the draft stands.
    pub status: DraftStatus,
    /// Who discarded the draft, when it was discarded.
    /// The only discarder this phase has is the user
    /// himself, recorded as "user".
    #[serde(default)]
    pub discarded_by: String,
    /// When the draft was discarded, seconds since the
    /// epoch. Zero while not discarded.
    #[serde(default)]
    pub discarded_at_unix: i64,
    /// When the draft was executed, seconds since the
    /// epoch. Zero while not executed.
    #[serde(default)]
    pub executed_at_unix: i64,
    /// What failed on the last execution attempt, in
    /// plain words. Empty when nothing has failed.
    #[serde(default)]
    pub failure_note: String,
    /// When the last execution failed, seconds since
    /// the epoch. Zero while nothing has failed.
    #[serde(default)]
    pub failed_at_unix: i64,
}

impl Draft {
    /// A one line summary for the Drafts list: kind,
    /// target, and the opening of the content.
    pub fn list_line(&self, preview_chars: usize) -> String {
        let mut preview: String = self.content.chars().take(preview_chars).collect();
        if self.content.chars().count() > preview_chars {
            preview.push_str("...");
        }
        if self.target.is_empty() {
            preview
        } else {
            format!("{}: {}", self.target, preview)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_for_tool_covers_the_families() {
        assert_eq!(DraftKind::for_tool("draft_email"), DraftKind::Email);
        assert_eq!(DraftKind::for_tool("draft_sms"), DraftKind::Message);
        assert_eq!(
            DraftKind::for_tool("github_push_prepared"),
            DraftKind::ForgeWrite
        );
        assert_eq!(DraftKind::for_tool("set_alarm"), DraftKind::OutwardAction);
    }

    #[test]
    fn hold_reason_reads_decision_words() {
        assert_eq!(
            HoldReason::from_decision_word("deny_once"),
            Some(HoldReason::Refused)
        );
        assert_eq!(
            HoldReason::from_decision_word("expired"),
            Some(HoldReason::Expired)
        );
        assert_eq!(
            HoldReason::from_decision_word("not_now"),
            Some(HoldReason::Deferred)
        );
        assert_eq!(HoldReason::from_decision_word("allow_once"), None);
    }

    #[test]
    fn draft_round_trips() {
        let draft = Draft {
            id: "draft-1".to_owned(),
            kind: DraftKind::Email,
            tool: "draft_email".to_owned(),
            arguments: serde_json::json!({"to": "a@example.com", "body": "Hi"}),
            content: "Hi".to_owned(),
            target: "a@example.com".to_owned(),
            subject: "Hello".to_owned(),
            pal_id: "pal-1".to_owned(),
            pal_name: "Default".to_owned(),
            run_id: "run-1".to_owned(),
            hold_reason: HoldReason::Refused,
            created_at_unix: 1_700_000_000,
            status: DraftStatus::Held,
            discarded_by: String::new(),
            discarded_at_unix: 0,
            executed_at_unix: 0,
            failure_note: String::new(),
            failed_at_unix: 0,
        };
        let text = serde_json::to_string(&draft).expect("ser");
        let back: Draft = serde_json::from_str(&text).expect("de");
        assert_eq!(back, draft);
        assert!(back.status.is_open());
    }
}
