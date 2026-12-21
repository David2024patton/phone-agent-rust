//! The tool registry seam. A real tool family registers
//! by implementing `ToolRegistry` and being installed on
//! the session (see `AgentSession::set_registry`); the
//! GitHub read tools are the first family. The default
//! registry is the empty one, and its answer is honest:
//! the call could not run, said plainly, as an error
//! result the model can read and work around.
//!
//! The registry also carries the Phase 6 contract the
//! loop fences calls with: the tool schemas on offer
//! (loaded on demand, never standing in chat) and, per
//! tool, its family and class, which the ask policy in
//! `crate::policy` reads.

/// The text every call gets while no tools are connected.
pub const NO_TOOLS_TEXT: &str = "No tools are connected yet, so this call could not run. Answer with what you already know, and say plainly that the tool is not available if it matters.";

/// What one tool call came back with. The `proof` word is
/// the executed-action ledger's record of how far the
/// call got: "executed", "drafted", "refused", "denied",
/// or "error".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutcome {
    /// The result text, fed back to the model as the tool
    /// message content.
    pub text: String,
    /// True when the call failed.
    pub is_error: bool,
    /// The ledger proof word for this outcome.
    pub proof: String,
}

impl ToolOutcome {
    /// A call that ran and answered: proof "executed".
    pub fn ok(text: impl Into<String>) -> ToolOutcome {
        ToolOutcome {
            text: text.into(),
            is_error: false,
            proof: "executed".to_owned(),
        }
    }

    /// A call that failed: proof "error".
    pub fn error(text: impl Into<String>) -> ToolOutcome {
        ToolOutcome {
            text: text.into(),
            is_error: true,
            proof: "error".to_owned(),
        }
    }

    /// The same outcome with a different proof word (for
    /// example "drafted" for a draft-don't-send tool).
    pub fn with_proof(mut self, word: impl Into<String>) -> ToolOutcome {
        self.proof = word.into();
        self
    }
}

/// How much a tool can do, which is what the ask policy
/// fences on. The class is a fact about the tool, named
/// by the family that registers it, never the model's
/// say-so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    /// Reads only, no door out of the device.
    ReadOnly,
    /// Reads over the network: a door out, so what the
    /// request carries matters.
    NetworkRead,
    /// Prepares something for the human to send or
    /// confirm; it does not act itself.
    DraftIntent,
    /// Reads the phone's own state.
    PhoneRead,
    /// Changes the phone or the world outside it.
    WorldActing,
    /// Touches sensitive information (location is the
    /// standing case).
    Sensitive,
}

impl ToolClass {
    /// The wire word for the class.
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolClass::ReadOnly => "read_only",
            ToolClass::NetworkRead => "network_read",
            ToolClass::DraftIntent => "draft_intent",
            ToolClass::PhoneRead => "phone_read",
            ToolClass::WorldActing => "world_acting",
            ToolClass::Sensitive => "sensitive",
        }
    }
}

/// What the loop needs to know about one tool before it
/// runs: the family it belongs to and its class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolInfo {
    /// The tool family name (schemas load per family).
    pub family: String,
    /// The tool's class, for the ask policy.
    pub class: ToolClass,
}

/// A registry the session resolves tool calls through.
pub trait ToolRegistry {
    /// Look up one tool by name and run it with the
    /// call's arguments, or report why it could not run.
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome;

    /// The tool schemas this registry offers, as the
    /// OpenAI-style tools array the loop validates calls
    /// against. The default is the empty set: no schemas,
    /// no validation, exactly the pre-Phase-6 behavior.
    /// Plain chat loads zero schemas, so a family offers
    /// its set only when the job needs that family.
    fn tool_schemas(&self) -> serde_json::Value {
        serde_json::json!([])
    }

    /// The family and class of one tool, for the ask
    /// policy, or `None` when this registry does not
    /// classify it (the policy then does not ask).
    fn tool_info(&self, _name: &str) -> Option<ToolInfo> {
        None
    }
}

/// The default registry: no tools are connected, so
/// every lookup returns the honest no-tools result.
pub struct EmptyRegistry;

impl ToolRegistry for EmptyRegistry {
    fn lookup(&self, _name: &str, _arguments: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error(NO_TOOLS_TEXT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registry_answers_honestly_for_any_name() {
        let r = EmptyRegistry;
        let out = r.lookup("read_file", &serde_json::json!({ "path": "a.txt" }));
        assert!(out.is_error);
        assert_eq!(out.text, NO_TOOLS_TEXT);
        assert!(out.text.contains("No tools are connected yet"));
        assert_eq!(out.proof, "error");
    }

    #[test]
    fn outcome_constructors_carry_their_proof_words() {
        let ok = ToolOutcome::ok("ran");
        assert!(!ok.is_error);
        assert_eq!(ok.proof, "executed");
        let err = ToolOutcome::error("broke");
        assert!(err.is_error);
        assert_eq!(err.proof, "error");
        let drafted = ToolOutcome::ok("draft ready").with_proof("drafted");
        assert_eq!(drafted.proof, "drafted");
        assert_eq!(drafted.text, "draft ready");
    }

    #[test]
    fn class_wire_words() {
        assert_eq!(ToolClass::ReadOnly.as_str(), "read_only");
        assert_eq!(ToolClass::NetworkRead.as_str(), "network_read");
        assert_eq!(ToolClass::DraftIntent.as_str(), "draft_intent");
        assert_eq!(ToolClass::PhoneRead.as_str(), "phone_read");
        assert_eq!(ToolClass::WorldActing.as_str(), "world_acting");
        assert_eq!(ToolClass::Sensitive.as_str(), "sensitive");
    }

    #[test]
    fn default_registry_offers_no_schemas_and_no_info() {
        let r = EmptyRegistry;
        assert_eq!(r.tool_schemas(), serde_json::json!([]));
        assert!(r.tool_info("anything").is_none());
    }
}
