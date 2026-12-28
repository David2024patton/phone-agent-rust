//! The handoff decision: one pure function over the run
//! state at a boundary.
//!
//! [`decide`] is transport-free and clock-free. It reads a
//! snapshot of the run at one moment, the server presence,
//! the request metadata, and a placement policy, and answers
//! Move or Stay with a stable reason name. The checks run in
//! a fixed order, strongest first:
//!
//! 1. The handoff switch is off: Stay.
//! 2. The moment is not a tool-result boundary: Stay. A
//!    handoff is never considered mid-tool or mid-generation.
//! 3. No server provider is configured, or it refused: Stay.
//!    The run continues on the phone; absence is not a
//!    failure and nothing user-visible changes.
//! 4. The run has not reached the minimum tool results: Stay.
//! 5. Placement refuses (never-offload classes, the BLOCKED
//!    floor, the size caps): Stay, with the refusal's reason.
//! 6. Otherwise: Move.

use pa_config::Settings;

use crate::placement::{PlacementPolicy, PlacementVerdict};

/// Where in a run the decision is being asked. Only
/// `ToolResult` may ever move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPhase {
    /// A tool call just finished and its result is recorded
    /// in the run. The only phase a handoff may start from.
    ToolResult,
    /// A tool call is executing right now.
    MidTool,
    /// The model is generating a reply right now.
    MidGeneration,
    /// No step is in flight and no tool result just landed.
    BetweenSteps,
}

/// Whether the receiving side can take the run. This is the
/// seam to the server provider shape from Phase 14 step 1
/// (release 0.36.117): the caller maps its shaped provider to
/// this value (a configured door is Configured; no door, or
/// the provider switch off, is Absent). This crate never
/// reads an address itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerPresence {
    /// A server provider is configured and answered.
    Configured,
    /// No server provider is configured.
    Absent,
    /// A server provider is configured but refused the job.
    Refused,
}

/// Metadata about the job that would move. Classes, package
/// names, counts, and sizes only: the never-offload check
/// reads this, never the payload, matching the Phase 14
/// gate (the log itself never carries payloads, so the
/// check cannot either).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestMeta {
    /// Data classes the job carries, by name.
    pub classes: Vec<String>,
    /// App packages the job touches, by package name.
    pub app_packages: Vec<String>,
    /// Size of the context package that would move, in bytes.
    pub context_bytes: u64,
    /// Saved messages in the context package.
    pub message_count: u32,
}

/// The handoff tunables, built from the `handoff_*` named
/// settings in pa-config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandoffConfig {
    /// The master switch (`handoff_enabled`).
    pub enabled: bool,
    /// Tool results a run must hold before a handoff is
    /// considered (`handoff_min_tool_results`).
    pub min_tool_results: u32,
}

impl HandoffConfig {
    /// Build the config from the app settings, the one place
    /// the `handoff_*` names are read for the decision.
    pub fn from_settings(s: &Settings) -> HandoffConfig {
        HandoffConfig {
            enabled: s.handoff_enabled,
            min_tool_results: s.handoff_min_tool_results,
        }
    }
}

/// The run state at the moment of asking, as plain data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffInput {
    /// Where in the run the ask happens.
    pub phase: BoundaryPhase,
    /// Whether the receiving side can take the run.
    pub server: ServerPresence,
    /// Tool results recorded in the run so far.
    pub tool_results_so_far: u32,
    /// Metadata for the job that would move.
    pub meta: RequestMeta,
}

/// Why a run stays on the phone, as a stable reason name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StayReason {
    /// The handoff switch is off.
    Disabled,
    /// The moment is not a tool-result boundary.
    NotAtBoundary,
    /// No server provider is configured.
    ServerAbsent,
    /// The server provider refused the job.
    ServerRefused,
    /// The run has too few tool results to be worth moving.
    TooEarly,
    /// Placement refused: a never-offload class.
    NeverOffloadClass,
    /// Placement refused: a BLOCKED floor package.
    BlockedFloorPackage,
    /// Placement refused: the package is over the byte cap.
    ContextTooLarge,
    /// Placement refused: too many saved messages.
    TooManyMessages,
}

impl StayReason {
    /// The stable reason name carried in diag and telemetry.
    pub fn reason_name(self) -> &'static str {
        match self {
            StayReason::Disabled => "disabled",
            StayReason::NotAtBoundary => "not_at_boundary",
            StayReason::ServerAbsent => "server_absent",
            StayReason::ServerRefused => "server_refused",
            StayReason::TooEarly => "too_early",
            StayReason::NeverOffloadClass => "never_offload_class",
            StayReason::BlockedFloorPackage => "blocked_floor_package",
            StayReason::ContextTooLarge => "context_too_large",
            StayReason::TooManyMessages => "too_many_messages",
        }
    }
}

/// The decision for one boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoffDecision {
    /// The run continues on the server from this boundary.
    Move,
    /// The run continues on the phone. Never a failure.
    Stay(StayReason),
}

impl HandoffDecision {
    /// The stable reason name carried in diag and telemetry:
    /// "move" for a move, the stay reason otherwise.
    pub fn reason_name(self) -> &'static str {
        match self {
            HandoffDecision::Move => "move",
            HandoffDecision::Stay(r) => r.reason_name(),
        }
    }
}

/// Decide whether the run moves at this boundary. Pure: the
/// same inputs always give the same decision.
pub fn decide(
    input: &HandoffInput,
    placement: &dyn PlacementPolicy,
    config: &HandoffConfig,
) -> HandoffDecision {
    use crate::placement::PlacementRefusal;
    if !config.enabled {
        return HandoffDecision::Stay(StayReason::Disabled);
    }
    if input.phase != BoundaryPhase::ToolResult {
        return HandoffDecision::Stay(StayReason::NotAtBoundary);
    }
    match input.server {
        ServerPresence::Absent => return HandoffDecision::Stay(StayReason::ServerAbsent),
        ServerPresence::Refused => return HandoffDecision::Stay(StayReason::ServerRefused),
        ServerPresence::Configured => {}
    }
    if input.tool_results_so_far < config.min_tool_results {
        return HandoffDecision::Stay(StayReason::TooEarly);
    }
    match placement.allows(&input.meta) {
        PlacementVerdict::Allow => HandoffDecision::Move,
        PlacementVerdict::Refuse(PlacementRefusal::NeverOffloadClass) => {
            HandoffDecision::Stay(StayReason::NeverOffloadClass)
        }
        PlacementVerdict::Refuse(PlacementRefusal::BlockedFloorPackage) => {
            HandoffDecision::Stay(StayReason::BlockedFloorPackage)
        }
        PlacementVerdict::Refuse(PlacementRefusal::ContextTooLarge) => {
            HandoffDecision::Stay(StayReason::ContextTooLarge)
        }
        PlacementVerdict::Refuse(PlacementRefusal::TooManyMessages) => {
            HandoffDecision::Stay(StayReason::TooManyMessages)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::NamedDefaultPlacement;

    fn config() -> HandoffConfig {
        HandoffConfig {
            enabled: true,
            min_tool_results: 1,
        }
    }

    fn placement() -> NamedDefaultPlacement {
        NamedDefaultPlacement {
            never_offload_classes: vec!["private".to_owned()],
            context_max_bytes: 1_000,
            context_max_messages: 10,
        }
    }

    fn input() -> HandoffInput {
        HandoffInput {
            phase: BoundaryPhase::ToolResult,
            server: ServerPresence::Configured,
            tool_results_so_far: 2,
            meta: RequestMeta {
                classes: vec!["coding".to_owned()],
                app_packages: vec![],
                context_bytes: 100,
                message_count: 3,
            },
        }
    }

    #[test]
    fn tool_result_boundary_with_server_moves() {
        assert_eq!(
            decide(&input(), &placement(), &config()),
            HandoffDecision::Move
        );
    }

    #[test]
    fn mid_tool_and_mid_generation_never_move() {
        for phase in [
            BoundaryPhase::MidTool,
            BoundaryPhase::MidGeneration,
            BoundaryPhase::BetweenSteps,
        ] {
            let mut i = input();
            i.phase = phase;
            assert_eq!(
                decide(&i, &placement(), &config()),
                HandoffDecision::Stay(StayReason::NotAtBoundary),
                "phase {phase:?}"
            );
        }
    }

    #[test]
    fn absent_or_refused_server_stays_quietly() {
        let mut i = input();
        i.server = ServerPresence::Absent;
        assert_eq!(
            decide(&i, &placement(), &config()),
            HandoffDecision::Stay(StayReason::ServerAbsent)
        );
        i.server = ServerPresence::Refused;
        assert_eq!(
            decide(&i, &placement(), &config()),
            HandoffDecision::Stay(StayReason::ServerRefused)
        );
    }

    #[test]
    fn disabled_and_too_early_stay() {
        let mut c = config();
        c.enabled = false;
        assert_eq!(
            decide(&input(), &placement(), &c),
            HandoffDecision::Stay(StayReason::Disabled)
        );
        let mut i = input();
        i.tool_results_so_far = 0;
        assert_eq!(
            decide(&i, &placement(), &config()),
            HandoffDecision::Stay(StayReason::TooEarly)
        );
    }

    #[test]
    fn never_offload_class_stays_even_at_a_boundary() {
        let mut i = input();
        i.meta.classes.push("private".to_owned());
        assert_eq!(
            decide(&i, &placement(), &config()),
            HandoffDecision::Stay(StayReason::NeverOffloadClass)
        );
    }
}
