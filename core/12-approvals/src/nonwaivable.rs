//! The non-waivable list: the closed set of asks that land
//! at every rung, Full access included, and never take a
//! standing answer. The list is closed on purpose; adding a
//! member is a plan change, not a settings change.

use serde::{Deserialize, Serialize};

/// One member of the non-waivable list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NonWaivable {
    /// The BLOCKED floor itself. (In `crate::decide` the
    /// floor denies outright before an ask could be built;
    /// the marker exists so callers can name the reason.)
    #[serde(rename = "blocked_floor")]
    BlockedFloor,
    /// The location ask: sharing where the phone is.
    #[serde(rename = "location_ask")]
    LocationAsk,
    /// A confirm before tool-derived material is saved into
    /// memory.
    #[serde(rename = "memory_confirm")]
    MemoryConfirm,
    /// Installing a playbook.
    #[serde(rename = "playbook_install")]
    PlaybookInstall,
    /// A screenshot leaving the app. This member was
    /// added by HARNESS-PLAN Phase 8 step 2 (perception
    /// asks approvals before any screenshot leaves the
    /// module), which is the plan change that orders it.
    #[serde(rename = "screenshot_ask")]
    ScreenshotAsk,
}

impl NonWaivable {
    /// What this member is, in plain words, for the prompt
    /// and the rung label.
    pub fn label(self) -> &'static str {
        match self {
            NonWaivable::BlockedFloor => {
                "The blocked app floor: banking, authenticator, and crypto apps always stop here."
            }
            NonWaivable::LocationAsk => {
                "The location ask: sharing where the phone is always needs a real answer from you."
            }
            NonWaivable::MemoryConfirm => {
                "A memory confirm: saving something the tools worked out into memory always needs a real answer from you."
            }
            NonWaivable::PlaybookInstall => {
                "A playbook install: adding a new playbook always needs a real answer from you."
            }
            NonWaivable::ScreenshotAsk => {
                "A screenshot leaving the app: a picture of the screen always needs a real answer from you."
            }
        }
    }

    /// The wire word for this member.
    pub fn as_str(self) -> &'static str {
        match self {
            NonWaivable::BlockedFloor => "blocked_floor",
            NonWaivable::LocationAsk => "location_ask",
            NonWaivable::MemoryConfirm => "memory_confirm",
            NonWaivable::PlaybookInstall => "playbook_install",
            NonWaivable::ScreenshotAsk => "screenshot_ask",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_words_and_labels() {
        for (member, word) in [
            (NonWaivable::BlockedFloor, "blocked_floor"),
            (NonWaivable::LocationAsk, "location_ask"),
            (NonWaivable::MemoryConfirm, "memory_confirm"),
            (NonWaivable::PlaybookInstall, "playbook_install"),
            (NonWaivable::ScreenshotAsk, "screenshot_ask"),
        ] {
            assert_eq!(member.as_str(), word);
            let json = serde_json::to_string(&member).expect("ser");
            assert_eq!(json, format!("\"{word}\""));
            assert!(!member.label().is_empty());
        }
    }
}
