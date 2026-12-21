//! The state and event vocabularies for the virtual
//! display session.
//!
//! Every surface that talks about the second screen
//! uses these words: the shell reports events in this
//! vocabulary, the policy answers with a state in this
//! vocabulary, and diagnostics carry the same words, so
//! one session reads the same way everywhere it is
//! named.

/// Where the virtual display session stands.
///
/// The resting states (Off, NoShizuku, ShizukuStopped,
/// NeedsPermission, Ready) are where the session sits
/// between jobs. Active and Takeover are the two live
/// states. Ended is a momentary resting word the UI
/// shows right after a session ends, before the next
/// probe settles it back to Ready or another resting
/// state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SessionState {
    /// The feature is turned off in settings.
    Off,
    /// Shizuku is not installed on the phone.
    NoShizuku,
    /// Shizuku is installed but not running, most
    /// often because the phone restarted.
    ShizukuStopped,
    /// Shizuku is running but AlphaAide does not have
    /// the user's go-ahead in Shizuku yet.
    NeedsPermission,
    /// Shizuku is ready and no session is running.
    Ready,
    /// A session is running and the assistant may
    /// send input to the second screen.
    Active,
    /// A session is running and the user has taken
    /// the wheel; the assistant's input is off.
    Takeover,
    /// A session just ended; shown until the next
    /// probe settles the resting state.
    Ended,
}

impl SessionState {
    /// The word for this state, as it appears in
    /// diagnostics and across the shell seam.
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Off => "off",
            SessionState::NoShizuku => "no_shizuku",
            SessionState::ShizukuStopped => "shizuku_stopped",
            SessionState::NeedsPermission => "needs_permission",
            SessionState::Ready => "ready",
            SessionState::Active => "active",
            SessionState::Takeover => "takeover",
            SessionState::Ended => "ended",
        }
    }

    /// The state for a word, or None when the word
    /// names no state.
    pub fn from_word(word: &str) -> Option<SessionState> {
        match word {
            "off" => Some(SessionState::Off),
            "no_shizuku" => Some(SessionState::NoShizuku),
            "shizuku_stopped" => Some(SessionState::ShizukuStopped),
            "needs_permission" => Some(SessionState::NeedsPermission),
            "ready" => Some(SessionState::Ready),
            "active" => Some(SessionState::Active),
            "takeover" => Some(SessionState::Takeover),
            "ended" => Some(SessionState::Ended),
            _ => None,
        }
    }
}

/// Something that happened to the virtual display
/// session: a probe result, a permission answer, a
/// button press, or a timer firing. The shell reports
/// events; the policy in `crate::policy` decides what
/// each one means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SessionEvent {
    /// The shell measured the phone and is asking
    /// where the session stands.
    Probe,
    /// The user gave AlphaAide its go-ahead in Shizuku.
    PermissionGranted,
    /// The user did not give the go-ahead in Shizuku.
    PermissionDenied,
    /// A long job asked for the second screen.
    StartSession,
    /// The session was told to stop.
    StopSession,
    /// The user pressed take over on the capsule.
    TakeoverPressed,
    /// The user handed the second screen back.
    ResumePressed,
    /// The session sat idle past its limit.
    IdleTimeout,
    /// The phone's boot count changed, which means
    /// the phone restarted.
    BootChanged,
}

impl SessionEvent {
    /// The word for this event, as it appears in
    /// diagnostics and across the shell seam.
    pub fn as_str(self) -> &'static str {
        match self {
            SessionEvent::Probe => "probe",
            SessionEvent::PermissionGranted => "permission_granted",
            SessionEvent::PermissionDenied => "permission_denied",
            SessionEvent::StartSession => "start_session",
            SessionEvent::StopSession => "stop_session",
            SessionEvent::TakeoverPressed => "takeover",
            SessionEvent::ResumePressed => "resume",
            SessionEvent::IdleTimeout => "idle_timeout",
            SessionEvent::BootChanged => "boot_changed",
        }
    }

    /// The event for a word, or None when the word
    /// names no event.
    pub fn from_word(word: &str) -> Option<SessionEvent> {
        match word {
            "probe" => Some(SessionEvent::Probe),
            "permission_granted" => Some(SessionEvent::PermissionGranted),
            "permission_denied" => Some(SessionEvent::PermissionDenied),
            "start_session" => Some(SessionEvent::StartSession),
            "stop_session" => Some(SessionEvent::StopSession),
            "takeover" => Some(SessionEvent::TakeoverPressed),
            "resume" => Some(SessionEvent::ResumePressed),
            "idle_timeout" => Some(SessionEvent::IdleTimeout),
            "boot_changed" => Some(SessionEvent::BootChanged),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_words_round_trip() {
        for state in [
            SessionState::Off,
            SessionState::NoShizuku,
            SessionState::ShizukuStopped,
            SessionState::NeedsPermission,
            SessionState::Ready,
            SessionState::Active,
            SessionState::Takeover,
            SessionState::Ended,
        ] {
            assert_eq!(SessionState::from_word(state.as_str()), Some(state));
        }
        assert_eq!(SessionState::Off.as_str(), "off");
        assert_eq!(SessionState::NoShizuku.as_str(), "no_shizuku");
        assert_eq!(SessionState::ShizukuStopped.as_str(), "shizuku_stopped");
        assert_eq!(SessionState::NeedsPermission.as_str(), "needs_permission");
        assert_eq!(SessionState::Ready.as_str(), "ready");
        assert_eq!(SessionState::Active.as_str(), "active");
        assert_eq!(SessionState::Takeover.as_str(), "takeover");
        assert_eq!(SessionState::Ended.as_str(), "ended");
        assert_eq!(SessionState::from_word("running"), None);
    }

    #[test]
    fn event_words_round_trip() {
        for event in [
            SessionEvent::Probe,
            SessionEvent::PermissionGranted,
            SessionEvent::PermissionDenied,
            SessionEvent::StartSession,
            SessionEvent::StopSession,
            SessionEvent::TakeoverPressed,
            SessionEvent::ResumePressed,
            SessionEvent::IdleTimeout,
            SessionEvent::BootChanged,
        ] {
            assert_eq!(SessionEvent::from_word(event.as_str()), Some(event));
        }
        assert_eq!(SessionEvent::Probe.as_str(), "probe");
        assert_eq!(
            SessionEvent::PermissionGranted.as_str(),
            "permission_granted"
        );
        assert_eq!(SessionEvent::PermissionDenied.as_str(), "permission_denied");
        assert_eq!(SessionEvent::StartSession.as_str(), "start_session");
        assert_eq!(SessionEvent::StopSession.as_str(), "stop_session");
        assert_eq!(SessionEvent::TakeoverPressed.as_str(), "takeover");
        assert_eq!(SessionEvent::ResumePressed.as_str(), "resume");
        assert_eq!(SessionEvent::IdleTimeout.as_str(), "idle_timeout");
        assert_eq!(SessionEvent::BootChanged.as_str(), "boot_changed");
        assert_eq!(SessionEvent::from_word("explode"), None);
    }
}
