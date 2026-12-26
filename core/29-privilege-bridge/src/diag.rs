//! Diagnostics and telemetry names for the privilege
//! bridge. Diag lines carry levels, uids, transport
//! words, and exit codes only: never command output and
//! never chat content. Telemetry events go to Beacon,
//! our own collector (pulse.itak.live/pulse), as event
//! names only, like every other module.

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
}
