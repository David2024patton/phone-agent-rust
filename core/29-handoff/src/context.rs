//! The context package that moves at a handoff.
//!
//! The package is built from the phone's saved state only:
//! the thread's stored messages and the run record, handed in
//! as a [`SavedThreadState`] whose `persisted` flag the
//! caller sets only when the state was read back from the
//! store. Unsaved in-flight buffers are refused by
//! construction: there is no builder input for them, and a
//! state not marked persisted does not build.
//!
//! The shape is named and versioned ([`PACKAGE_VERSION`]),
//! serializes to JSON, and round-trips exactly, which the
//! tests pin. Size and count caps come from the `handoff_*`
//! named settings through the placement policy; this module
//! measures the package, the policy judges it.

use serde::{Deserialize, Serialize};

/// The context package format version. A receiver that does
/// not know this version refuses the package, and the run
/// stays on the phone.
pub const PACKAGE_VERSION: u32 = 1;

/// One saved message, as stored in the thread record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextMessage {
    /// The role word as stored ("user", "assistant", "tool").
    pub role: String,
    /// The message text, exactly as saved.
    pub text: String,
    /// The tool name, when this message is a tool result.
    pub tool_name: Option<String>,
    /// The tool call id this result answers, when known.
    pub tool_call_id: Option<String>,
}

/// The run record's summary half, as saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSnapshot {
    /// Steps completed and recorded so far.
    pub steps_completed: u32,
    /// Tool results recorded so far.
    pub tool_results: u32,
    /// The most recent tool's name, when any.
    pub last_tool_name: Option<String>,
}

/// Saved state handed to the builder. `persisted` is the
/// caller's word that this state was read from the thread
/// store and the run record, not assembled from live buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedThreadState {
    /// The thread id, as stored.
    pub thread_id: String,
    /// The run id, as stored.
    pub run_id: String,
    /// The stored messages, oldest first.
    pub messages: Vec<ContextMessage>,
    /// The stored run summary.
    pub run: RunSnapshot,
    /// True only when read back from saved state.
    pub persisted: bool,
}

/// Why a package did not build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextError {
    /// The state was not marked as read from saved state.
    NotSaved,
}

impl ContextError {
    /// The stable reason name carried in diag and telemetry.
    pub fn reason_name(self) -> &'static str {
        match self {
            ContextError::NotSaved => "context_not_saved",
        }
    }
}

/// The versioned package that moves at a handoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextPackage {
    /// The format version ([`PACKAGE_VERSION`]).
    pub version: u32,
    /// The thread the run belongs to.
    pub thread_id: String,
    /// The run that continues on the server.
    pub run_id: String,
    /// The saved messages, oldest first.
    pub messages: Vec<ContextMessage>,
    /// The saved run summary.
    pub run: RunSnapshot,
}

impl ContextPackage {
    /// Build a package from saved state. Refuses state the
    /// caller cannot vouch was read from the store.
    pub fn build(state: &SavedThreadState) -> Result<ContextPackage, ContextError> {
        if !state.persisted {
            return Err(ContextError::NotSaved);
        }
        Ok(ContextPackage {
            version: PACKAGE_VERSION,
            thread_id: state.thread_id.clone(),
            run_id: state.run_id.clone(),
            messages: state.messages.clone(),
            run: state.run.clone(),
        })
    }

    /// The package size in bytes, in its JSON form: the size
    /// the placement caps judge.
    pub fn byte_len(&self) -> u64 {
        serde_json::to_string(self)
            .map(|s| s.len() as u64)
            .unwrap_or(0)
    }

    /// The saved message count the placement caps judge.
    pub fn message_count(&self) -> u32 {
        self.messages.len() as u32
    }

    /// Serialize for the move.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Parse a received package. A version this build does
    /// not know is refused, never guessed at.
    pub fn from_json(text: &str) -> Option<ContextPackage> {
        let pkg: ContextPackage = serde_json::from_str(text).ok()?;
        if pkg.version != PACKAGE_VERSION {
            return None;
        }
        Some(pkg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> SavedThreadState {
        SavedThreadState {
            thread_id: "t-1".to_owned(),
            run_id: "r-1".to_owned(),
            messages: vec![
                ContextMessage {
                    role: "user".to_owned(),
                    text: "build the thing".to_owned(),
                    tool_name: None,
                    tool_call_id: None,
                },
                ContextMessage {
                    role: "tool".to_owned(),
                    text: "file written".to_owned(),
                    tool_name: Some("write_file".to_owned()),
                    tool_call_id: Some("call-1".to_owned()),
                },
            ],
            run: RunSnapshot {
                steps_completed: 3,
                tool_results: 1,
                last_tool_name: Some("write_file".to_owned()),
            },
            persisted: true,
        }
    }

    #[test]
    fn round_trip_is_exact() {
        let pkg = ContextPackage::build(&state()).expect("saved state builds");
        let back = ContextPackage::from_json(&pkg.to_json()).expect("own version parses");
        assert_eq!(pkg, back);
        assert_eq!(pkg.version, PACKAGE_VERSION);
        assert_eq!(pkg.message_count(), 2);
        assert!(pkg.byte_len() > 0);
    }

    #[test]
    fn unsaved_state_is_refused() {
        let mut s = state();
        s.persisted = false;
        assert_eq!(ContextPackage::build(&s), Err(ContextError::NotSaved));
    }

    #[test]
    fn unknown_version_is_refused() {
        let pkg = ContextPackage::build(&state()).expect("saved state builds");
        let mut v: serde_json::Value = serde_json::from_str(&pkg.to_json()).expect("json parses");
        v["version"] = serde_json::json!(99);
        assert_eq!(ContextPackage::from_json(&v.to_string()), None);
    }
}
