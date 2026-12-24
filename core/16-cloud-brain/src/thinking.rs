//! The thinking ladder (NG10): the eight stored reasoning
//! levels, their labels, budget tokens, and wire spellings.
//!
//! This is a port of the original's `ThinkingLevel` enum
//! (agent/ThinkingLevel.kt). The user's pick is stored as a
//! level name and is never rewritten; resolution against a
//! model's own vocabulary happens per request in
//! `thinking_specs`. ULTRA is never offered as a new pick
//! anywhere; it stays readable from older stored data and
//! is treated everywhere as a synonym for MAX.
//!
//! `budget_tokens` mirrors the original's fixed table: the
//! table never clamps; clamping happens at resolution time
//! against the model's spec, in `thinking_specs`.

/// One rung of the thinking ladder, in rank order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThinkingLevel {
    Off,
    Minimal,
    Low,
    Medium,
    High,
    XHigh,
    Max,
    Ultra,
}

impl ThinkingLevel {
    /// Every level, in rank order.
    pub const ALL: [ThinkingLevel; 8] = [
        ThinkingLevel::Off,
        ThinkingLevel::Minimal,
        ThinkingLevel::Low,
        ThinkingLevel::Medium,
        ThinkingLevel::High,
        ThinkingLevel::XHigh,
        ThinkingLevel::Max,
        ThinkingLevel::Ultra,
    ];

    /// The pickable levels: every level except ULTRA, which
    /// no spec in the original ever offers as a new pick.
    pub const PICKABLE: [ThinkingLevel; 7] = [
        ThinkingLevel::Off,
        ThinkingLevel::Minimal,
        ThinkingLevel::Low,
        ThinkingLevel::Medium,
        ThinkingLevel::High,
        ThinkingLevel::XHigh,
        ThinkingLevel::Max,
    ];

    /// The display label, exactly as the original shows it.
    pub fn label(&self) -> &'static str {
        match self {
            ThinkingLevel::Off => "Off",
            ThinkingLevel::Minimal => "Minimal",
            ThinkingLevel::Low => "Low",
            ThinkingLevel::Medium => "Medium",
            ThinkingLevel::High => "High",
            ThinkingLevel::XHigh => "X-High",
            ThinkingLevel::Max => "Max",
            ThinkingLevel::Ultra => "Ultra",
        }
    }

    /// The stored name: the lowercase enum word the shell
    /// persists for a pick ("off", "minimal", ..., "ultra").
    pub fn name(&self) -> &'static str {
        match self {
            ThinkingLevel::Off => "off",
            ThinkingLevel::Minimal => "minimal",
            ThinkingLevel::Low => "low",
            ThinkingLevel::Medium => "medium",
            ThinkingLevel::High => "high",
            ThinkingLevel::XHigh => "xhigh",
            ThinkingLevel::Max => "max",
            ThinkingLevel::Ultra => "ultra",
        }
    }

    /// The wire spelling: OFF is "none"; every other level
    /// is its lowercase name. This is the vocabulary catalog
    /// effort lists and provider doors speak.
    pub fn wire(&self) -> &'static str {
        match self {
            ThinkingLevel::Off => "none",
            other => other.name(),
        }
    }

    /// Position on the ladder, the basis for nearest-weaker
    /// clamping. OFF is 0, ULTRA is 7.
    pub fn rank(&self) -> u8 {
        *self as u8
    }

    /// The fixed budget table, in tokens. Intermediate
    /// presets only: resolution supplies the real minimum
    /// and maximum from the model's spec and clamps there.
    pub fn budget_tokens(&self) -> u64 {
        match self {
            ThinkingLevel::Off => 0,
            ThinkingLevel::Minimal => 512,
            ThinkingLevel::Low => 1_024,
            ThinkingLevel::Medium => 4_096,
            ThinkingLevel::High => 16_384,
            ThinkingLevel::XHigh => 24_576,
            ThinkingLevel::Max | ThinkingLevel::Ultra => 32_768,
        }
    }

    /// Read a stored level name (the shell's persisted
    /// form). Accepts the enum words case-insensitively,
    /// plus "none" as OFF, since a stored word and a wire
    /// word can meet in the custom-level maps. Anything
    /// else is `None`: an unknown stored word names no
    /// level, and callers fall back rather than guess.
    pub fn from_stored(value: &str) -> Option<ThinkingLevel> {
        let folded = value.trim().to_lowercase();
        ThinkingLevel::ALL
            .iter()
            .find(|level| level.name() == folded || level.wire() == folded)
            .copied()
    }

    /// Read a catalog or provider-reported effort word, the
    /// original's `parse`: the word is matched against each
    /// level's WIRE spelling, case-insensitively. "off" is
    /// not a wire word and parses to `None`; OFF is spelled
    /// "none" on the wire.
    pub fn parse_wire(value: &str) -> Option<ThinkingLevel> {
        let folded = value.to_lowercase();
        ThinkingLevel::ALL
            .iter()
            .find(|level| level.wire() == folded)
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_budgets_and_ranks_match_the_original_table() {
        let table: [(ThinkingLevel, &str, u64); 8] = [
            (ThinkingLevel::Off, "Off", 0),
            (ThinkingLevel::Minimal, "Minimal", 512),
            (ThinkingLevel::Low, "Low", 1_024),
            (ThinkingLevel::Medium, "Medium", 4_096),
            (ThinkingLevel::High, "High", 16_384),
            (ThinkingLevel::XHigh, "X-High", 24_576),
            (ThinkingLevel::Max, "Max", 32_768),
            (ThinkingLevel::Ultra, "Ultra", 32_768),
        ];
        for (i, (level, label, budget)) in table.iter().enumerate() {
            assert_eq!(level.label(), *label);
            assert_eq!(level.budget_tokens(), *budget);
            assert_eq!(level.rank() as usize, i);
        }
    }

    #[test]
    fn wire_spellings_use_none_for_off() {
        assert_eq!(ThinkingLevel::Off.wire(), "none");
        assert_eq!(ThinkingLevel::XHigh.wire(), "xhigh");
        assert_eq!(ThinkingLevel::Ultra.wire(), "ultra");
        for level in ThinkingLevel::ALL {
            assert_eq!(ThinkingLevel::parse_wire(level.wire()), Some(level));
        }
        // "off" is a stored word, not a wire word.
        assert_eq!(ThinkingLevel::parse_wire("off"), None);
        assert_eq!(ThinkingLevel::parse_wire("HIGH"), Some(ThinkingLevel::High));
    }

    #[test]
    fn stored_names_round_trip_and_reject_junk() {
        for level in ThinkingLevel::ALL {
            assert_eq!(ThinkingLevel::from_stored(level.name()), Some(level));
        }
        assert_eq!(
            ThinkingLevel::from_stored(" High "),
            Some(ThinkingLevel::High)
        );
        assert_eq!(ThinkingLevel::from_stored("none"), Some(ThinkingLevel::Off));
        assert_eq!(ThinkingLevel::from_stored("custom"), None);
        assert_eq!(ThinkingLevel::from_stored(""), None);
    }

    #[test]
    fn ultra_is_never_pickable() {
        assert!(!ThinkingLevel::PICKABLE.contains(&ThinkingLevel::Ultra));
        assert_eq!(ThinkingLevel::PICKABLE.len(), 7);
    }
}
