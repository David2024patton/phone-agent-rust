//! The "start a run" framing.
//!
//! The phone-side action in the Antigravity shape is
//! starting a run on a chosen machine. In Alpha83 the
//! run still belongs to the phone: the phone starts it,
//! the run record lives on the phone, and the computer
//! is where the heavy turns run. This module owns the
//! frame the run record carries for such a run:
//!
//! - The target device and its name, so the record
//!   says where the work ran (the config's frame label
//!   plus the device name is the user-visible line).
//! - The placement marker, the same marker word the
//!   return path (0.36.119's seam) stamps on returned
//!   turns, so a framed run and its returned result
//!   read as one story in diagnostics.
//! - The approvals rung the run was started under,
//!   carried unchanged. A frame can never lower the
//!   rung, and this module holds no approval state:
//!   the ladder is core/12-approvals, and framing a run
//!   remotely asks it exactly as a local run does.
//!
//! Two gates stand in front of every frame, in order:
//! the placement gate seam (0.36.120's seam: which jobs
//! may offload, and the never-offload list, decided
//! from request metadata by that module) and the
//! device's real reachability. A refusal from either
//! refuses the frame with its reason name; there is no
//! path from a job to a remote run that skips the
//! placement gate.

use serde::Serialize;

use crate::registry::{ConnectionState, Registry};
use crate::LinkConfig;

/// The placement marker word carried by framed runs
/// and, at its seam, by returned turns. The word is
/// `server`: 0.36.119's return package stamps
/// `PLACEMENT_SERVER` ("server") on every returned
/// turn, and the pre-gate seam check (2026-12-27)
/// aligned this frame to that landed word so a framed
/// run and its returned result carry the same marker.
pub const PLACEMENT_SERVER: &str = "server";

/// The placement gate seam. The placement settings
/// module (0.36.120) implements this over its named
/// settings and the never-offload list; until that
/// lane lands, callers implement it over the plan
/// spec. The decision is made from metadata (job size
/// class, Pro id, content classes), never payloads.
pub trait PlacementGate {
    /// Decide whether one job may run on a paired
    /// computer. `Err` carries the stable reason name
    /// (for example `never_offload_class` or
    /// `manual_local`, the landed 0.36.120 names).
    fn allow_remote(&self, job: &JobMeta) -> Result<(), &'static str>;
}

/// The metadata a placement decision is made from:
/// classes and sizes only, never content.
#[derive(Debug, Clone, PartialEq)]
pub struct JobMeta {
    /// The job's size class word (small, large).
    pub size_class: String,
    /// The Pro the run belongs to, or empty.
    pub pro_id: String,
    /// The content classes the job carries, by name.
    pub classes: Vec<String>,
}

/// One framed run: the fields the run record carries
/// for a run started against a paired computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunFrame {
    /// The run this frame belongs to.
    pub run_id: String,
    /// The thread the run was started from; the return
    /// path settles results back into this thread.
    pub thread_id: String,
    /// The target device id.
    pub device_id: String,
    /// The target device's display name.
    pub device_name: String,
    /// The placement marker (`server`, the return
    /// path's word).
    pub placement: String,
    /// The user-visible frame line: the config label
    /// plus the device name.
    pub label: String,
    /// The approvals rung in force when the run was
    /// started, carried unchanged.
    pub approvals_rung: String,
}

/// Why a run framing was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRefusal {
    /// The module's master switch is off.
    LinkDisabled,
    /// No device with that id is paired.
    UnknownDevice,
    /// The device is not connected right now.
    DeviceUnreachable,
    /// The placement gate refused; the reason name is
    /// the gate's own, carried through.
    PlacementRefused(&'static str),
}

impl FrameRefusal {
    /// The stable reason name for diag and pulses.
    pub fn name(self) -> &'static str {
        match self {
            FrameRefusal::LinkDisabled => "link_disabled",
            FrameRefusal::UnknownDevice => "unknown_device",
            FrameRefusal::DeviceUnreachable => "device_unreachable",
            FrameRefusal::PlacementRefused(reason) => reason,
        }
    }

    /// Plain words for the user surface.
    pub fn plain(self) -> String {
        match self {
            FrameRefusal::LinkDisabled => {
                "Device link is switched off in settings, so the run stays on this phone."
                    .to_owned()
            }
            FrameRefusal::UnknownDevice => {
                "That computer is not paired with this phone, so the run stays on this phone."
                    .to_owned()
            }
            FrameRefusal::DeviceUnreachable => {
                "That computer is not connected right now, so the run was not started on it."
                    .to_owned()
            }
            FrameRefusal::PlacementRefused(_) => {
                "This job is not set to run on a computer, so the run stays on this phone."
                    .to_owned()
            }
        }
    }
}

/// Frame one run against one paired device. The
/// placement gate is asked first, with the job's
/// metadata only; then the device must exist and read
/// connected from the registry's real state. The rung
/// string is carried through exactly as given.
pub fn frame_run(
    config: &LinkConfig,
    registry: &Registry,
    gate: &dyn PlacementGate,
    job: &JobMeta,
    run_id: &str,
    thread_id: &str,
    device_id: &str,
    approvals_rung: &str,
) -> Result<RunFrame, FrameRefusal> {
    if !config.enabled {
        return Err(FrameRefusal::LinkDisabled);
    }
    gate.allow_remote(job)
        .map_err(FrameRefusal::PlacementRefused)?;
    let device = registry.get(device_id).ok_or(FrameRefusal::UnknownDevice)?;
    if device.state != ConnectionState::Connected {
        return Err(FrameRefusal::DeviceUnreachable);
    }
    Ok(RunFrame {
        run_id: run_id.to_owned(),
        thread_id: thread_id.to_owned(),
        device_id: device.id.clone(),
        device_name: device.name.clone(),
        placement: PLACEMENT_SERVER.to_owned(),
        label: format!("{} {}", config.run_frame_label, device.name),
        approvals_rung: approvals_rung.to_owned(),
    })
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

    struct AllowGate;
    impl PlacementGate for AllowGate {
        fn allow_remote(&self, _job: &JobMeta) -> Result<(), &'static str> {
            Ok(())
        }
    }

    struct NeverOffloadGate;
    impl PlacementGate for NeverOffloadGate {
        fn allow_remote(&self, _job: &JobMeta) -> Result<(), &'static str> {
            Err("never_offload_class")
        }
    }

    fn connected_registry() -> Registry {
        let text = "{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://door\",\"remote_control\":true,\"token\":\"pair-secret-123\"}";
        let offer = pairing::gate(&config(), text).expect("gate");
        let mut registry = Registry::default();
        registry.pair(&config(), &offer).expect("pair");
        registry
            .set_state("pc-1", ConnectionState::Connected, 100)
            .expect("state");
        registry
    }

    fn job() -> JobMeta {
        JobMeta {
            size_class: "large".to_owned(),
            pro_id: String::new(),
            classes: vec!["code".to_owned()],
        }
    }

    #[test]
    fn frame_carries_device_placement_and_the_rung_unchanged() {
        let registry = connected_registry();
        let frame = frame_run(
            &config(),
            &registry,
            &AllowGate,
            &job(),
            "run-1",
            "thread-1",
            "pc-1",
            "confirm_risky",
        )
        .expect("frame");
        assert_eq!(frame.placement, "server");
        assert_eq!(frame.label, "Started on Desk");
        assert_eq!(frame.approvals_rung, "confirm_risky");
        assert_eq!(frame.thread_id, "thread-1");
    }

    #[test]
    fn placement_refusal_stops_the_frame_with_the_gates_reason() {
        // Starting a run never skips the placement gate:
        // its refusal is the frame's refusal, reason and
        // all, even for a connected device.
        let registry = connected_registry();
        let err = frame_run(
            &config(),
            &registry,
            &NeverOffloadGate,
            &job(),
            "run-1",
            "thread-1",
            "pc-1",
            "confirm_risky",
        )
        .unwrap_err();
        assert_eq!(err, FrameRefusal::PlacementRefused("never_offload_class"));
        assert_eq!(err.name(), "never_offload_class");
    }

    #[test]
    fn unreachable_and_unknown_devices_refuse() {
        let text = "{\"v\":1,\"device_id\":\"pc-1\",\"name\":\"Desk\",\"door\":\"ws://door\",\"remote_control\":true,\"token\":\"pair-secret-123\"}";
        let offer = pairing::gate(&config(), text).expect("gate");
        let mut registry = Registry::default();
        registry.pair(&config(), &offer).expect("pair");
        // Paired but not connected reads unreachable.
        let err = frame_run(
            &config(),
            &registry,
            &AllowGate,
            &job(),
            "run-1",
            "thread-1",
            "pc-1",
            "confirm_risky",
        )
        .unwrap_err();
        assert_eq!(err, FrameRefusal::DeviceUnreachable);
        let err = frame_run(
            &config(),
            &registry,
            &AllowGate,
            &job(),
            "run-1",
            "thread-1",
            "pc-9",
            "confirm_risky",
        )
        .unwrap_err();
        assert_eq!(err, FrameRefusal::UnknownDevice);
    }
}
