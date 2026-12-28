//! Module 10-actions: the hands family (Phase 8).
//!
//! Seven tools let the agent loop act on the phone's
//! screen: `tap`, `long_press`, `scroll`, `swipe`,
//! `type_text`, `launch_app`, and `system_button`.
//! One executor per gesture, each shaped after
//! ClosePaw's action layer: a target resolver, the
//! gesture, UI change detection, and a post-action
//! analysis that says what the screen did. The
//! crate is transport free: the shell owns the
//! accessibility service, the gesture dispatch, and
//! the Shizuku transport behind the `ActionHost`
//! seam and passes plain config values in.
//!
//! The rules this module lives by:
//! - Every action passes the approvals fence before
//!   it reaches this crate, and is judged again
//!   here against the foreground: a blocked app in
//!   front means the call does not run and the host
//!   is never asked to act. An app the launch tool
//!   is asked to open is judged the same way, and a
//!   blocked target is never launched.
//! - Every action is verified by change detection:
//!   the snapshot taken inside the call is compared
//!   with the one taken after, masked windows
//!   excluded from both, and the analysis says what
//!   the screen actually did, including when it did
//!   nothing.
//! - A moved target is resolved fresh inside the
//!   call or reported missing or ambiguous, never
//!   tapped at stale coordinates from an earlier
//!   look.
//! - The watchdog and the guards can halt the hands
//!   for a run: repeated failed verifications, a
//!   battery at the floor, a hot battery, and the
//!   emergency stop all latch the same halt.

pub mod analysis;
pub mod config;
pub mod contract;
pub mod execute;
pub mod foreground_verify;
pub mod guard;
pub mod host;
pub mod launch_app;
pub mod long_press;
pub mod resolver;
pub mod scroll;
pub mod swipe;
pub mod system_button;
pub mod tap;
pub mod tools;
pub mod type_text;
pub mod verify;

#[cfg(test)]
mod test_support;

pub use analysis::describe;
pub use config::ActionsConfig;
pub use contract::{
    is_action_tool, spec_for, ToolSpec, LONG_PRESS_DURATION_MS, SCROLL_DURATION_MS,
    SWIPE_DURATION_MS, TAP_DURATION_MS, TOOL_FAMILY, TOOL_SPECS,
};
pub use guard::{evaluate, GuardVerdict, Watchdog};
pub use host::{ActionHost, DeviceState, NodeHint, PressOutcome, SurfaceInfo, SurfaceKind};
pub use resolver::{
    foreground_window, largest_scrollable, resolve, Affordance, Resolution, Target,
};
pub use tools::{run_action, tool_definitions, Outcome};
pub use verify::{compare, ChangeReport};
