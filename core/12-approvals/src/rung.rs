//! The permission ladder: the standing mode setting with four
//! rungs, in plain words. Rung numbers are the wire form used
//! in settings and in approval records: 0, 1, 2, 3.
//!
//! One rule outranks every rung, Full access included: the
//! BLOCKED floor in `crate::floor` is not a safeguard the
//! ladder can switch off. The Full access blurb says so.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One rung of the permission ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rung {
    /// Ask before each tool action, reads included.
    ConfirmEverything = 0,
    /// Read freely, ask before anything risky.
    ConfirmRisky = 1,
    /// Run on its own, with workspace and command safeguards.
    FullAuto = 2,
    /// No approvals for most actions. Some things always ask.
    FullAccess = 3,
}

impl Rung {
    /// The rung for a stored number. Unknown values clamp to
    /// Confirm risky, the safe middle. The clamp is silent
    /// here; callers that hold a notes list should use
    /// `from_u32_noted` so the clamp is on the record.
    pub fn from_u32(value: u32) -> Rung {
        match value {
            0 => Rung::ConfirmEverything,
            1 => Rung::ConfirmRisky,
            2 => Rung::FullAuto,
            3 => Rung::FullAccess,
            _ => Rung::ConfirmRisky,
        }
    }

    /// The rung for a stored number, with the clamp written
    /// into `notes` in plain words when it happens, so the
    /// diag channel can say the stored rung was not known.
    pub fn from_u32_noted(value: u32, notes: &mut Vec<String>) -> Rung {
        if value > 3 {
            notes.push(format!(
                "approvals: the stored permission rung {value} is not a known rung, so Confirm risky actions is in force instead"
            ));
        }
        Rung::from_u32(value)
    }

    /// The stored number for this rung.
    pub fn as_u32(self) -> u32 {
        self as u32
    }

    /// The rung name in plain words, as the settings sheet
    /// and the approval prompt show it.
    pub fn label(self) -> &'static str {
        match self {
            Rung::ConfirmEverything => "Confirm everything",
            Rung::ConfirmRisky => "Confirm risky actions",
            Rung::FullAuto => "Full auto",
            Rung::FullAccess => "Full access",
        }
    }

    /// What the rung means, in plain words. The Full access
    /// blurb carries the warning the plan requires: some
    /// things always ask, at every rung.
    pub fn blurb(self) -> &'static str {
        match self {
            Rung::ConfirmEverything => {
                "Ask before each tool action, reads included. Nothing runs until you answer."
            }
            Rung::ConfirmRisky => {
                "Read freely, and ask before edits, commands, and anything that changes the world."
            }
            Rung::FullAuto => {
                "Run on its own, with workspace and command safeguards still in place."
            }
            Rung::FullAccess => {
                "No approvals for most actions, and shown as a warning for that reason. Some things always ask, even here: blocked banking, authenticator, and crypto apps, the location ask, memory confirms, and playbook installs."
            }
        }
    }
}

impl Serialize for Rung {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(self.as_u32())
    }
}

impl<'de> Deserialize<'de> for Rung {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Rung, D::Error> {
        let value = u32::deserialize(deserializer)?;
        Ok(Rung::from_u32(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rung_numbers_round_trip() {
        for (value, rung) in [
            (0, Rung::ConfirmEverything),
            (1, Rung::ConfirmRisky),
            (2, Rung::FullAuto),
            (3, Rung::FullAccess),
        ] {
            assert_eq!(Rung::from_u32(value), rung);
            assert_eq!(rung.as_u32(), value);
        }
    }

    #[test]
    fn unknown_rung_clamps_to_confirm_risky_with_a_note() {
        assert_eq!(Rung::from_u32(99), Rung::ConfirmRisky);
        let mut notes = Vec::new();
        assert_eq!(Rung::from_u32_noted(99, &mut notes), Rung::ConfirmRisky);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("not a known rung"), "{}", notes[0]);
        let mut notes = Vec::new();
        assert_eq!(Rung::from_u32_noted(2, &mut notes), Rung::FullAuto);
        assert!(notes.is_empty());
    }

    #[test]
    fn full_access_blurb_warns_that_some_things_always_ask() {
        let blurb = Rung::FullAccess.blurb();
        assert!(blurb.contains("always ask"), "{blurb}");
        assert!(blurb.contains("location ask"), "{blurb}");
    }

    #[test]
    fn rung_serializes_as_its_number() {
        assert_eq!(serde_json::to_string(&Rung::FullAuto).expect("ser"), "2");
        let back: Rung = serde_json::from_str("7").expect("de");
        assert_eq!(back, Rung::ConfirmRisky);
    }
}
