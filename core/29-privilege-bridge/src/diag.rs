//! Diagnostics and telemetry names for the privilege
//! bridge. Diag lines carry levels, uids, transport
//! words, and exit codes only: never command output and
//! never chat content. Telemetry events go to Beacon,
//! our own collector (pulse.itak.live/pulse), as event
//! names only, like every other module.
//!
//! Every event name here is a fixed word with no
//! values in it. The pairing code is a credential:
//! it never appears in a diagnostic line, a
//! telemetry event, a capture, or a fixture, and
//! nothing in this module can carry it because no
//! function here takes a value at all.

/// Pulse event: a level report was measured.
pub const EVENT_LEVEL_MEASURED: &str = "privilege_level_measured";
/// Pulse event: a transport was chosen for a call.
pub const EVENT_TRANSPORT_CHOSEN: &str = "privilege_transport_chosen";
/// Pulse event: a privileged call was dispatched.
pub const EVENT_CALL_DISPATCHED: &str = "privilege_call_dispatched";
/// Pulse event: the server binder was delivered.
pub const EVENT_BINDER_DELIVERED: &str = "privilege_binder_delivered";
/// Pulse event: the server binder died or went missing.
pub const EVENT_BINDER_LOST: &str = "privilege_binder_lost";
/// A pairing attempt started inside Alpha83.
pub const EVENT_PAIR_STARTED: &str = "privilege_pair_started";
/// A pairing attempt completed.
pub const EVENT_PAIR_SUCCEEDED: &str = "privilege_pair_succeeded";
/// A pairing attempt failed.
pub const EVENT_PAIR_FAILED: &str = "privilege_pair_failed";
/// A connect attempt to wireless debugging started.
pub const EVENT_CONNECT_STARTED: &str = "privilege_connect_started";
/// A connect attempt failed.
pub const EVENT_CONNECT_FAILED: &str = "privilege_connect_failed";
/// The starter command ran on the wireless road.
pub const EVENT_STARTER_RAN: &str = "privilege_starter_ran";
/// The server answered after a start.
pub const EVENT_SERVER_RUNNING: &str = "privilege_server_running";
/// A start failed (connect or starter).
pub const EVENT_START_FAILED: &str = "privilege_start_failed";
/// The one-tap restart was offered after a reboot.
pub const EVENT_RESTART_OFFERED: &str = "privilege_restart_offered";
/// The one-tap restart was tapped.
pub const EVENT_RESTART_STARTED: &str = "privilege_restart_started";
/// A start was requested on the root road.
pub const EVENT_ROOT_START_STARTED: &str = "privilege_root_start_started";
/// The start flow was refused because the bridge
/// switch is off.
pub const EVENT_BRIDGE_OFF: &str = "privilege_bridge_off";
/// The launch verification ran (the tiny check at
/// app start). The same event name the 0.36.59
/// launch seam pulses.
pub const EVENT_LAUNCH_CHECK: &str = "privilege_launch_check";
/// The launch auto-start attempted a raise. The
/// same event name the 0.36.59 launch seam pulses.
pub const EVENT_LAUNCH_RAISE: &str = "privilege_launch_raise";
/// The launch auto-start could not raise the
/// server; the manual flow is the recovery path.
pub const EVENT_AUTO_START_FAILED: &str = "privilege_auto_start_failed";

/// The telemetry event name for one flow outcome
/// word, or None when the word names no outcome the
/// collector counts. Only fixed names come back.
pub fn event_for_outcome(outcome_word: &str) -> Option<&'static str> {
    match outcome_word {
        "pair_started" => Some(EVENT_PAIR_STARTED),
        "pair_succeeded" => Some(EVENT_PAIR_SUCCEEDED),
        "pair_failed" => Some(EVENT_PAIR_FAILED),
        "connect_started" => Some(EVENT_CONNECT_STARTED),
        "connect_failed" => Some(EVENT_CONNECT_FAILED),
        "starter_ran" => Some(EVENT_STARTER_RAN),
        "server_running" => Some(EVENT_SERVER_RUNNING),
        "start_failed" => Some(EVENT_START_FAILED),
        "restart_offered" => Some(EVENT_RESTART_OFFERED),
        "restart_started" => Some(EVENT_RESTART_STARTED),
        "root_start_started" => Some(EVENT_ROOT_START_STARTED),
        "bridge_off" => Some(EVENT_BRIDGE_OFF),
        "launch_check" => Some(EVENT_LAUNCH_CHECK),
        "launch_raise" => Some(EVENT_LAUNCH_RAISE),
        "auto_start_failed" => Some(EVENT_AUTO_START_FAILED),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_privilege_scoped() {
        for name in [
            EVENT_LEVEL_MEASURED,
            EVENT_TRANSPORT_CHOSEN,
            EVENT_CALL_DISPATCHED,
            EVENT_BINDER_DELIVERED,
            EVENT_BINDER_LOST,
        ] {
            assert!(name.starts_with("privilege_"), "{name}");
        }
    }

    #[test]
    fn event_names_are_fixed_words_with_no_values() {
        for name in [
            EVENT_PAIR_STARTED,
            EVENT_PAIR_SUCCEEDED,
            EVENT_PAIR_FAILED,
            EVENT_CONNECT_STARTED,
            EVENT_CONNECT_FAILED,
            EVENT_STARTER_RAN,
            EVENT_SERVER_RUNNING,
            EVENT_START_FAILED,
            EVENT_RESTART_OFFERED,
            EVENT_RESTART_STARTED,
            EVENT_ROOT_START_STARTED,
            EVENT_BRIDGE_OFF,
            EVENT_LAUNCH_CHECK,
            EVENT_LAUNCH_RAISE,
            EVENT_AUTO_START_FAILED,
        ] {
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
        }
        assert_eq!(event_for_outcome("bogus"), None);
    }
}
