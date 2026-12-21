//! App references and tiers: how much the approvals engine
//! trusts an app the hands may meet.

use serde::{Deserialize, Serialize};

/// A reference to an app, as the host reports it: the
/// package name, plus a category word when the host knows
/// one ("finance", "authenticator", "crypto", or any other
/// word; only the named few drive the category guess).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AppRef {
    /// The Android package name.
    pub package: String,
    /// A host-supplied category word, or None.
    pub category: Option<String>,
}

impl AppRef {
    /// An app reference with no category word.
    pub fn new(package: impl Into<String>) -> AppRef {
        AppRef {
            package: package.into(),
            category: None,
        }
    }

    /// An app reference with a host-supplied category word.
    pub fn with_category(package: impl Into<String>, category: impl Into<String>) -> AppRef {
        AppRef {
            package: package.into(),
            category: Some(category.into()),
        }
    }
}

/// The tier an app sits in. The order of checks lives in
/// `crate::tierbook::TierBook::tier_of`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tier {
    /// On the bundled floor: banking, authenticator, or
    /// crypto. Always blocked, no override, no softening.
    #[serde(rename = "blocked_floor")]
    BlockedFloor,
    /// Looks like finance, authentication, or crypto by
    /// category. A guess: David can re-tier it himself.
    #[serde(rename = "blocked_category")]
    BlockedCategory,
    /// A known app: the rung rules decide.
    #[serde(rename = "known")]
    Known,
    /// Not known at all: asks at every rung.
    #[serde(rename = "unknown")]
    Unknown,
}

impl Tier {
    /// The tier word as stored in the overrides file.
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::BlockedFloor => "blocked_floor",
            Tier::BlockedCategory => "blocked_category",
            Tier::Known => "known",
            Tier::Unknown => "unknown",
        }
    }

    /// The tier for a stored word, or None when the word is
    /// not a tier.
    pub fn from_word(word: &str) -> Option<Tier> {
        match word {
            "blocked_floor" => Some(Tier::BlockedFloor),
            "blocked_category" => Some(Tier::BlockedCategory),
            "known" => Some(Tier::Known),
            "unknown" => Some(Tier::Unknown),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_words_round_trip() {
        for tier in [
            Tier::BlockedFloor,
            Tier::BlockedCategory,
            Tier::Known,
            Tier::Unknown,
        ] {
            assert_eq!(Tier::from_word(tier.as_str()), Some(tier));
            let json = serde_json::to_string(&tier).expect("ser");
            assert_eq!(json, format!("\"{}\"", tier.as_str()));
        }
        assert_eq!(Tier::from_word("bogus"), None);
    }
}
