//! The session state machine: one event in, one step
//! out.
//!
//! Every surface consults this one function, so
//! pairing, permission, takeover, reboot loss, and
//! idle end are planned states with plain words, never
//! a silent stop. The shell measures and reports facts
//! (`crate::host::ProbeFacts`); this module decides
//! what they mean.

use crate::config::VirtualDisplayConfig;
use crate::contract::{SessionEvent, SessionState};
use crate::host::ProbeFacts;

const LINE_OFF: &str = "Background work on a second screen is turned off in settings.";
const LINE_NO_SHIZUKU: &str = "Shizuku is not installed, so there is no second screen yet. Shizuku is the helper that lets AlphaAide work on a screen of its own.";
const LINE_STOPPED_PLAIN: &str =
    "Shizuku is installed but not running. Start it to bring the second screen back.";
const LINE_STOPPED_REBOOT: &str = "The phone has restarted since Shizuku was last set up, and Shizuku does not survive a restart. Start Shizuku again (the re-pairing step) to bring the second screen back.";
const LINE_NEEDS_PERMISSION: &str = "Shizuku is running. AlphaAide needs your go-ahead in Shizuku before it can use the second screen.";
const LINE_READY: &str =
    "The second screen is ready. A long job can run there while you keep this screen.";
const LINE_ACTIVE: &str =
    "The second screen is running. A job is working there while you keep this screen.";
const LINE_STARTING: &str =
    "The second screen is starting. The job will run there; you can take over at any time.";
const LINE_BACKGROUND_OFF: &str =
    "Background work is switched off in settings, so no second screen session was started.";
const LINE_DENIED: &str =
    "Shizuku permission was not given, so the second screen stays off. Nothing else changed.";
const LINE_ENDED: &str = "The second screen session ended. Anything it was doing stopped with it.";
const LINE_TAKEOVER: &str =
    "You have the wheel. The assistant's hands are off this screen until you hand it back.";
const LINE_RESUMED: &str = "The assistant has the second screen again.";
const LINE_IDLE_ENDED: &str =
    "The second screen session sat idle past its limit and ended. Start it again when you need it.";

/// The outcome of one policy step: where the session
/// stands now, what to tell the user, what to write in
/// diagnostics, and what the hands may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The state the session is in after this event.
    pub state: SessionState,
    /// The plain words line for the user.
    pub user_line: String,
    /// A short machine-plain diagnostics sentence
    /// carrying the event and resulting state words.
    /// It never carries a value from the user, and
    /// package names never appear in it.
    pub diag_line: String,
    /// True only while the state is Active: the one
    /// state where the assistant may send input to
    /// the second screen.
    pub input_allowed: bool,
    /// True when the user should be prompted to repair
    /// the Shizuku pairing or start, most often after
    /// a reboot.
    pub prompt_repair: bool,
}

fn make_step(state: SessionState, user_line: &str, diag_line: String, prompt_repair: bool) -> Step {
    Step {
        state,
        user_line: user_line.to_string(),
        diag_line,
        input_allowed: state == SessionState::Active,
        prompt_repair,
    }
}

fn diag(event: SessionEvent, state: SessionState) -> String {
    format!(
        "virtual display: event {}, state {}",
        event.as_str(),
        state.as_str()
    )
}

/// True when a recorded pairing belongs to an earlier
/// boot, which means the phone restarted since Shizuku
/// was set up.
fn boot_changed(facts: &ProbeFacts) -> bool {
    matches!(facts.paired_boot_count, Some(paired) if paired != facts.boot_count)
}

/// The resting step computed from the facts alone.
/// Takeover is the one incoming state that sticks: it
/// holds while the session lives, even though the
/// facts alone would read Active.
fn resting(state: SessionState, event: SessionEvent, facts: &ProbeFacts) -> Step {
    if !facts.shizuku_installed {
        return make_step(
            SessionState::NoShizuku,
            LINE_NO_SHIZUKU,
            diag(event, SessionState::NoShizuku),
            false,
        );
    }
    if !facts.shizuku_alive {
        let paired = facts.paired_boot_count.is_some();
        let line = if boot_changed(facts) {
            LINE_STOPPED_REBOOT
        } else {
            LINE_STOPPED_PLAIN
        };
        return make_step(
            SessionState::ShizukuStopped,
            line,
            diag(event, SessionState::ShizukuStopped),
            paired,
        );
    }
    if !facts.permission_granted {
        return make_step(
            SessionState::NeedsPermission,
            LINE_NEEDS_PERMISSION,
            diag(event, SessionState::NeedsPermission),
            false,
        );
    }
    if facts.session_active {
        if state == SessionState::Takeover {
            return make_step(
                SessionState::Takeover,
                LINE_TAKEOVER,
                diag(event, SessionState::Takeover),
                false,
            );
        }
        return make_step(
            SessionState::Active,
            LINE_ACTIVE,
            diag(event, SessionState::Active),
            false,
        );
    }
    make_step(
        SessionState::Ready,
        LINE_READY,
        diag(event, SessionState::Ready),
        false,
    )
}

/// Advance the session by one event.
///
/// `state` is where the session stood before the
/// event, `facts` is what the shell just measured, and
/// `config` carries the named settings. The returned
/// step is the whole answer: state, user line,
/// diagnostics line, input gate, and repair prompt.
pub fn step(
    state: SessionState,
    event: SessionEvent,
    facts: &ProbeFacts,
    config: &VirtualDisplayConfig,
) -> Step {
    if !config.enabled {
        return make_step(
            SessionState::Off,
            LINE_OFF,
            diag(event, SessionState::Off),
            false,
        );
    }
    match event {
        SessionEvent::Probe => resting(state, event, facts),
        SessionEvent::BootChanged => {
            if boot_changed(facts) && !facts.session_active {
                return make_step(
                    SessionState::ShizukuStopped,
                    LINE_STOPPED_REBOOT,
                    "virtual display: event boot_changed, boot count changed, state shizuku_stopped"
                        .to_string(),
                    true,
                );
            }
            let mut step = resting(state, event, facts);
            if boot_changed(facts) {
                step.diag_line = format!(
                    "virtual display: event boot_changed, boot count changed, state {}",
                    step.state.as_str()
                );
            }
            step
        }
        SessionEvent::PermissionGranted => {
            let mut step = resting(state, event, facts);
            step.diag_line = format!(
                "virtual display: shizuku permission granted, event permission_granted, state {}",
                step.state.as_str()
            );
            step
        }
        SessionEvent::PermissionDenied => {
            if facts.shizuku_alive {
                make_step(
                    SessionState::NeedsPermission,
                    LINE_DENIED,
                    diag(event, SessionState::NeedsPermission),
                    false,
                )
            } else {
                resting(state, event, facts)
            }
        }
        SessionEvent::StartSession => {
            let base = resting(SessionState::Ready, event, facts);
            if !config.background_work_enabled {
                return make_step(
                    base.state,
                    LINE_BACKGROUND_OFF,
                    format!(
                        "virtual display: session start refused, state {}",
                        base.state.as_str()
                    ),
                    base.prompt_repair,
                );
            }
            if base.state == SessionState::Ready {
                make_step(
                    SessionState::Active,
                    LINE_STARTING,
                    diag(event, SessionState::Active),
                    false,
                )
            } else {
                let refused_state = base.state;
                let refused_line = base.user_line.clone();
                make_step(
                    refused_state,
                    &refused_line,
                    format!(
                        "virtual display: session start refused, state {}",
                        refused_state.as_str()
                    ),
                    base.prompt_repair,
                )
            }
        }
        SessionEvent::StopSession => {
            if matches!(state, SessionState::Active | SessionState::Takeover) {
                make_step(
                    SessionState::Ended,
                    LINE_ENDED,
                    diag(event, SessionState::Ended),
                    false,
                )
            } else {
                resting(state, event, facts)
            }
        }
        SessionEvent::TakeoverPressed => {
            if matches!(state, SessionState::Active | SessionState::Takeover) {
                make_step(
                    SessionState::Takeover,
                    LINE_TAKEOVER,
                    diag(event, SessionState::Takeover),
                    false,
                )
            } else {
                resting(state, event, facts)
            }
        }
        SessionEvent::ResumePressed => {
            if state == SessionState::Takeover && facts.session_active {
                make_step(
                    SessionState::Active,
                    LINE_RESUMED,
                    diag(event, SessionState::Active),
                    false,
                )
            } else {
                resting(state, event, facts)
            }
        }
        SessionEvent::IdleTimeout => {
            if matches!(state, SessionState::Active | SessionState::Takeover) {
                make_step(
                    SessionState::Ended,
                    LINE_IDLE_ENDED,
                    diag(event, SessionState::Ended),
                    false,
                )
            } else {
                resting(state, event, facts)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_config() -> VirtualDisplayConfig {
        VirtualDisplayConfig {
            enabled: true,
            background_work_enabled: true,
            idle_timeout_secs: 600,
        }
    }

    fn ready_facts() -> ProbeFacts {
        ProbeFacts {
            shizuku_installed: true,
            shizuku_alive: true,
            permission_granted: true,
            boot_count: 7,
            paired_boot_count: Some(7),
            session_active: false,
            display_id: None,
            foreground_package: String::new(),
        }
    }

    fn active_facts() -> ProbeFacts {
        ProbeFacts {
            session_active: true,
            display_id: Some(3),
            ..ready_facts()
        }
    }

    #[test]
    fn probe_ladder_walks_the_resting_states() {
        let config = on_config();

        let got = step(
            SessionState::Off,
            SessionEvent::Probe,
            &ProbeFacts::default(),
            &config,
        );
        assert_eq!(got.state, SessionState::NoShizuku);
        assert!(!got.input_allowed);
        assert!(!got.prompt_repair);

        let mut facts = ready_facts();
        facts.shizuku_alive = false;
        facts.permission_granted = false;
        facts.paired_boot_count = Some(7);
        let got = step(SessionState::Ready, SessionEvent::Probe, &facts, &config);
        assert_eq!(got.state, SessionState::ShizukuStopped);
        assert!(got.prompt_repair);

        let mut facts = ready_facts();
        facts.permission_granted = false;
        let got = step(SessionState::Ready, SessionEvent::Probe, &facts, &config);
        assert_eq!(got.state, SessionState::NeedsPermission);
        assert!(!got.input_allowed);

        let got = step(
            SessionState::Off,
            SessionEvent::Probe,
            &ready_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ready);
        assert!(got.user_line.contains("ready"));
        assert!(!got.input_allowed);

        let got = step(
            SessionState::Ready,
            SessionEvent::Probe,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Active);
        assert!(got.input_allowed);
    }

    #[test]
    fn takeover_sticks_across_probes() {
        let config = on_config();
        let got = step(
            SessionState::Takeover,
            SessionEvent::Probe,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Takeover);
        assert!(!got.input_allowed);
    }

    #[test]
    fn reboot_leaves_shizuku_stopped_with_a_repair_prompt() {
        let config = on_config();
        let mut facts = ready_facts();
        facts.shizuku_alive = false;
        facts.permission_granted = false;
        facts.boot_count = 8;
        facts.paired_boot_count = Some(7);
        let got = step(SessionState::Ready, SessionEvent::Probe, &facts, &config);
        assert_eq!(got.state, SessionState::ShizukuStopped);
        assert!(got.prompt_repair);
        assert!(got.user_line.contains("restarted"));
        assert!(got.user_line.contains("does not survive a restart"));
    }

    #[test]
    fn stopped_without_a_pairing_does_not_prompt_repair() {
        let config = on_config();
        let mut facts = ready_facts();
        facts.shizuku_alive = false;
        facts.permission_granted = false;
        facts.paired_boot_count = None;
        let got = step(SessionState::Ready, SessionEvent::Probe, &facts, &config);
        assert_eq!(got.state, SessionState::ShizukuStopped);
        assert!(!got.prompt_repair);
        assert!(got.user_line.contains("not running"));
    }

    #[test]
    fn boot_changed_event_names_the_boot_change() {
        let config = on_config();
        let mut facts = ready_facts();
        facts.shizuku_alive = false;
        facts.permission_granted = false;
        facts.boot_count = 8;
        facts.paired_boot_count = Some(7);
        facts.session_active = false;
        let got = step(
            SessionState::Ended,
            SessionEvent::BootChanged,
            &facts,
            &config,
        );
        assert_eq!(got.state, SessionState::ShizukuStopped);
        assert!(got.prompt_repair);
        assert!(got.user_line.contains("restarted"));
        assert!(got.diag_line.contains("boot count changed"));
    }

    #[test]
    fn boot_changed_with_a_live_session_keeps_it_active() {
        let config = on_config();
        let mut facts = active_facts();
        facts.boot_count = 8;
        facts.paired_boot_count = Some(7);
        let got = step(
            SessionState::Active,
            SessionEvent::BootChanged,
            &facts,
            &config,
        );
        assert_eq!(got.state, SessionState::Active);
        assert!(got.input_allowed);
        assert!(got.diag_line.contains("boot count changed"));
    }

    #[test]
    fn permission_granted_and_denied_settle_plainly() {
        let config = on_config();
        let got = step(
            SessionState::NeedsPermission,
            SessionEvent::PermissionGranted,
            &ready_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ready);
        assert!(got.diag_line.contains("permission granted"));

        let mut facts = ready_facts();
        facts.permission_granted = false;
        let got = step(
            SessionState::NeedsPermission,
            SessionEvent::PermissionDenied,
            &facts,
            &config,
        );
        assert_eq!(got.state, SessionState::NeedsPermission);
        assert!(got.user_line.contains("was not given"));
        assert!(!got.input_allowed);
    }

    #[test]
    fn start_refused_without_the_background_work_switch() {
        let config = VirtualDisplayConfig::default();
        assert!(!config.background_work_enabled);
        let got = step(
            SessionState::Ready,
            SessionEvent::StartSession,
            &ready_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ready);
        assert!(!got.input_allowed);
        assert!(got.user_line.contains("Background work is switched off"));
        assert!(got.diag_line.contains("session start refused"));
    }

    #[test]
    fn start_from_ready_with_the_switch_on_goes_active() {
        let config = on_config();
        let got = step(
            SessionState::Ready,
            SessionEvent::StartSession,
            &ready_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Active);
        assert!(got.input_allowed);
        assert!(got.user_line.contains("starting"));
    }

    #[test]
    fn start_refused_from_needs_permission_names_permission() {
        let config = on_config();
        let mut facts = ready_facts();
        facts.permission_granted = false;
        let got = step(
            SessionState::NeedsPermission,
            SessionEvent::StartSession,
            &facts,
            &config,
        );
        assert_eq!(got.state, SessionState::NeedsPermission);
        assert!(!got.input_allowed);
        assert!(got.user_line.contains("go-ahead in Shizuku"));
        assert_eq!(
            got.diag_line,
            "virtual display: session start refused, state needs_permission"
        );
    }

    #[test]
    fn start_refused_when_shizuku_is_stopped_keeps_the_repair_prompt() {
        let config = on_config();
        let mut facts = ready_facts();
        facts.shizuku_alive = false;
        facts.permission_granted = false;
        facts.boot_count = 8;
        facts.paired_boot_count = Some(7);
        let got = step(
            SessionState::ShizukuStopped,
            SessionEvent::StartSession,
            &facts,
            &config,
        );
        assert_eq!(got.state, SessionState::ShizukuStopped);
        assert!(got.prompt_repair);
        assert!(got.user_line.contains("restarted"));
    }

    #[test]
    fn takeover_halts_input_and_resume_restores_it() {
        let config = on_config();
        let got = step(
            SessionState::Active,
            SessionEvent::TakeoverPressed,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Takeover);
        assert!(!got.input_allowed);
        assert!(got.user_line.contains("You have the wheel"));

        let got = step(
            SessionState::Takeover,
            SessionEvent::TakeoverPressed,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Takeover);
        assert!(!got.input_allowed);

        let got = step(
            SessionState::Takeover,
            SessionEvent::ResumePressed,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Active);
        assert!(got.input_allowed);
        assert!(got.user_line.contains("has the second screen again"));
    }

    #[test]
    fn stop_and_idle_timeout_end_with_input_off() {
        let config = on_config();
        let got = step(
            SessionState::Active,
            SessionEvent::StopSession,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ended);
        assert!(!got.input_allowed);
        assert!(got.user_line.contains("session ended"));

        let got = step(
            SessionState::Takeover,
            SessionEvent::IdleTimeout,
            &active_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ended);
        assert!(!got.input_allowed);
        assert!(got.user_line.contains("sat idle past its limit"));

        let got = step(
            SessionState::Ready,
            SessionEvent::StopSession,
            &ready_facts(),
            &config,
        );
        assert_eq!(got.state, SessionState::Ready);
    }

    #[test]
    fn disabled_config_forces_off_for_every_event() {
        let config = VirtualDisplayConfig {
            enabled: false,
            background_work_enabled: true,
            idle_timeout_secs: 600,
        };
        for event in [
            SessionEvent::Probe,
            SessionEvent::StartSession,
            SessionEvent::BootChanged,
            SessionEvent::IdleTimeout,
        ] {
            let got = step(SessionState::Active, event, &active_facts(), &config);
            assert_eq!(got.state, SessionState::Off);
            assert!(!got.input_allowed);
            assert!(!got.prompt_repair);
            assert!(got.user_line.contains("turned off in settings"));
        }
    }

    #[test]
    fn diag_lines_never_carry_the_foreground_package() {
        let config = on_config();
        let mut facts = active_facts();
        facts.foreground_package = "com.example.secretapp".to_string();
        for event in [
            SessionEvent::Probe,
            SessionEvent::TakeoverPressed,
            SessionEvent::StopSession,
        ] {
            let got = step(SessionState::Active, event, &facts, &config);
            assert!(!got.diag_line.contains("com.example.secretapp"));
            assert!(!got.user_line.contains("com.example.secretapp"));
        }
    }
}
