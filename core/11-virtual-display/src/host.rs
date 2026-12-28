//! The facts the shell reports with every event.
//!
//! The shell measures, this crate decides. The shell
//! owns the platform objects (the Shizuku binding, the
//! display itself, the capsule screen) and reports
//! what it measured in this struct; the policy in
//! `crate::policy` turns the facts into a session
//! state, a line for the user, and a line for
//! diagnostics. No fact here is a decision.

/// What the shell measured about Shizuku, the pairing,
/// and the session, at the moment of one event.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ProbeFacts {
    /// True when Shizuku is installed on the phone.
    pub shizuku_installed: bool,
    /// True when the Shizuku helper is running.
    pub shizuku_alive: bool,
    /// True when the user has given AlphaAide its
    /// go-ahead in Shizuku.
    pub permission_granted: bool,
    /// The system's own boot counter: how many times
    /// the phone has booted. It only ever grows.
    pub boot_count: u32,
    /// The boot count the shell recorded when Shizuku
    /// permission was granted, or None when no pairing
    /// was ever recorded. A current boot count that
    /// differs from this one means the phone rebooted,
    /// and Shizuku, which does not survive a reboot,
    /// needs its re-pairing prompt.
    pub paired_boot_count: Option<u32>,
    /// True when a virtual display session is running.
    pub session_active: bool,
    /// The id of the virtual display, when a session
    /// is running.
    pub display_id: Option<i32>,
    /// The package in front on the real screen, as the
    /// shell reports it. The policy never puts this
    /// value in a user line or a diagnostics line; it
    /// rides here so other surfaces can consult the
    /// same facts.
    pub foreground_package: String,
}

impl ProbeFacts {
    /// The facts as one JSON string, the shape they
    /// cross the shell seam in.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Facts parsed back from the seam's JSON string,
    /// or None when the text is not a facts object.
    pub fn from_json(text: &str) -> Option<ProbeFacts> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_default_to_nothing_measured() {
        let facts = ProbeFacts::default();
        assert!(!facts.shizuku_installed);
        assert!(!facts.shizuku_alive);
        assert!(!facts.permission_granted);
        assert_eq!(facts.boot_count, 0);
        assert_eq!(facts.paired_boot_count, None);
        assert!(!facts.session_active);
        assert_eq!(facts.display_id, None);
        assert_eq!(facts.foreground_package, "");
    }

    #[test]
    fn facts_round_trip_through_json() {
        let facts = ProbeFacts {
            shizuku_installed: true,
            shizuku_alive: true,
            permission_granted: true,
            boot_count: 8,
            paired_boot_count: Some(7),
            session_active: true,
            display_id: Some(3),
            foreground_package: "com.example.app".to_string(),
        };
        let text = facts.to_json();
        let back = ProbeFacts::from_json(&text).expect("deserialize");
        assert_eq!(back, facts);
        assert_eq!(ProbeFacts::from_json("not json"), None);
    }
}
