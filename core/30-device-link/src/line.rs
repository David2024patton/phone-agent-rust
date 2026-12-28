//! The secure always-open line: frame shape and the
//! reconnect state machine.
//!
//! The line is a websocket between the phone and the
//! paired computer. This module owns the shape both
//! sides speak and the behavior when the line moves:
//!
//! - Frames are one JSON object per websocket message,
//!   with a `kind` field: `hello` (the phone opens,
//!   presenting the pairing token to the computer side
//!   only; the token rides the frame in memory and is
//!   never written to diag, a test pins that the frame
//!   type's Debug redacts it), `handoff` (work moving
//!   to the computer, at the handoff rule's boundaries
//!   only; the framing of that move is 0.36.118's seam,
//!   this module carries the frame), `result` (work
//!   coming back; settling it is 0.36.119's seam),
//!   `ping` and `pong` (the keep-alive), and `bye`.
//! - The transport itself (the websocket client that
//!   moves bytes) is the shell and computer side's
//!   wiring; this module is transport-free so the whole
//!   behavior is testable without a network, the same
//!   split the agent loop uses. The honest gap that
//!   follows from that is recorded in the DRIFT: no
//!   live websocket client ships in this release.
//! - Reconnect: a drop moves the line to `dropped`,
//!   marks the device unreachable in the registry, and
//!   fails any in-flight handoff through the failure
//!   sink with the plain reason name `line_dropped`, so
//!   the handoff's own failure text path reports it.
//!   Nothing hangs waiting on a dead line. Reconnect
//!   tries are paced by the named settings (base delay,
//!   doubling, capped at the max delay) and stop at the
//!   named attempt cap; at the cap the line settles as
//!   unreachable until a new open. No silent retry loop.

use serde::{Deserialize, Serialize};

use crate::pairing::PairingToken;
use crate::registry::{ConnectionState, Registry};
use crate::LinkConfig;

/// One frame kind on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameKind {
    /// Phone opens the line and presents its pairing.
    Hello,
    /// Work moves to the computer.
    Handoff,
    /// Work comes back to the phone.
    Result,
    /// Keep-alive ask.
    Ping,
    /// Keep-alive answer.
    Pong,
    /// Either side closes on purpose.
    Bye,
}

impl FrameKind {
    /// The stable kind name on the wire.
    pub fn name(self) -> &'static str {
        match self {
            FrameKind::Hello => "hello",
            FrameKind::Handoff => "handoff",
            FrameKind::Result => "result",
            FrameKind::Ping => "ping",
            FrameKind::Pong => "pong",
            FrameKind::Bye => "bye",
        }
    }
}

/// One line frame. The body is the caller's JSON text
/// for handoff and result frames (owned by the handoff
/// and return modules at their seams); hello carries
/// the pairing token in memory only.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// What kind of frame this is.
    pub kind: FrameKind,
    /// The run this frame belongs to, or empty for
    /// line-level frames (ping, bye).
    #[serde(default)]
    pub run_id: String,
    /// The frame body text (handoff and result frames).
    #[serde(default)]
    pub body: String,
    /// The pairing token, hello frames only. Skipped
    /// on serialize by the caller's choice: the wire
    /// encoder includes it, the Debug impl never does.
    #[serde(default, skip_serializing)]
    pub token: Option<String>,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frame")
            .field("kind", &self.kind)
            .field("run_id", &self.run_id)
            .field("body_len", &self.body.len())
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl Frame {
    /// The hello frame that opens a line: device id in
    /// the body slot is not used; the run id is empty;
    /// the token is presented to the computer side.
    pub fn hello(token: &PairingToken) -> Frame {
        Frame {
            kind: FrameKind::Hello,
            run_id: String::new(),
            body: String::new(),
            token: Some(token.expose_for_line().to_owned()),
        }
    }

    /// Encode one frame for the wire. Hello frames
    /// carry the token field; every other kind encodes
    /// without it, and a token set on a non-hello frame
    /// is dropped here rather than leaked onto the line.
    pub fn encode(&self) -> String {
        #[derive(Serialize)]
        struct Wire<'a> {
            kind: FrameKind,
            run_id: &'a str,
            body: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            token: Option<&'a str>,
        }
        let token = if self.kind == FrameKind::Hello {
            self.token.as_deref()
        } else {
            None
        };
        serde_json::to_string(&Wire {
            kind: self.kind,
            run_id: &self.run_id,
            body: &self.body,
            token,
        })
        .unwrap_or_else(|_| "{}".to_owned())
    }

    /// Decode one frame from the wire. A frame that
    /// does not parse is refused whole.
    pub fn decode(text: &str) -> Result<Frame, LineRefusal> {
        serde_json::from_str::<Frame>(text).map_err(|_| LineRefusal::MalformedFrame)
    }
}

/// Where the line to one device stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    /// No line open.
    Closed,
    /// The line is open and answering.
    Open,
    /// The line dropped; reconnect tries remain.
    Dropped,
    /// Reconnect tries ran out; settled honestly.
    Unreachable,
}

impl LineState {
    /// The stable state name for diag.
    pub fn name(self) -> &'static str {
        match self {
            LineState::Closed => "closed",
            LineState::Open => "open",
            LineState::Dropped => "dropped",
            LineState::Unreachable => "unreachable",
        }
    }
}

/// Why a line action was refused or a frame failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRefusal {
    /// The frame did not parse.
    MalformedFrame,
    /// A send was attempted on a line that is not open.
    LineNotOpen,
    /// The module's master switch is off.
    LinkDisabled,
}

impl LineRefusal {
    /// The stable reason name for diag and pulses.
    pub fn name(self) -> &'static str {
        match self {
            LineRefusal::MalformedFrame => "malformed_frame",
            LineRefusal::LineNotOpen => "line_not_open",
            LineRefusal::LinkDisabled => "link_disabled",
        }
    }

    /// Plain words for the user surface.
    pub fn plain(self) -> &'static str {
        match self {
            LineRefusal::MalformedFrame => {
                "A message on the computer line could not be read, so it was refused."
            }
            LineRefusal::LineNotOpen => {
                "The line to that computer is not open, so nothing was sent."
            }
            LineRefusal::LinkDisabled => {
                "Device link is switched off in settings, so the line cannot open."
            }
        }
    }
}

/// The failure path an in-flight handoff settles
/// through when its line drops. The handoff module
/// (0.36.118's seam) implements this over its own
/// failure text path; this module calls it, once per
/// in-flight run, with the reason name only.
pub trait HandoffFailureSink {
    /// Fail one in-flight run with a plain reason name.
    fn fail_in_flight(&mut self, run_id: &str, reason_name: &str);
}

/// The line to one paired device: its state, its
/// in-flight runs, and its reconnect pacing.
#[derive(Debug, Clone)]
pub struct Line {
    /// The device this line reaches.
    pub device_id: String,
    /// Current line state.
    pub state: LineState,
    /// Runs handed off on this line and not yet settled.
    pub in_flight: Vec<String>,
    /// Reconnect tries made since the drop.
    pub reconnect_attempts: u32,
}

impl Line {
    /// A closed line to one device.
    pub fn new(device_id: &str) -> Line {
        Line {
            device_id: device_id.to_owned(),
            state: LineState::Closed,
            in_flight: Vec::new(),
            reconnect_attempts: 0,
        }
    }

    /// Open the line: the registry device moves to
    /// connected with the real seen time, and the hello
    /// frame is the caller's to send.
    pub fn open(
        &mut self,
        config: &LinkConfig,
        registry: &mut Registry,
        now_ms: i64,
    ) -> Result<Frame, LineRefusal> {
        if !config.enabled {
            return Err(LineRefusal::LinkDisabled);
        }
        self.state = LineState::Open;
        self.reconnect_attempts = 0;
        registry
            .set_state(&self.device_id, ConnectionState::Connected, now_ms)
            .map_err(|_| LineRefusal::LineNotOpen)?;
        Ok(Frame {
            kind: FrameKind::Ping,
            run_id: String::new(),
            body: String::new(),
            token: None,
        })
    }

    /// Note one run handed off on this line. Refused
    /// unless the line is open, so a handoff can never
    /// be recorded against a dead line and hang.
    pub fn note_handoff(&mut self, run_id: &str) -> Result<(), LineRefusal> {
        if self.state != LineState::Open {
            return Err(LineRefusal::LineNotOpen);
        }
        if !self.in_flight.iter().any(|r| r == run_id) {
            self.in_flight.push(run_id.to_owned());
        }
        Ok(())
    }

    /// Note one run settled (its result came back), so
    /// a later drop does not fail finished work.
    pub fn note_settled(&mut self, run_id: &str) {
        self.in_flight.retain(|r| r != run_id);
    }

    /// The line dropped. The device reads unreachable
    /// at once, every in-flight run fails through the
    /// sink with the `line_dropped` reason name, and
    /// the reconnect pacing starts. Returns the event
    /// names the caller pulses.
    pub fn on_drop(
        &mut self,
        registry: &mut Registry,
        sink: &mut dyn HandoffFailureSink,
    ) -> Vec<&'static str> {
        self.state = LineState::Dropped;
        self.reconnect_attempts = 0;
        let _ = registry.set_state(&self.device_id, ConnectionState::Unreachable, 0);
        let runs: Vec<String> = self.in_flight.drain(..).collect();
        for run_id in &runs {
            sink.fail_in_flight(run_id, "line_dropped");
        }
        vec![crate::events::LINE_DROPPED]
    }

    /// The wait before the next reconnect try, in
    /// milliseconds: base delay doubling per try,
    /// capped at the named max. None when the tries
    /// are used up, which is the settle signal.
    pub fn next_reconnect_delay_ms(&self, config: &LinkConfig) -> Option<u64> {
        if self.state != LineState::Dropped {
            return None;
        }
        if self.reconnect_attempts >= config.reconnect_max_attempts {
            return None;
        }
        let factor = 1u64
            .checked_shl(self.reconnect_attempts)
            .unwrap_or(u64::MAX);
        Some(
            config
                .reconnect_base_delay_ms
                .saturating_mul(factor)
                .min(config.reconnect_max_delay_ms),
        )
    }

    /// Record one failed reconnect try. When the named
    /// cap is reached the line settles as unreachable
    /// and returns true; the device already reads
    /// unreachable from the drop.
    pub fn note_reconnect_failed(&mut self, config: &LinkConfig) -> bool {
        self.reconnect_attempts = self.reconnect_attempts.saturating_add(1);
        if self.reconnect_attempts >= config.reconnect_max_attempts {
            self.state = LineState::Unreachable;
            return true;
        }
        false
    }

    /// A reconnect try answered: the line is open
    /// again and the device reads connected.
    pub fn note_reconnected(&mut self, registry: &mut Registry, now_ms: i64) {
        self.state = LineState::Open;
        self.reconnect_attempts = 0;
        let _ = registry.set_state(&self.device_id, ConnectionState::Connected, now_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pairing;
    use crate::registry::Registry;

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

    fn registry_with_device() -> Registry {
        let text = "{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://door\",\"remote_control\":true,\"token\":\"pair-secret-123\"}";
        let offer = pairing::gate(&config(), text).expect("gate");
        let mut registry = Registry::default();
        registry.pair(&config(), &offer).expect("pair");
        registry
    }

    #[derive(Default)]
    struct RecordingSink {
        failed: Vec<(String, String)>,
    }

    impl HandoffFailureSink for RecordingSink {
        fn fail_in_flight(&mut self, run_id: &str, reason_name: &str) {
            self.failed
                .push((run_id.to_owned(), reason_name.to_owned()));
        }
    }

    #[test]
    fn hello_frame_carries_token_on_wire_never_in_debug() {
        let text = "{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://door\",\"remote_control\":true,\"token\":\"pair-secret-123\"}";
        let offer = pairing::gate(&config(), text).expect("gate");
        let frame = Frame::hello(&offer.token);
        let wire = frame.encode();
        assert!(wire.contains("pair-secret-123"), "hello must present token");
        let debug = format!("{:?}", frame);
        assert!(!debug.contains("pair-secret-123"), "debug leaked: {debug}");
    }

    #[test]
    fn non_hello_frames_drop_any_token() {
        let frame = Frame {
            kind: FrameKind::Handoff,
            run_id: "run-1".to_owned(),
            body: "{}".to_owned(),
            token: Some("pair-secret-123".to_owned()),
        };
        assert!(!frame.encode().contains("pair-secret-123"));
    }

    #[test]
    fn frame_round_trip_and_malformed_refusal() {
        let frame = Frame {
            kind: FrameKind::Result,
            run_id: "run-1".to_owned(),
            body: "done".to_owned(),
            token: None,
        };
        let back = Frame::decode(&frame.encode()).expect("decode");
        assert_eq!(back.kind, FrameKind::Result);
        assert_eq!(back.run_id, "run-1");
        assert_eq!(
            Frame::decode("nope").unwrap_err(),
            LineRefusal::MalformedFrame
        );
    }

    #[test]
    fn drop_marks_unreachable_and_fails_in_flight_once() {
        let mut registry = registry_with_device();
        let mut line = Line::new("pc-1");
        line.open(&config(), &mut registry, 100).expect("open");
        assert_eq!(
            registry.get("pc-1").expect("device").state,
            ConnectionState::Connected
        );
        line.note_handoff("run-1").expect("handoff");
        line.note_handoff("run-2").expect("handoff");
        line.note_settled("run-2");
        let mut sink = RecordingSink::default();
        line.on_drop(&mut registry, &mut sink);
        assert_eq!(
            registry.get("pc-1").expect("device").state,
            ConnectionState::Unreachable
        );
        // Only the still in-flight run fails; the settled
        // one is not failed after the fact.
        assert_eq!(
            sink.failed,
            vec![("run-1".to_owned(), "line_dropped".to_owned())]
        );
        assert!(line.in_flight.is_empty());
    }

    #[test]
    fn handoff_on_a_dead_line_refuses_instead_of_hanging() {
        let mut line = Line::new("pc-1");
        assert_eq!(line.note_handoff("run-1"), Err(LineRefusal::LineNotOpen));
    }

    #[test]
    fn reconnect_pacing_doubles_caps_and_settles() {
        let cfg = config();
        let mut registry = registry_with_device();
        let mut line = Line::new("pc-1");
        line.open(&cfg, &mut registry, 100).expect("open");
        let mut sink = RecordingSink::default();
        line.on_drop(&mut registry, &mut sink);
        assert_eq!(line.next_reconnect_delay_ms(&cfg), Some(2_000));
        assert!(!line.note_reconnect_failed(&cfg));
        assert_eq!(line.next_reconnect_delay_ms(&cfg), Some(4_000));
        assert!(!line.note_reconnect_failed(&cfg));
        assert_eq!(line.next_reconnect_delay_ms(&cfg), Some(8_000));
        // Third failure reaches the named cap of 3: the
        // line settles unreachable, no further delays.
        assert!(line.note_reconnect_failed(&cfg));
        assert_eq!(line.state, LineState::Unreachable);
        assert_eq!(line.next_reconnect_delay_ms(&cfg), None);
    }

    #[test]
    fn reconnect_success_reopens() {
        let cfg = config();
        let mut registry = registry_with_device();
        let mut line = Line::new("pc-1");
        line.open(&cfg, &mut registry, 100).expect("open");
        let mut sink = RecordingSink::default();
        line.on_drop(&mut registry, &mut sink);
        line.note_reconnected(&mut registry, 900);
        assert_eq!(line.state, LineState::Open);
        assert_eq!(
            registry.get("pc-1").expect("device").state,
            ConnectionState::Connected
        );
        assert_eq!(registry.get("pc-1").expect("device").last_seen_ms, 900);
    }
}
