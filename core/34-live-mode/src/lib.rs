//! Module 34-live-mode: Live Mode and the floating
//! assistant panel (parity KG29, with U17).
//!
//! The original (agent/LiveMode.kt, ui/chat/
//! LiveListener.kt, ui/chat/LiveModeSession.kt,
//! ui/chat/LiveModeOverlay.kt, data/
//! LiveModeSettings.kt, ui/settings/
//! LiveModeSection.kt, and the assistant/ package)
//! runs a hands-free voice conversation beside the
//! chat and a floating panel over other apps. In ours
//! both were slots, not code. This module is the
//! decision core of both: the Live system prompt and
//! its access levels, the start_task contract, the
//! saved transcript form, the session phase machine,
//! the per-turn voice route, the panel state, and
//! the assistant availability check.
//!
//! What already existed before this module, and is
//! NOT rebuilt here: the voice doors. core/05-voice-in
//! captures and transcribes, core/06-voice-out shapes
//! speech text, and the shell's VoiceController and
//! TtsSpeaker drive them. Live Mode runs on those
//! doors, never a second voice stack. The privileged
//! action bridge (the built-in privilege server) is
//! likewise untouched: Live Mode hands tasks to the
//! main agent through the ordinary composer path.
//!
//! File map, one job per file:
//!
//! - `config` holds the plain values the shell
//!   passes in (switch, access level, speak switch,
//!   silence, model choice, caps) mirroring the
//!   original's LiveModeSettings.
//! - `diag` holds the Beacon event names and the
//!   count-only diag lines. Speech and reply text
//!   never ride either, by design.
//! - `prompt` holds the system prompt per access
//!   level and the start_task schema and gate.
//! - `transcript` holds the one-message saved form
//!   of a Live conversation and its parser.
//! - `session` holds the phase machine (starting,
//!   listening, thinking, speaking, paused) with
//!   the failure rollback and the partial record.
//! - `voice_route` holds the U17 contract: the same
//!   saved engine and saved or default voice speak
//!   every reply, and the whisper road follows the
//!   saved voice engine.
//! - `panel` holds the floating panel state and the
//!   assistant availability facts, verdict, and
//!   report.

pub mod config;
pub mod diag;
pub mod panel;
pub mod prompt;
pub mod session;
pub mod transcript;
pub mod voice_route;

pub use config::{LiveAccess, LiveConfig};
pub use panel::{
    availability, report, AssistantAvailability, AssistantFacts, PanelSend, PanelState,
};
pub use prompt::{
    brief_from, start_task_schema, system_prompt, tool_allowed, START_TASK_TOOL, TURN_PREFIX,
};
pub use session::{LivePhase, LiveSession};
pub use transcript::{
    format, is_transcript, message_id, parse, request_messages, title_source, LiveExchange,
};
pub use voice_route::{
    route_for_turn, use_cloud_whisper, whisper_model, VoiceRoute, VoiceSettings,
};
