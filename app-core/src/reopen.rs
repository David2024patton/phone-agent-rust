//! The reopen decision (0.36.114): where an arrival
//! lands, decided from three facts and nothing else: the
//! named switch (`reopen_last_conversation_enabled` in
//! core/01-config, default on), a remembered thread id
//! (the shell's UiSettings prefs road, written whenever a
//! conversation is opened), and whether that thread still
//! exists in the thread store (the shell checks; a deleted
//! conversation is a fact, not an error). Two arrivals ask
//! the same decision: a cold start, with the one global
//! remembered id, and a room entry (0.36.135), with the
//! entered room's own remembered id and a store check
//! that also names the room. The decision does not know
//! which arrival is asking, and does not need to.
//!
//! The decision is pure so the whole table is unit tested
//! here; the JNI seam in `reopen_jni` only carries the
//! facts in and the answer out. Diagnostics name the reason
//! only: never a thread id, title, or any thread content.

/// Where a cold start lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartRoute {
    /// Open this thread id directly.
    Thread(String),
    /// Land on the home list, the pre-0.36.114 behavior.
    Home,
}

/// Why the route came out as it did, as a stable name for
/// diagnostics and telemetry. Names only, never content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReopenReason {
    /// The switch is on and the remembered thread exists.
    Remembered,
    /// The switch is off; the start behavior is unchanged.
    SwitchOff,
    /// No thread has ever been remembered on this install.
    NoneRemembered,
    /// The remembered thread is gone from the store; the
    /// home list is the fallback, with no error.
    ThreadGone,
}

impl ReopenReason {
    /// The stable wire and diag name of this reason.
    pub fn name(self) -> &'static str {
        match self {
            ReopenReason::Remembered => "remembered",
            ReopenReason::SwitchOff => "switch_off",
            ReopenReason::NoneRemembered => "none_remembered",
            ReopenReason::ThreadGone => "thread_gone",
        }
    }
}

/// Decide the arrival's route. `last_thread_id` is the
/// remembered id ("" when none was ever stored) and
/// `thread_exists` is the shell's store check for that id;
/// it is only consulted when the switch is on and an id is
/// remembered, so callers may pass false when either
/// earlier fact already settles the route.
pub fn decide_start(
    enabled: bool,
    last_thread_id: &str,
    thread_exists: bool,
) -> (StartRoute, ReopenReason) {
    if !enabled {
        return (StartRoute::Home, ReopenReason::SwitchOff);
    }
    let id = last_thread_id.trim();
    if id.is_empty() {
        return (StartRoute::Home, ReopenReason::NoneRemembered);
    }
    if !thread_exists {
        return (StartRoute::Home, ReopenReason::ThreadGone);
    }
    (StartRoute::Thread(id.to_owned()), ReopenReason::Remembered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_off_lands_home_even_with_a_live_thread() {
        let (route, reason) = decide_start(false, "t-1", true);
        assert_eq!(route, StartRoute::Home);
        assert_eq!(reason, ReopenReason::SwitchOff);
    }

    #[test]
    fn nothing_remembered_lands_home() {
        let (route, reason) = decide_start(true, "", false);
        assert_eq!(route, StartRoute::Home);
        assert_eq!(reason, ReopenReason::NoneRemembered);
        let (route, reason) = decide_start(true, "   ", false);
        assert_eq!(route, StartRoute::Home);
        assert_eq!(reason, ReopenReason::NoneRemembered);
    }

    #[test]
    fn gone_thread_falls_back_home_without_error() {
        let (route, reason) = decide_start(true, "t-gone", false);
        assert_eq!(route, StartRoute::Home);
        assert_eq!(reason, ReopenReason::ThreadGone);
    }

    #[test]
    fn live_thread_reopens() {
        let (route, reason) = decide_start(true, "t-9", true);
        assert_eq!(route, StartRoute::Thread("t-9".to_owned()));
        assert_eq!(reason, ReopenReason::Remembered);
    }

    #[test]
    fn reason_names_are_stable() {
        assert_eq!(ReopenReason::Remembered.name(), "remembered");
        assert_eq!(ReopenReason::SwitchOff.name(), "switch_off");
        assert_eq!(ReopenReason::NoneRemembered.name(), "none_remembered");
        assert_eq!(ReopenReason::ThreadGone.name(), "thread_gone");
    }
}
