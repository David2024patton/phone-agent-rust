//! Plain values the shell passes in for GitHub toolchain
//! provisioning.
//!
//! This crate is transport free and config free: it never
//! reads 01-config itself. The shell reads the named
//! settings there and hands this struct in, so the defaults
//! here mirror the 01-config defaults for the same values.

use std::path::PathBuf;

/// The settings GitHub provisioning runs under. Every file
/// name, host, and identity is a named value here, never a
/// literal buried in the provisioning logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionConfig {
    /// Master switch for provisioning. When off, no files
    /// are written or removed.
    pub enabled: bool,
    /// Token file path, relative to the toolchain prefix:
    /// the file agents and shell tools read for the token.
    pub token_file_rel: PathBuf,
    /// gh CLI auth file path, relative to the prefix.
    pub gh_hosts_file_rel: PathBuf,
    /// Global gitconfig path, relative to the prefix.
    pub gitconfig_file_rel: PathBuf,
    /// The host the gh hosts file and the gitconfig rewrite
    /// authenticate against.
    pub gh_host: String,
    /// Commit identity name written into the gitconfig, so
    /// fresh clones can commit without a setup prompt.
    pub git_user_name: String,
    /// Commit identity email written into the gitconfig.
    pub git_user_email: String,
    /// Permission bits for every provisioned file, applied
    /// from the first byte: 0o600 in the 01-config default.
    pub file_mode: u32,
}

impl Default for ProvisionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            token_file_rel: PathBuf::from("home/.gh-token"),
            gh_hosts_file_rel: PathBuf::from("home/.config/gh/hosts.yml"),
            gitconfig_file_rel: PathBuf::from("etc/gitconfig"),
            gh_host: "github.com".to_owned(),
            git_user_name: "Android Harness".to_owned(),
            git_user_email: "harness@android.local".to_owned(),
            file_mode: 0o600,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original_paths() {
        let config = ProvisionConfig::default();
        assert!(config.enabled);
        assert_eq!(config.token_file_rel, PathBuf::from("home/.gh-token"));
        assert_eq!(
            config.gh_hosts_file_rel,
            PathBuf::from("home/.config/gh/hosts.yml")
        );
        assert_eq!(config.gitconfig_file_rel, PathBuf::from("etc/gitconfig"));
        assert_eq!(config.file_mode, 0o600);
    }
}
