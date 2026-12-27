//! Provisioning: materialize (or remove) the toolchain
//! copies of the GitHub auth state under one prefix.
//!
//! Idempotent by construction: every call recomputes the
//! desired bodies and rewrites any file whose content or
//! mode has drifted, exactly like the original's
//! `materializeGitHub` plus `gitGlobalConfig` drift check.
//! The report carries counts and plain-words notes only:
//! never a token, never a file body.

use std::path::{Path, PathBuf};

use crate::bodies::{gh_hosts_yaml, git_config_body, has_token, token_file_body};
use crate::config::ProvisionConfig;
use crate::write_private::{file_mode_of, remove_file, write_private};

/// What one provisioning pass did, in counts and words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionReport {
    /// True when a token was provisioned; false when the
    /// pass removed the auth files (sign-out shape).
    pub provisioned: bool,
    /// Files written or rewritten on this pass.
    pub files_written: u32,
    /// Files removed on this pass.
    pub files_removed: u32,
    /// Plain-words diagnostic notes, safe for the diag log
    /// and a telemetry pulse: event names and outcomes
    /// only, never a token or a file body.
    pub diag_notes: Vec<String>,
    /// The telemetry event name for this pass.
    pub event: &'static str,
}

/// The three provisioned paths under one prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionPaths {
    /// The token file: `<prefix>/home/.gh-token` by default.
    pub token_file: PathBuf,
    /// The gh hosts file:
    /// `<prefix>/home/.config/gh/hosts.yml` by default.
    pub gh_hosts_file: PathBuf,
    /// The global gitconfig: `<prefix>/etc/gitconfig` by
    /// default.
    pub gitconfig_file: PathBuf,
}

/// Resolve the provisioned paths for `prefix` from config.
pub fn paths(prefix: &Path, config: &ProvisionConfig) -> ProvisionPaths {
    ProvisionPaths {
        token_file: prefix.join(&config.token_file_rel),
        gh_hosts_file: prefix.join(&config.gh_hosts_file_rel),
        gitconfig_file: prefix.join(&config.gitconfig_file_rel),
    }
}

/// Materialize the auth state for `token` under `prefix`,
/// or remove it when `token` is absent or blank (the
/// sign-out shape). The gitconfig is written either way:
/// without a token it carries the identity and defaults
/// with no credential rewrite, matching the original.
pub fn provision(
    prefix: &Path,
    config: &ProvisionConfig,
    token: Option<&str>,
) -> Result<ProvisionReport, String> {
    if !config.enabled {
        return Ok(ProvisionReport {
            provisioned: false,
            files_written: 0,
            files_removed: 0,
            diag_notes: vec!["github provision: skipped, the provisioning switch is off".to_owned()],
            event: "github_provision_skipped",
        });
    }
    let paths = paths(prefix, config);
    let signed_in = has_token(token);
    let mut written = 0u32;
    let mut removed = 0u32;

    // The gitconfig rewrite (or its no-token shape).
    let desired = git_config_body(config, token);
    let current = std::fs::read_to_string(&paths.gitconfig_file).ok();
    if current.as_deref() != Some(desired.as_str())
        || file_mode_of(&paths.gitconfig_file) != Some(config.file_mode)
    {
        write_private(
            &paths.gitconfig_file,
            &desired,
            config.file_mode,
            "gitconfig",
        )?;
        written += 1;
    }

    if signed_in {
        let token = token.unwrap_or_default();
        write_if_drifted(
            &paths.token_file,
            &token_file_body(token),
            config.file_mode,
            "token file",
            &mut written,
        )?;
        let hosts = gh_hosts_yaml(config, Some(token))
            .ok_or_else(|| "gh hosts file: its body could not be built".to_owned())?;
        write_if_drifted(
            &paths.gh_hosts_file,
            &hosts,
            config.file_mode,
            "gh hosts file",
            &mut written,
        )?;
    } else {
        for (path, role) in [
            (&paths.token_file, "token file"),
            (&paths.gh_hosts_file, "gh hosts file"),
        ] {
            if path.exists() {
                remove_file(path, role)?;
                removed += 1;
            }
        }
    }

    Ok(ProvisionReport {
        provisioned: signed_in,
        files_written: written,
        files_removed: removed,
        diag_notes: vec![if signed_in {
            "github provision: toolchain files materialized for the signed-in account".to_owned()
        } else {
            "github provision: toolchain auth files removed, gitconfig kept without a rewrite"
                .to_owned()
        }],
        event: if signed_in {
            "github_provisioned"
        } else {
            "github_deprovisioned"
        },
    })
}

/// Rewrite one file only when its content or mode drifted.
fn write_if_drifted(
    path: &Path,
    desired: &str,
    mode: u32,
    role: &str,
    written: &mut u32,
) -> Result<(), String> {
    let current = std::fs::read_to_string(path).ok();
    if current.as_deref() != Some(desired) || file_mode_of(path) != Some(mode) {
        write_private(path, desired, mode, role)?;
        *written += 1;
    }
    Ok(())
}

/// Verify the provisioned state matches `token`, the
/// original's `checkMaterialized`: with a token, both auth
/// files exist with the exact bodies; without one, both
/// are absent. The gitconfig must equal its desired body
/// either way. Error strings name the file role only.
pub fn check_materialized(
    prefix: &Path,
    config: &ProvisionConfig,
    token: Option<&str>,
) -> Result<(), String> {
    let paths = paths(prefix, config);
    if has_token(token) {
        let token = token.unwrap_or_default();
        let token_ok = std::fs::read_to_string(&paths.token_file)
            .map(|body| body.trim() == token.trim())
            .unwrap_or(false);
        if !token_ok {
            return Err(
                "GitHub credentials could not be applied to the local toolchain. \
                 Check storage and retry."
                    .to_owned(),
            );
        }
        let hosts_ok = std::fs::read_to_string(&paths.gh_hosts_file)
            .map(|body| Some(body) == gh_hosts_yaml(config, Some(token)))
            .unwrap_or(false);
        if !hosts_ok {
            return Err(
                "GitHub CLI credentials could not be updated. Check storage and retry.".to_owned(),
            );
        }
    } else if paths.token_file.exists() || paths.gh_hosts_file.exists() {
        return Err(
            "GitHub credentials could not be removed from the local toolchain. \
             Check storage and retry."
                .to_owned(),
        );
    }
    let gitconfig_ok = std::fs::read_to_string(&paths.gitconfig_file)
        .map(|body| body == git_config_body(config, token))
        .unwrap_or(false);
    if !gitconfig_ok {
        return Err("Git config could not be applied to the local toolchain. \
             Check storage and retry."
            .to_owned());
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    // Invented for these tests only; never a real credential.
    const FAKE: &str = "fake-token-for-tests-only";

    fn temp_prefix(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-gh-prov-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn provision_writes_all_three_files_at_0600() {
        let prefix = temp_prefix("write");
        let config = ProvisionConfig::default();
        let report = provision(&prefix, &config, Some(FAKE)).expect("provision");
        assert!(report.provisioned);
        assert_eq!(report.files_written, 3);
        let paths = paths(&prefix, &config);
        for file in [
            &paths.token_file,
            &paths.gh_hosts_file,
            &paths.gitconfig_file,
        ] {
            assert!(file.is_file(), "missing {file:?}");
            assert_eq!(mode(file), 0o600, "mode of {file:?}");
        }
        assert_eq!(
            std::fs::read_to_string(&paths.token_file).expect("token"),
            format!("{FAKE}\n")
        );
        check_materialized(&prefix, &config, Some(FAKE)).expect("check");
        // The report never carries the token.
        assert!(!format!("{report:?}").contains(FAKE));
        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[test]
    fn provision_is_idempotent() {
        let prefix = temp_prefix("idem");
        let config = ProvisionConfig::default();
        provision(&prefix, &config, Some(FAKE)).expect("first");
        let second = provision(&prefix, &config, Some(FAKE)).expect("second");
        assert_eq!(second.files_written, 0);
        assert_eq!(second.files_removed, 0);
        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[test]
    fn provision_repairs_drift_and_wide_modes() {
        let prefix = temp_prefix("drift");
        let config = ProvisionConfig::default();
        provision(&prefix, &config, Some(FAKE)).expect("first");
        let paths = paths(&prefix, &config);
        std::fs::write(&paths.token_file, "stale\n").expect("stale write");
        std::fs::set_permissions(&paths.gh_hosts_file, std::fs::Permissions::from_mode(0o644))
            .expect("widen");
        let report = provision(&prefix, &config, Some(FAKE)).expect("repair");
        assert_eq!(report.files_written, 2);
        assert_eq!(mode(&paths.gh_hosts_file), 0o600);
        check_materialized(&prefix, &config, Some(FAKE)).expect("check");
        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[test]
    fn sign_out_removes_auth_files_and_keeps_plain_gitconfig() {
        let prefix = temp_prefix("out");
        let config = ProvisionConfig::default();
        provision(&prefix, &config, Some(FAKE)).expect("provision");
        let report = provision(&prefix, &config, None).expect("deprovision");
        assert!(!report.provisioned);
        assert_eq!(report.files_removed, 2);
        let paths = paths(&prefix, &config);
        assert!(!paths.token_file.exists());
        assert!(!paths.gh_hosts_file.exists());
        let gitconfig = std::fs::read_to_string(&paths.gitconfig_file).expect("gitconfig");
        assert!(!gitconfig.contains("insteadOf"));
        assert!(!gitconfig.contains(FAKE));
        check_materialized(&prefix, &config, None).expect("check");
        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[test]
    fn disabled_switch_writes_nothing() {
        let prefix = temp_prefix("off");
        let mut config = ProvisionConfig::default();
        config.enabled = false;
        let report = provision(&prefix, &config, Some(FAKE)).expect("skipped");
        assert_eq!(report.event, "github_provision_skipped");
        assert!(!prefix.exists());
        let _ = std::fs::remove_dir_all(&prefix);
    }
}
