//! Pairing: the shared shape both sides speak, and
//! the gate the phone enforces before a computer joins
//! the registry.
//!
//! The computer side shows a QR code carrying one JSON
//! payload:
//!
//! `{v, device_id, name, door, remote_control, token}`
//!
//! - `v` is the payload version (1 today).
//! - `door` is the line address the phone opens the
//!   websocket line to. It is pairing material's
//!   neighbour, not a secret, but it still never rides
//!   a diagnostic line or a pulse in this module: diag
//!   carries the device id and reason names only.
//! - `remote_control` is the computer side's own named
//!   on/off setting, stated in the payload by the side
//!   that holds it. Its safe posture is off until the
//!   user turns it on, and the gate here is the phone's
//!   half of that posture: a payload that does not
//!   affirmatively carry `remote_control: true` is
//!   refused, so a computer whose setting is off (it
//!   would not be showing a code at all) or a stale or
//!   hand-made code can never pair.
//! - `token` is the pairing secret. It is credential
//!   material: [`PairingToken`] has no `Debug` or
//!   `Display` that prints it, it is never serialized
//!   into the registry (the registry stores the device,
//!   not the secret; the line layer receives the token
//!   from the pairing outcome in memory only), and no
//!   string this module builds for diag or telemetry
//!   contains it. Tests pin all three.

use serde::Deserialize;

use crate::LinkConfig;

/// The payload version this build speaks.
pub const PAIRING_PAYLOAD_VERSION: u32 = 1;

/// The pairing secret, wrapped so it cannot leak
/// through formatting. The only way out is
/// [`PairingToken::expose_for_line`], named so every
/// call site that hands it to the line layer is
/// greppable.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingToken(String);

impl PairingToken {
    /// Hand the secret to the line layer that must
    /// present it when the line opens. Callers never
    /// log the return value.
    pub fn expose_for_line(&self) -> &str {
        &self.0
    }

    /// Length only, for caps and counts. Never the
    /// value.
    pub fn len_chars(&self) -> usize {
        self.0.chars().count()
    }

    /// True when the secret is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for PairingToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PairingToken([redacted])")
    }
}

impl std::fmt::Display for PairingToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

/// One parsed pairing payload, gated and ready to
/// become a registry device plus a line opening.
#[derive(Debug, Clone, PartialEq)]
pub struct PairingOffer {
    /// The computer's stable device id.
    pub device_id: String,
    /// The computer's display name, capped by the
    /// caller through the config check in [`gate`].
    pub name: String,
    /// The line address. Held in memory and in the
    /// registry record (the registry is the user's own
    /// device list on their own phone); never in diag.
    pub door: String,
    /// The pairing secret, in memory only.
    pub token: PairingToken,
}

/// The wire shape, private: parsing goes through
/// [`gate`] so no caller can skip the checks.
#[derive(Debug, Deserialize)]
struct PairingPayload {
    v: u32,
    device_id: String,
    name: String,
    door: String,
    #[serde(default)]
    remote_control: bool,
    token: String,
}

/// Why a pairing was refused, as a stable reason name
/// for diag and telemetry plus plain words for the
/// user surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingRefusal {
    /// The module's master switch is off.
    LinkDisabled,
    /// The payload is over the named cap.
    PayloadTooLarge,
    /// The payload is not the pairing shape.
    Malformed,
    /// The payload version is not one this build speaks.
    VersionUnsupported,
    /// The computer side's Remote Control setting is
    /// off or not affirmatively shown on. This is the
    /// pairing gate the release is named for.
    RemoteControlOff,
    /// A required field is empty.
    MissingField,
    /// The display name is over the named cap.
    NameTooLong,
}

impl PairingRefusal {
    /// The stable reason name for diag and pulses.
    pub fn name(self) -> &'static str {
        match self {
            PairingRefusal::LinkDisabled => "link_disabled",
            PairingRefusal::PayloadTooLarge => "payload_too_large",
            PairingRefusal::Malformed => "malformed",
            PairingRefusal::VersionUnsupported => "version_unsupported",
            PairingRefusal::RemoteControlOff => "remote_control_off",
            PairingRefusal::MissingField => "missing_field",
            PairingRefusal::NameTooLong => "name_too_long",
        }
    }

    /// Plain words for the pairing surface.
    pub fn plain(self) -> &'static str {
        match self {
            PairingRefusal::LinkDisabled => {
                "Device link is switched off in settings, so no computer can pair."
            }
            PairingRefusal::PayloadTooLarge => {
                "That pairing code is too large to be a pairing code. Nothing was paired."
            }
            PairingRefusal::Malformed => {
                "That code is not a computer pairing code. Nothing was paired."
            }
            PairingRefusal::VersionUnsupported => {
                "That pairing code is from a newer version than this app speaks. Nothing was paired."
            }
            PairingRefusal::RemoteControlOff => {
                "That computer has Remote Control switched off, so pairing is refused. Turn on Remote Control on the computer to show a pairing code."
            }
            PairingRefusal::MissingField => {
                "That pairing code is missing a piece it needs. Nothing was paired."
            }
            PairingRefusal::NameTooLong => {
                "That computer's name is too long to pair with. Nothing was paired."
            }
        }
    }
}

/// Parse and gate one scanned pairing payload. Every
/// check runs before any offer exists, in this order:
/// master switch, size cap, shape, version, the
/// computer-side Remote Control gate, required fields,
/// name cap.
pub fn gate(config: &LinkConfig, payload_text: &str) -> Result<PairingOffer, PairingRefusal> {
    if !config.enabled {
        return Err(PairingRefusal::LinkDisabled);
    }
    if payload_text.chars().count() > config.pairing_payload_max_chars as usize {
        return Err(PairingRefusal::PayloadTooLarge);
    }
    let payload: PairingPayload =
        serde_json::from_str(payload_text).map_err(|_| PairingRefusal::Malformed)?;
    if payload.v != PAIRING_PAYLOAD_VERSION {
        return Err(PairingRefusal::VersionUnsupported);
    }
    if !payload.remote_control {
        return Err(PairingRefusal::RemoteControlOff);
    }
    if payload.device_id.trim().is_empty()
        || payload.name.trim().is_empty()
        || payload.door.trim().is_empty()
        || payload.token.trim().is_empty()
    {
        return Err(PairingRefusal::MissingField);
    }
    if payload.name.chars().count() > config.device_name_max_chars as usize {
        return Err(PairingRefusal::NameTooLong);
    }
    Ok(PairingOffer {
        device_id: payload.device_id,
        name: payload.name,
        door: payload.door,
        token: PairingToken(payload.token),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> LinkConfig {
        LinkConfig {
            enabled: true,
            sheet_label: "Devices".to_owned(),
            all_label: "All devices".to_owned(),
            remote_label: "Remote".to_owned(),
            empty_text: "No devices connected".to_owned(),
            connect_label: "Connect a Computer...".to_owned(),
            pairing_hint: "hint".to_owned(),
            pairing_payload_max_chars: 2_048,
            device_name_max_chars: 60,
            max_devices: 16,
            reconnect_base_delay_ms: 2_000,
            reconnect_max_delay_ms: 30_000,
            reconnect_max_attempts: 3,
            run_frame_label: "Started on".to_owned(),
        }
    }

    fn payload(remote_control: bool) -> String {
        format!(
            "{{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://100.64.0.2:9/line\",\"remote_control\":{remote_control},\"token\":\"pair-secret-123\"}}"
        )
    }

    #[test]
    fn pairing_refused_when_computer_side_setting_is_off() {
        // The release's named gate: the computer side's
        // Remote Control setting off means no pairing,
        // proven at this seam.
        let err = gate(&config(), &payload(false)).unwrap_err();
        assert_eq!(err, PairingRefusal::RemoteControlOff);
        assert_eq!(err.name(), "remote_control_off");
    }

    #[test]
    fn pairing_refused_when_setting_not_shown_on() {
        // Absent reads as off: the safe posture.
        let text = "{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://x\",\"token\":\"pair-secret-123\"}";
        assert_eq!(
            gate(&config(), text).unwrap_err(),
            PairingRefusal::RemoteControlOff
        );
    }

    #[test]
    fn pairing_accepted_when_setting_is_on() {
        let offer = gate(&config(), &payload(true)).expect("on pairs");
        assert_eq!(offer.device_id, "pc-1");
        assert_eq!(offer.name, "Desk");
        assert_eq!(offer.token.len_chars(), "pair-secret-123".len());
        assert!(!offer.token.is_empty());
    }

    #[test]
    fn token_never_prints() {
        let offer = gate(&config(), &payload(true)).expect("on pairs");
        let debug = format!("{:?}", offer.token);
        let display = format!("{}", offer.token);
        let offer_debug = format!("{:?}", offer);
        assert!(!debug.contains("pair-secret-123"), "debug leaked: {debug}");
        assert!(!display.contains("pair-secret-123"));
        assert!(
            !offer_debug.contains("pair-secret-123"),
            "offer debug leaked"
        );
        assert!(offer_debug.contains("[redacted]"));
    }

    #[test]
    fn refusal_words_never_carry_the_payload() {
        for refusal in [
            PairingRefusal::LinkDisabled,
            PairingRefusal::PayloadTooLarge,
            PairingRefusal::Malformed,
            PairingRefusal::VersionUnsupported,
            PairingRefusal::RemoteControlOff,
            PairingRefusal::MissingField,
            PairingRefusal::NameTooLong,
        ] {
            assert!(!refusal.plain().contains("pair-secret-123"));
            assert!(!refusal.name().contains("pair-secret-123"));
        }
    }

    #[test]
    fn malformed_and_oversize_and_version_refuse() {
        assert_eq!(
            gate(&config(), "not json").unwrap_err(),
            PairingRefusal::Malformed
        );
        let big = "x".repeat(2_049);
        assert_eq!(
            gate(&config(), &big).unwrap_err(),
            PairingRefusal::PayloadTooLarge
        );
        let v2 = payload(true).replace("\"v\":1", "\"v\":2");
        assert_eq!(
            gate(&config(), &v2).unwrap_err(),
            PairingRefusal::VersionUnsupported
        );
    }

    #[test]
    fn disabled_link_refuses_before_parsing() {
        let mut off = config();
        off.enabled = false;
        assert_eq!(
            gate(&off, &payload(true)).unwrap_err(),
            PairingRefusal::LinkDisabled
        );
    }
}
