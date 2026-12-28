//! The pairing step of the start flow: pair Alpha83
//! with the phone's own wireless debugging from
//! inside the app, the road the Shizuku manager uses
//! on Android 11 and later.
//!
//! The user turns on wireless debugging in system
//! settings, opens its pair screen, and types the
//! six-digit pairing code it shows into Alpha83. The
//! pairing exchange then runs between Alpha83 and
//! the phone itself: no computer, no separate app.
//!
//! The pairing code is a credential. This module is
//! where that rule is enforced in the core:
//! - [`PairingCode`] never implements Display, never
//!   serializes, and its Debug print is a fixed
//!   redacted word.
//! - No line this module builds for the user or for
//!   diagnostics ever carries the code.
//! - The code is handed to the shell's pairing
//!   exchange through one named accessor and nowhere
//!   else.

use crate::config::PrivilegeConfig;

/// A wireless debugging pairing code: exactly six
/// ASCII digits, as the system's pair screen shows.
///
/// The code is a credential. It is never logged,
/// never put in a diagnostic line, a telemetry
/// event, a capture, or a test fixture, and this
/// type makes the easy mistakes impossible: no
/// Display, no Serialize, and a Debug print that is
/// always the same redacted word.
pub struct PairingCode {
    digits: String,
}

/// Why a pairing code was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingCodeError {
    /// The text was not exactly six characters.
    WrongLength,
    /// A character was not an ASCII digit.
    NotDigits,
}

impl PairingCode {
    /// Build a code from typed text. The text is
    /// trimmed first; anything that is not exactly
    /// six ASCII digits is refused.
    pub fn new(text: &str) -> Result<PairingCode, PairingCodeError> {
        let trimmed = text.trim();
        if trimmed.chars().count() != 6 {
            return Err(PairingCodeError::WrongLength);
        }
        if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PairingCodeError::NotDigits);
        }
        Ok(PairingCode {
            digits: trimmed.to_owned(),
        })
    }

    /// The one road out: the shell's pairing
    /// exchange reads the digits here, uses them for
    /// the exchange, and drops the code. Nothing else
    /// in the app calls this.
    pub fn expose_for_pairing_exchange(&self) -> &str {
        &self.digits
    }

    /// The fixed redacted word any surface may show
    /// in place of the code.
    pub fn redacted() -> &'static str {
        "pairing code (hidden)"
    }
}

impl std::fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(PairingCode::redacted())
    }
}

/// The plain steps the pairing surface shows, in
/// order. One job: the words of the road, so the
/// shell renders exactly what the core plans.
pub fn pairing_steps() -> [&'static str; 4] {
    [
        "Open system Settings, then Developer options, then Wireless debugging, and turn it on.",
        "On that screen, tap Pair device with pairing code. The phone shows a code and a pairing port.",
        "Type the code here in Alpha83 and tap Pair. Alpha83 pairs with your own phone; no computer is involved.",
        "Pairing is stored on the phone. It survives a reboot, so the restart after a reboot never asks for a new code.",
    ]
}

/// The plan for one pairing attempt: where it goes
/// and how long it may run. Built from the config so
/// no port or timeout is a literal in the flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingPlan {
    /// The host the pairing exchange connects to:
    /// always this phone.
    pub host: &'static str,
    /// The pairing port the system's pair screen
    /// shows. The shell supplies it; it changes on
    /// every pair screen open, so it is never a
    /// setting and never stored past the attempt.
    pub pairing_port: u32,
    /// How long the attempt may run, from the named
    /// setting.
    pub timeout_ms: u64,
}

/// Build the plan for one pairing attempt on the
/// given pairing port.
pub fn plan(config: &PrivilegeConfig, pairing_port: u32) -> PairingPlan {
    PairingPlan {
        host: "127.0.0.1",
        pairing_port,
        timeout_ms: config.pairing_timeout_ms,
    }
}

/// The user line for a refused pairing code. It
/// never carries the typed text.
pub fn code_refusal_line(error: PairingCodeError) -> &'static str {
    match error {
        PairingCodeError::WrongLength => {
            "That code is not six digits. Check the code on the wireless debugging screen and type it again."
        }
        PairingCodeError::NotDigits => {
            "The pairing code is digits only. Check the code on the wireless debugging screen and type it again."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_six_digit_code_is_accepted() {
        // A shape check only: the digits here are a
        // made-up fixture, not a real pairing code.
        let code = PairingCode::new(" 123456 ").expect("six digits");
        assert_eq!(code.expose_for_pairing_exchange(), "123456");
    }

    #[test]
    fn wrong_shapes_are_refused() {
        assert_eq!(
            PairingCode::new("12345").unwrap_err(),
            PairingCodeError::WrongLength
        );
        assert_eq!(
            PairingCode::new("1234567").unwrap_err(),
            PairingCodeError::WrongLength
        );
        assert_eq!(
            PairingCode::new("12345a").unwrap_err(),
            PairingCodeError::NotDigits
        );
        assert_eq!(
            PairingCode::new("").unwrap_err(),
            PairingCodeError::WrongLength
        );
    }

    #[test]
    fn the_code_never_prints() {
        let code = PairingCode::new("123456").expect("six digits");
        let printed = format!("{code:?}");
        assert_eq!(printed, "pairing code (hidden)");
        assert!(!printed.contains("123456"));
    }

    #[test]
    fn refusal_lines_never_carry_the_typed_text() {
        for error in [PairingCodeError::WrongLength, PairingCodeError::NotDigits] {
            let line = code_refusal_line(error);
            assert!(!line.contains("12345"));
        }
    }

    #[test]
    fn the_plan_uses_the_named_timeout_and_the_given_port() {
        let config = PrivilegeConfig::default();
        let plan = plan(&config, 37123);
        assert_eq!(plan.host, "127.0.0.1");
        assert_eq!(plan.pairing_port, 37123);
        assert_eq!(plan.timeout_ms, config.pairing_timeout_ms);
    }

    #[test]
    fn the_steps_name_no_separate_app() {
        for step in pairing_steps() {
            assert!(!step.to_lowercase().contains("shizuku"));
        }
    }
}
