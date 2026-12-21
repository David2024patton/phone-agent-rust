//! The voice device gate: the plain-words check that runs
//! before any recording or transcription starts.
//!
//! Every refusal says why, in words a person can act on:
//! voice is off, the chosen road is not built yet, or the
//! phone is under the free memory floor (naming both
//! numbers). Nothing here measures the phone itself; the
//! caller reads the free memory and passes it in, so the
//! verdict is a pure function and fully testable.

use crate::road::Road;

/// The gate's answer: whether voice work may start, and
/// the plain-words reason either way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateVerdict {
    /// True when voice work may start.
    pub ok: bool,
    /// Why, in plain words. On a refusal this is the text
    /// a surface shows the user.
    pub reason: String,
}

/// Judge one voice start.
///
/// Refusals, in order: voice off under its master switch;
/// the on-device road, which arrives in Phase 13 part two
/// and is gated on the feed decision; free memory under
/// the floor, naming the free amount and the floor.
pub fn device_gate(
    voice_enabled: bool,
    road: Road,
    free_ram_mb: u64,
    min_free_mb: u64,
) -> GateVerdict {
    if !voice_enabled {
        return GateVerdict {
            ok: false,
            reason: "Voice is off. Turn it on with voice_enabled = true in the settings file to use voice.".to_owned(),
        };
    }
    if road == Road::OnDevice {
        return GateVerdict {
            ok: false,
            reason: "The on-device Whisper road is not built yet. It arrives in Phase 13 part two, gated on the feed decision. Use the server road for now.".to_owned(),
        };
    }
    if free_ram_mb < min_free_mb {
        return GateVerdict {
            ok: false,
            reason: format!(
                "Not enough free memory for voice work: {free_ram_mb} MB free, and the floor is {min_free_mb} MB."
            ),
        };
    }
    GateVerdict {
        ok: true,
        reason: "Voice is on, the server road is ready, and the phone clears the memory floor."
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_off_refuses_and_says_how_to_turn_it_on() {
        let v = device_gate(false, Road::Server, 1024, 256);
        assert!(!v.ok);
        assert!(v.reason.contains("Voice is off"));
        assert!(v.reason.contains("voice_enabled = true"));
    }

    #[test]
    fn on_device_road_refuses_with_the_part_two_reason() {
        let v = device_gate(true, Road::OnDevice, 1024, 256);
        assert!(!v.ok);
        assert!(v.reason.contains("Phase 13 part two"));
        assert!(v.reason.contains("feed decision"));
    }

    #[test]
    fn low_memory_refuses_naming_both_numbers() {
        let v = device_gate(true, Road::Server, 128, 256);
        assert!(!v.ok);
        assert!(v.reason.contains("128 MB free"));
        assert!(v.reason.contains("floor is 256 MB"));
    }

    #[test]
    fn memory_exactly_at_the_floor_passes() {
        let v = device_gate(true, Road::Server, 256, 256);
        assert!(v.ok);
    }

    #[test]
    fn healthy_server_road_passes() {
        let v = device_gate(true, Road::Server, 4096, 256);
        assert!(v.ok);
        assert!(!v.reason.is_empty());
    }

    #[test]
    fn voice_off_wins_over_the_other_refusals() {
        // The first refusal in the order is the one shown:
        // with voice off, the user is told that, not a
        // memory number.
        let v = device_gate(false, Road::OnDevice, 0, 256);
        assert!(!v.ok);
        assert!(v.reason.contains("Voice is off"));
    }
}
