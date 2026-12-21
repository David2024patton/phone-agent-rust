//! Plain values the shell passes in for the virtual
//! display session policy.
//!
//! This crate is transport free and config free: it
//! never reads 01-config itself. The shell reads the
//! named settings there and hands this struct in, so
//! the defaults here mirror the 01-config defaults for
//! the same values.

/// The settings the virtual display session runs
/// under.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VirtualDisplayConfig {
    /// Master switch for the whole feature, mapped
    /// from the 01-config setting
    /// `virtual_display_enabled`.
    pub enabled: bool,
    /// Whether a long job may run on the second screen
    /// while the user keeps the real screen, mapped
    /// from the 01-config setting
    /// `hands_background_work_enabled`. This switch
    /// gates every session start.
    pub background_work_enabled: bool,
    /// How long a session may sit idle before it ends,
    /// in seconds, mapped from the 01-config setting
    /// `vd_session_idle_timeout_secs`.
    pub idle_timeout_secs: u64,
}

impl Default for VirtualDisplayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            background_work_enabled: false,
            idle_timeout_secs: 600,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_config_settings() {
        let config = VirtualDisplayConfig::default();
        assert!(config.enabled);
        assert!(!config.background_work_enabled);
        assert_eq!(config.idle_timeout_secs, 600);
    }
}
