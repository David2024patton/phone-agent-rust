//! Module 30-device-link: the Phase 14 connection
//! release. The phone is the seat and the user's own
//! computer is an arm it reaches: this module owns the
//! phone side of that reach, in four one-job parts.
//!
//! - `pairing` owns the shared pairing shape: the JSON
//!   the computer side shows as a QR code while its own
//!   named Remote Control setting is on, and the gate
//!   that refuses pairing when that setting is off or
//!   not affirmatively shown on. Pairing material is
//!   credential material: it is never logged, never put
//!   on a diagnostic line, and never rides a telemetry
//!   pulse. The token type in `pairing` prints nothing
//!   but a redaction marker, and tests pin that.
//! - `registry` owns the paired device registry and
//!   the Devices sheet model: the All devices / Remote
//!   split from the Antigravity study notes, search, the
//!   honest empty state, and one connect row. A device's
//!   connection state is read from the registry's real
//!   state, which only the line module's outcomes move;
//!   the sheet never invents a state.
//! - `line` owns the secure always-open line shape:
//!   the websocket frame kinds the earlier Phase 14
//!   steps ride on, frame encode and decode, and the
//!   reconnect state machine. A dropped line marks its
//!   device unreachable and fails any in-flight handoff
//!   through the failure path with a plain reason name.
//!   Reconnect pacing is named settings, and the tries
//!   stop at the named cap: no hang, no silent retry
//!   loop.
//! - `runframe` owns the "start a run" framing: a run
//!   started against a paired computer is framed that
//!   way in the run record shape, only when the
//!   placement gate seam allows it and the device is
//!   reachable, and the frame carries the approvals
//!   rung it was given unchanged. Starting a run never
//!   skips the placement gate or the approvals ladder;
//!   this module holds no approval state of its own.
//!
//! The split this release is honest about: the
//! computer-side counterpart (the program on the user's
//! computer that shows the QR, holds the Remote Control
//! setting, and speaks the line from its side) is that
//! side's own module and is not in this repo. What this
//! module owns is the phone side plus the shared shapes
//! both sides speak: the pairing payload, the frame
//! kinds, and the failure words.
//!
//! Every global value this module needs arrives in
//! [`LinkConfig`] from core/01-config named settings,
//! passed in by the caller. Nothing is hard coded.
//!
//! Diagnostics and telemetry: every refusal and outcome
//! carries a plain words reason for the diagnostic log,
//! and the caller pulses the event names from
//! [`events`] to the Beacon collector
//! (pulse.itak.live/pulse) with event names, counts,
//! device counts, and reason names only. Never a device
//! address, never pairing material, never chat content.

pub mod line;
pub mod pairing;
pub mod registry;
pub mod runframe;

/// The named settings this module runs on, mapped from
/// core/01-config by the caller (app-core). One struct
/// so a test can state the whole posture in one place.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkConfig {
    /// Master switch (`device_link_enabled`).
    pub enabled: bool,
    /// Sheet title (`device_link_sheet_label`).
    pub sheet_label: String,
    /// All-devices filter label (`device_link_all_label`).
    pub all_label: String,
    /// Remote filter label (`device_link_remote_label`).
    pub remote_label: String,
    /// Empty sheet words (`device_link_empty_text`).
    pub empty_text: String,
    /// Connect row label (`device_link_connect_label`).
    pub connect_label: String,
    /// Pairing hint words (`device_link_pairing_hint`).
    pub pairing_hint: String,
    /// Pairing payload cap, characters
    /// (`device_link_pairing_payload_max_chars`).
    pub pairing_payload_max_chars: u32,
    /// Device name cap, characters
    /// (`device_link_device_name_max_chars`).
    pub device_name_max_chars: u32,
    /// Registry cap (`device_link_max_devices`).
    pub max_devices: u32,
    /// First reconnect wait, milliseconds
    /// (`device_link_reconnect_base_delay_ms`).
    pub reconnect_base_delay_ms: u64,
    /// Longest reconnect wait, milliseconds
    /// (`device_link_reconnect_max_delay_ms`).
    pub reconnect_max_delay_ms: u64,
    /// Reconnect try cap
    /// (`device_link_reconnect_max_attempts`).
    pub reconnect_max_attempts: u32,
    /// Run frame label (`device_link_run_frame_label`).
    pub run_frame_label: String,
}

/// Telemetry event names for this module. Pulses carry
/// the event name, counts, and reason names only.
pub mod events {
    /// A computer paired and joined the registry.
    pub const DEVICE_PAIRED: &str = "device_link_paired";
    /// A pairing attempt was refused; the reason name
    /// rides the diagnostic log, never the payload.
    pub const PAIRING_REFUSED: &str = "device_link_pairing_refused";
    /// A paired computer was removed from the registry.
    pub const DEVICE_REMOVED: &str = "device_link_removed";
    /// The line to a device opened.
    pub const LINE_OPENED: &str = "device_link_line_opened";
    /// The line to a device dropped.
    pub const LINE_DROPPED: &str = "device_link_line_dropped";
    /// A dropped line settled as unreachable after its
    /// reconnect tries ran out.
    pub const LINE_UNREACHABLE: &str = "device_link_line_unreachable";
    /// A run was framed against a paired computer.
    pub const RUN_FRAMED: &str = "device_link_run_framed";
    /// A run framing was refused; the reason name rides
    /// the diagnostic log.
    pub const RUN_FRAME_REFUSED: &str = "device_link_run_frame_refused";
}
