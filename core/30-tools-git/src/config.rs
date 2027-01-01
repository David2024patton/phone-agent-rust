//! Plain values the shell passes in for the git tools.
//!
//! This crate is transport free and config free: it never
//! reads 01-config itself. The shell reads the named
//! settings there and hands this struct in, so the
//! defaults here mirror the 01-config defaults for the
//! same values.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::contract::{class_default_on, spec_for};

/// The settings the git tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct GitConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// The workspace folder the repository lives in.
    /// Every git command runs with this as its working
    /// directory.
    pub root: PathBuf,
    /// The shell the runner runs commands through, called
    /// with "-c" and the command. The same road the
    /// workspace family's Bash tool uses.
    pub shell_path: String,
    /// How long one git command may run before it is
    /// killed, in milliseconds: the original's 60 second
    /// git timeout.
    pub timeout_ms: u64,
    /// How long the shorter check commands (the global
    /// config fix) may run, in milliseconds.
    pub check_timeout_ms: u64,
    /// Cap on the characters one git call returns.
    pub max_output_chars: usize,
    /// Default commit count for git_log.
    pub log_default_limit: u32,
    /// Largest commit count git_log accepts.
    pub log_max_limit: u32,
    /// Most index lock retries for one git call.
    pub lock_max_retries: u32,
    /// Base delay between index lock retries, in
    /// milliseconds; the original doubles it per attempt.
    pub lock_retry_base_ms: u64,
    /// The identity git_commit configures when git has
    /// none (the original's auto-configure flow).
    pub identity_name: String,
    /// The identity email paired with identity_name.
    pub identity_email: String,
    /// The provisioned global gitconfig (NG29): when set,
    /// the runner exports it as GIT_CONFIG_GLOBAL, so git
    /// picks up the provisioned identity and credential
    /// rewrite. None leaves the shell's own resolution.
    pub git_config_global: Option<PathBuf>,
    /// The folder holding the provisioned gh hosts file
    /// (NG29): when set, the runner exports it as
    /// GH_CONFIG_DIR.
    pub gh_config_dir: Option<PathBuf>,
    /// The Linux environment config, when the shell
    /// wires one in (part B, 0.36.142): when the
    /// environment is provisioned, git commands run
    /// inside it through the environment core's
    /// invocation (the prefix git is the first git
    /// that survives the app sandbox), with the NG29
    /// exports above still applied on top. None, or an
    /// unprovisioned environment, keeps the configured
    /// shell road.
    pub linux_env: Option<pa_linux_env::LinuxEnvConfig>,
}

impl GitConfig {
    /// Whether one tool may run: its own toggle when it
    /// has one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.enabled.get(name) {
            return *value;
        }
        match spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            master_enabled: true,
            enabled: HashMap::new(),
            root: PathBuf::from("workspace"),
            shell_path: "/bin/sh".to_owned(),
            timeout_ms: 60_000,
            check_timeout_ms: 30_000,
            max_output_chars: 24_000,
            log_default_limit: 20,
            log_max_limit: 100,
            lock_max_retries: 3,
            lock_retry_base_ms: 200,
            identity_name: "Android Harness".to_owned(),
            identity_email: "harness@android.local".to_owned(),
            git_config_global: None,
            gh_config_dir: None,
            linux_env: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original() {
        let config = GitConfig::default();
        assert_eq!(config.timeout_ms, 60_000);
        assert_eq!(config.max_output_chars, 24_000);
        assert_eq!(config.log_default_limit, 20);
        assert_eq!(config.log_max_limit, 100);
        assert_eq!(config.identity_name, "Android Harness");
        assert_eq!(config.identity_email, "harness@android.local");
    }

    #[test]
    fn toggles_fall_back_to_class_defaults() {
        let mut config = GitConfig::default();
        assert!(config.enabled("git_status"));
        assert!(!config.enabled("git_commit"));
        assert!(!config.enabled("nope"));
        config.enabled.insert("git_commit".to_owned(), true);
        assert!(config.enabled("git_commit"));
    }
}
