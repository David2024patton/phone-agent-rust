//! Plain values the shell passes in for the GitHub
//! workspace flow.
//!
//! This crate never reads 01-config itself. The shell reads
//! the named `github_workspace_*` settings there and hands
//! this struct in, so the defaults here mirror the 01-config
//! defaults for the same values.

/// The settings the GitHub workspace flow runs under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GhWorkspaceConfig {
    /// The git program to run: a name on the path or a full
    /// path. Setting `github_workspace_git_path`.
    pub git_path: String,
    /// GIT_EXEC_PATH handed to git. Empty means git uses
    /// its own compiled-in helper folder. Setting
    /// `github_workspace_git_exec_path`.
    pub git_exec_path: String,
    /// The base a repository name is cloned from, and the
    /// base a connect writes as origin. Setting
    /// `github_workspace_clone_base`.
    pub clone_base: String,
    /// Base URL for the GitHub API calls this flow makes.
    /// Setting `github_workspace_api_base`.
    pub api_base: String,
    /// Whether the API base demands a sign-in token before
    /// the publish and pull request steps run. Setting
    /// `github_workspace_api_requires_token`.
    pub api_requires_token: bool,
    /// Switch for the publish half of the flow. Ships off.
    /// Setting `github_workspace_publish_enabled`.
    pub publish_enabled: bool,
    /// Cap on the bytes of git output one command may
    /// return, counted on stdout and stderr separately.
    /// Setting `github_workspace_git_output_max_bytes`.
    pub git_output_max_bytes: usize,
    /// The most commits the pull request comparison lists.
    /// Setting `github_workspace_max_pr_commits`.
    pub max_pr_commits: u32,
    /// The most files the pull request comparison lists.
    /// Setting `github_workspace_max_pr_files`.
    pub max_pr_files: u32,
    /// Cap on the pull request body text, in characters.
    /// Setting `github_workspace_pr_body_max_chars`.
    pub pr_body_max_chars: usize,
    /// Repositories per page of the signed-in list.
    /// Setting `github_workspace_repo_list_page_size`.
    pub repo_list_page_size: u32,
    /// Commit author name for the publish commit, passed to
    /// git for that commit only. Empty means the
    /// repository's own git configuration decides. Setting
    /// `github_workspace_commit_name`.
    pub commit_name: String,
    /// Commit author email, the pair of `commit_name`.
    /// Setting `github_workspace_commit_email`.
    pub commit_email: String,
}

impl Default for GhWorkspaceConfig {
    fn default() -> Self {
        Self {
            git_path: "git".to_string(),
            git_exec_path: String::new(),
            clone_base: "https://github.com/".to_string(),
            api_base: "https://api.github.com".to_string(),
            api_requires_token: true,
            publish_enabled: false,
            git_output_max_bytes: 256_000,
            max_pr_commits: 50,
            max_pr_files: 300,
            pr_body_max_chars: 60_000,
            repo_list_page_size: 30,
            commit_name: String::new(),
            commit_email: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_named_settings() {
        let config = GhWorkspaceConfig::default();
        assert!(!config.publish_enabled);
        assert!(config.api_requires_token);
        assert_eq!(config.clone_base, "https://github.com/");
        assert_eq!(config.git_output_max_bytes, 256_000);
        assert_eq!(config.max_pr_commits, 50);
        assert_eq!(config.max_pr_files, 300);
    }
}
