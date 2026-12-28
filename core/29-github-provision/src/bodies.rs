//! The exact file bodies provisioning writes, ported from
//! the original AndroidHarness `GitHubProvision.kt`.
//!
//! The token value appears only inside these returned
//! bodies, which the caller writes straight to the
//! provisioned files. Bodies are never logged, never put
//! in a diagnostic line, and never carried in an outcome.

use crate::config::ProvisionConfig;

/// Whether a token counts as present: non-null and non-blank,
/// the original's `hasToken`.
pub fn has_token(token: Option<&str>) -> bool {
    token.is_some_and(|token| !token.trim().is_empty())
}

/// The full global gitconfig body: safe.directory, a default
/// commit identity (fresh clones can commit without the
/// "Please tell me who you are" stop), main as the default
/// branch, and, with a token, the insteadOf rewrite that
/// injects the token into every `https://github.com/` URL.
/// With no token, everything except the rewrite is still
/// written, so HTTPS clones of public repos keep working
/// anonymously. Byte for byte the original's `gitConfigBody`.
pub fn git_config_body(config: &ProvisionConfig, token: Option<&str>) -> String {
    let mut body = String::new();
    body.push_str("[safe]\n\tdirectory = *\n");
    body.push_str(&format!(
        "[user]\n\tname = {}\n\temail = {}\n",
        config.git_user_name, config.git_user_email
    ));
    body.push_str("[init]\n\tdefaultBranch = main\n");
    if has_token(token) {
        body.push_str(&format!(
            "[url \"https://x-access-token:{}@{}/\"]\n",
            token.unwrap_or_default().trim(),
            config.gh_host
        ));
        body.push_str(&format!("\tinsteadOf = https://{}/\n", config.gh_host));
    }
    body
}

/// The minimal gh hosts.yml that authenticates the gh CLI
/// with the same token: the file `gh auth login --with-token`
/// would have produced, without the interactive login. None
/// when there is no token (the file is removed instead).
/// Byte for byte the original's `ghHostsYaml`.
pub fn gh_hosts_yaml(config: &ProvisionConfig, token: Option<&str>) -> Option<String> {
    if !has_token(token) {
        return None;
    }
    Some(format!(
        "{}:\n    git_protocol: https\n    oauth_token: {}\n",
        config.gh_host,
        token.unwrap_or_default().trim()
    ))
}

/// The token file body: the trimmed token plus one newline,
/// the original's token file content.
pub fn token_file_body(token: &str) -> String {
    format!("{}\n", token.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test tokens are invented for these tests only. They are
    // never a real credential and never leave this file.
    const FAKE: &str = "fake-token-for-tests-only";

    #[test]
    fn git_config_with_token_matches_original_shape() {
        let config = ProvisionConfig::default();
        let body = git_config_body(&config, Some(FAKE));
        let expected = concat!(
            "[safe]\n\tdirectory = *\n",
            "[user]\n\tname = Android Harness\n\temail = harness@android.local\n",
            "[init]\n\tdefaultBranch = main\n",
        )
        .to_owned()
            + &format!(
                "[url \"https://x-access-token:{FAKE}@github.com/\"]\n\
                 \tinsteadOf = https://github.com/\n"
            );
        assert_eq!(body, expected);
    }

    #[test]
    fn git_config_without_token_has_no_rewrite() {
        let config = ProvisionConfig::default();
        for token in [None, Some(""), Some("   ")] {
            let body = git_config_body(&config, token);
            assert!(body.contains("[safe]\n\tdirectory = *\n"));
            assert!(body.contains("[init]\n\tdefaultBranch = main\n"));
            assert!(!body.contains("insteadOf"));
            assert!(!body.contains("x-access-token"));
        }
    }

    #[test]
    fn gh_hosts_yaml_matches_original_shape() {
        let config = ProvisionConfig::default();
        assert_eq!(
            gh_hosts_yaml(&config, Some(FAKE)).as_deref(),
            Some(
                format!("github.com:\n    git_protocol: https\n    oauth_token: {FAKE}\n").as_str()
            )
        );
        assert_eq!(gh_hosts_yaml(&config, None), None);
        assert_eq!(gh_hosts_yaml(&config, Some("  ")), None);
    }

    #[test]
    fn token_body_trims_and_adds_one_newline() {
        assert_eq!(token_file_body(&format!("  {FAKE} ")), format!("{FAKE}\n"));
    }
}
