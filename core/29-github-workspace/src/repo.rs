//! Deterministic git operations over one checked-out
//! workspace, ported from the original's
//! GitHubRepository.kt. Never force-pushes.
//!
//! Every operation runs through a [`RepoClient`]: a git
//! runner plus the workspace folder plus the output cap.
//! A command whose output reaches the cap fails the whole
//! operation, because a commit must never be built from an
//! incomplete file list (the original's rule).

use std::path::{Path, PathBuf};

use crate::changes::{parse_git_changes, parse_numstat, GitChange, PrFile};
use crate::git_runner::{GitOutput, GitRunner};
use crate::url;

/// A staged failure: the step that failed and the plain
/// detail, which has already been through the failure-hint
/// mapper and the secret redactor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpFailure {
    /// The step that failed, for example "Push".
    pub stage: String,
    /// The plain-words detail.
    pub detail: String,
}

impl OpFailure {
    /// Build a failure for `stage` from raw git output.
    pub fn from_git(stage: &str, code: i32, output: &str) -> Self {
        OpFailure {
            stage: stage.to_string(),
            detail: failure_hint(code, output),
        }
    }

    /// Build a failure with detail already in plain words.
    pub fn plain(stage: &str, detail: impl Into<String>) -> Self {
        OpFailure {
            stage: stage.to_string(),
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for OpFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.stage, self.detail)
    }
}

impl std::error::Error for OpFailure {}

/// Where a workspace stands against its repository.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RepoState {
    /// The origin address, exactly as git reports it.
    pub remote_url: String,
    /// The checked-out branch.
    pub branch: String,
    /// The head commit sha, or empty when the branch has
    /// no commits yet.
    pub head: String,
    /// Every change git reports, private paths removed.
    pub changes: Vec<GitChange>,
}

/// The checked-out branch compared with its base on the
/// remote, read from git without changing refs (the fetch
/// lands in FETCH_HEAD only). Ported from the original's
/// PullRequestBranch.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PullRequestBranch {
    /// The `owner/repo` path.
    pub repository: String,
    /// The checked-out branch.
    pub branch: String,
    /// The head commit sha.
    pub head: String,
    /// The base branch name.
    pub base: String,
    /// The base branch's head sha on the remote.
    pub base_head: String,
    /// The branch's commit on the remote, or None when it
    /// was never pushed.
    pub remote_head: Option<String>,
    /// Commits the branch is ahead of the base.
    pub ahead: u32,
    /// Commits the branch is behind the base.
    pub behind: u32,
    /// The ahead commits' subject lines, capped.
    pub commits: Vec<String>,
    /// The files the comparison touches, capped.
    pub files: Vec<PrFile>,
    /// How many uncommitted changes the workspace holds.
    pub uncommitted: usize,
}

impl PullRequestBranch {
    /// True when the remote copy of the branch is exactly
    /// the local head.
    pub fn pushed(&self) -> bool {
        self.remote_head.as_deref() == Some(self.head.as_str())
    }

    /// Total lines added across the compared files.
    pub fn additions(&self) -> i64 {
        self.files.iter().map(|f| f.additions.unwrap_or(0)).sum()
    }

    /// Total lines deleted across the compared files.
    pub fn deletions(&self) -> i64 {
        self.files.iter().map(|f| f.deletions.unwrap_or(0)).sum()
    }
}

/// The commit identity for one publish commit. Both fields
/// empty means the repository's own git configuration
/// decides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitIdentity {
    /// Author and committer name.
    pub name: String,
    /// Author and committer email.
    pub email: String,
}

impl CommitIdentity {
    /// The `-c` config pairs that carry this identity for
    /// one git call, or an empty list when either half is
    /// unset (a half identity is never applied).
    pub fn config_pairs(&self) -> Vec<String> {
        if self.name.is_empty() || self.email.is_empty() {
            Vec::new()
        } else {
            vec![
                format!("user.name={}", self.name),
                format!("user.email={}", self.email),
            ]
        }
    }
}

/// A git runner bound to one workspace folder and one
/// output cap.
pub struct RepoClient<'a> {
    runner: &'a dyn GitRunner,
    dir: PathBuf,
    output_max_bytes: usize,
    max_pr_commits: u32,
    max_pr_files: usize,
}

impl<'a> RepoClient<'a> {
    /// Bind `runner` to the workspace at `dir`.
    pub fn new(
        runner: &'a dyn GitRunner,
        dir: PathBuf,
        output_max_bytes: usize,
        max_pr_commits: u32,
        max_pr_files: u32,
    ) -> Self {
        RepoClient {
            runner,
            dir,
            output_max_bytes,
            max_pr_commits,
            max_pr_files: max_pr_files as usize,
        }
    }

    /// The workspace folder this client is bound to.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn run(&self, args: &[&str]) -> GitOutput {
        let owned: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        self.runner.run(&self.dir, &owned)
    }

    fn run_with(&self, runner: &dyn GitRunner, args: &[&str]) -> Result<GitOutput, OpFailure> {
        let owned: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let out = runner.run(&self.dir, &owned);
        // Never commit using an incomplete file list.
        if out.out.len() >= self.output_max_bytes || out.err.len() >= self.output_max_bytes {
            return Err(OpFailure::plain(
                "Git",
                "Git output is too large. Reduce the changes and refresh before publishing.",
            ));
        }
        Ok(out)
    }

    /// Run one command that must succeed, returning its
    /// stdout with trailing newlines trimmed, or the staged
    /// failure.
    fn command(&self, stage: &str, args: &[&str]) -> Result<String, OpFailure> {
        let out = self.run_with(self.runner, args)?;
        if out.code != 0 {
            return Err(OpFailure::from_git(
                stage,
                out.code,
                &format!("{}\n{}", out.err, out.out),
            ));
        }
        Ok(out.out.trim_end_matches(['\n', '\r']).to_string())
    }

    /// Like `command`, but through a runner carrying extra
    /// config (the commit identity rides this way).
    fn command_with(
        &self,
        stage: &str,
        runner: &dyn GitRunner,
        args: &[&str],
    ) -> Result<String, OpFailure> {
        let out = self.run_with(runner, args)?;
        if out.code != 0 {
            return Err(OpFailure::from_git(
                stage,
                out.code,
                &format!("{}\n{}", out.err, out.out),
            ));
        }
        Ok(out.out.trim_end_matches(['\n', '\r']).to_string())
    }

    /// Inspect the workspace: origin, branch, head, and
    /// every change. The original's guards ride along: the
    /// workspace must be the repository root, origin must
    /// name a GitHub repository, a push-url override must
    /// match origin, the checkout must be on a branch, and
    /// merge conflicts refuse.
    pub fn inspect(&self) -> Result<RepoState, OpFailure> {
        // A parent repository must not accidentally be
        // published from a nested workspace.
        let prefix = self.command("Repository", &["rev-parse", "--show-prefix"])?;
        if !prefix.is_empty() {
            return Err(OpFailure::plain(
                "Repository",
                "Open the repository root workspace before committing or pushing.",
            ));
        }
        let origin = self.run(&["config", "--get", "remote.origin.url"]);
        if origin.code == 1 {
            return Err(OpFailure::plain(
                "Repository",
                "This workspace has no GitHub origin. Connect it to an existing GitHub repository below.",
            ));
        }
        if origin.code != 0 {
            return Err(OpFailure::from_git(
                "Repository",
                origin.code,
                &format!("{}{}", origin.err, origin.out),
            ));
        }
        let remote_url = origin.out.trim_end_matches(['\n', '\r']).to_string();
        url::repository_path_from_remote(&remote_url).map_err(|_| {
            OpFailure::plain(
                "Repository",
                "Origin must use the GitHub HTTPS address. Connect the HTTPS repository before using this account.",
            )
        })?;
        let push_url = self.run(&["config", "--get-all", "remote.origin.pushurl"]);
        if !(push_url.code == 1 || (push_url.code == 0 && push_url.out.trim() == remote_url)) {
            return Err(OpFailure::plain(
                "Repository",
                "Origin has a different push address. Remove that override before using these controls.",
            ));
        }
        let branch_result = self.run(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
        if branch_result.code == 1 {
            return Err(OpFailure::plain(
                "Branch",
                "This repository is in a detached state. Check out a branch before publishing.",
            ));
        }
        if branch_result.code != 0 {
            return Err(OpFailure::from_git(
                "Branch",
                branch_result.code,
                &branch_result.err,
            ));
        }
        let branch = branch_result.out.trim_end_matches(['\n', '\r']).to_string();
        self.command("Branch", &["check-ref-format", "--branch", &branch])?;
        let head = self.run(&["rev-parse", "--verify", "HEAD"]);
        let state_out = self.command(
            "Files",
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        )?;
        let changes =
            parse_git_changes(&state_out).map_err(|detail| OpFailure::plain("Files", detail))?;
        const CONFLICTS: [&str; 7] = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"];
        if changes
            .iter()
            .any(|c| CONFLICTS.contains(&c.status.as_str()))
        {
            return Err(OpFailure::plain(
                "Files",
                "Resolve merge conflicts before committing or pushing.",
            ));
        }
        Ok(RepoState {
            remote_url,
            branch,
            head: if head.code == 0 {
                head.out.trim().to_string()
            } else {
                String::new()
            },
            changes,
        })
    }

    /// Connect the workspace to a repository: initialize a
    /// repository when there is none, then add origin or
    /// point it at the target. A workspace already pointing
    /// at a different repository refuses; the original
    /// sends that case to a fresh import instead. The
    /// origin written is the clone address under the
    /// configured clone base, which with the shipped base
    /// is the canonical GitHub address, the original's
    /// exact behavior.
    pub fn connect(&self, input: &str, clone_base: &str) -> Result<(), OpFailure> {
        let target = url::clone_url(input, clone_base)
            .map_err(|detail| OpFailure::plain("Connect repository", detail))?;
        let target_path = url::repository_path_from_remote(&target)
            .map_err(|detail| OpFailure::plain("Connect repository", detail))?;
        let existing = self.run(&["rev-parse", "--show-prefix"]);
        if existing.code != 0 {
            self.command("Create repository", &["init"])?;
        } else if !existing.out.trim().is_empty() {
            return Err(OpFailure::plain(
                "Connect repository",
                "Open the repository root workspace first.",
            ));
        }
        let origin = self.run(&["config", "--get", "remote.origin.url"]);
        if origin.code == 0 {
            let current = origin.out.trim().to_string();
            let same = url::repository_path_from_remote(&current)
                .map(|path| path == target_path)
                .unwrap_or(false);
            if !same {
                return Err(OpFailure::plain(
                    "Connect repository",
                    "This workspace already points to another repository. Import the target repository into its own workspace.",
                ));
            }
            self.command(
                "Connect repository",
                &["remote", "set-url", "origin", &target],
            )?;
        } else {
            self.command("Connect repository", &["remote", "add", "origin", &target])?;
        }
        Ok(())
    }

    /// Publish: optionally commit the picked changes, then
    /// push the head to the branch on origin and verify
    /// the remote head. The state is re-inspected first and
    /// must match `expected` exactly, so what was reviewed
    /// is what ships. Ported from the original's publish.
    pub fn publish(
        &self,
        expected: &RepoState,
        selected: &std::collections::BTreeSet<String>,
        message: &str,
        commit: bool,
        commit_runner: &dyn GitRunner,
    ) -> Result<String, OpFailure> {
        let current = self.inspect()?;
        if current.branch != expected.branch
            || current.remote_url != expected.remote_url
            || current.head != expected.head
        {
            return Err(OpFailure::plain(
                "Publish",
                "The repository or branch changed. Refresh and review before publishing.",
            ));
        }
        if commit {
            if message.trim().is_empty() {
                return Err(OpFailure::plain("Commit", "Enter a commit message."));
            }
            let changes: Vec<&GitChange> = current
                .changes
                .iter()
                .filter(|change| selected.contains(&change.path))
                .collect();
            if changes.is_empty() || changes.len() != selected.len() {
                return Err(OpFailure::plain(
                    "Commit",
                    "The selected files changed. Refresh and review them.",
                ));
            }
            let mut paths: Vec<String> = Vec::new();
            for change in &changes {
                if !paths.contains(&change.path) {
                    paths.push(change.path.clone());
                }
                if change.status.contains('R') {
                    if let Some(original) = &change.original_path {
                        if !paths.contains(original) {
                            paths.push(original.clone());
                        }
                    }
                }
            }
            if paths.iter().any(|path| {
                path.split('/')
                    .any(|part| part == ".harness" || part == ".git")
            }) {
                return Err(OpFailure::plain(
                    "Commit",
                    "App history cannot be committed.",
                ));
            }
            // --only keeps unrelated staged changes out of
            // this commit and leaves them staged. A staged
            // rename or deletion has already removed the old
            // path from the index; only paths with worktree
            // changes need staging again.
            let stage_paths: Vec<&str> = changes
                .iter()
                .filter(|change| {
                    change.status == "??" || change.status.chars().nth(1).is_some_and(|c| c != ' ')
                })
                .map(|change| change.path.as_str())
                .collect();
            if !stage_paths.is_empty() {
                let mut args: Vec<&str> = vec!["add", "--"];
                args.extend(stage_paths.iter().copied());
                self.command("Stage files", &args)?;
            }
            let mut args: Vec<String> = vec![
                "commit".to_string(),
                "--only".to_string(),
                "-m".to_string(),
                message.trim().to_string(),
                "--".to_string(),
            ];
            args.extend(paths.iter().cloned());
            let arg_refs: Vec<&str> = args.iter().map(|arg| arg.as_str()).collect();
            self.command_with("Commit", commit_runner, &arg_refs)?;
        }
        let head = self
            .command("Commit", &["rev-parse", "--verify", "HEAD"])?
            .trim()
            .to_string();
        // Push the reviewed commit to an explicit branch;
        // do not depend on guessed upstream settings.
        let push_ref = format!("{head}:refs/heads/{}", current.branch);
        self.command("Push", &["push", "--porcelain", "origin", &push_ref])?;
        let remote_line = self.command(
            "Verify push",
            &[
                "ls-remote",
                "--exit-code",
                "origin",
                &format!("refs/heads/{}", current.branch),
            ],
        )?;
        let remote_head = remote_line
            .split('\t')
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        if remote_head != head {
            return Err(OpFailure::plain(
                "Verify push",
                "The push could not be verified. Your local commit is kept. Refresh the repository before retrying.",
            ));
        }
        let name = url::repository_path_from_remote(&current.remote_url)
            .unwrap_or_else(|_| current.remote_url.clone());
        Ok(format!(
            "Published {} to {} \u{b7} {}.",
            &head[..head.len().min(12)],
            name,
            current.branch
        ))
    }

    /// The `owner/repo` path origin names, for pull
    /// request calls.
    pub fn origin_repository(&self) -> Result<String, OpFailure> {
        let origin = self.run(&["config", "--get", "remote.origin.url"]);
        if origin.code == 1 {
            return Err(OpFailure::plain(
                "Repository",
                "This workspace has no GitHub origin. Connect it to a GitHub repository in Commit & push.",
            ));
        }
        if origin.code != 0 {
            return Err(OpFailure::from_git(
                "Repository",
                origin.code,
                &format!("{}{}", origin.err, origin.out),
            ));
        }
        url::repository_path_from_remote(origin.out.trim()).map_err(|_| {
            OpFailure::plain(
                "Repository",
                "Origin is not a GitHub repository, so a pull request cannot be opened.",
            )
        })
    }

    /// The read-only comparison of the checked-out branch
    /// against `base` on the remote, ported from the
    /// original. Fetches the base into FETCH_HEAD only, so
    /// no local branch or remote-tracking ref changes.
    pub fn pull_request_branch(
        &self,
        repository: &str,
        base: &str,
    ) -> Result<PullRequestBranch, OpFailure> {
        let branch_result = self.run(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
        if branch_result.code == 1 {
            return Err(OpFailure::plain(
                "Branch",
                "This repository is in a detached state. Check out a branch before opening a pull request.",
            ));
        }
        if branch_result.code != 0 {
            return Err(OpFailure::from_git(
                "Branch",
                branch_result.code,
                &branch_result.err,
            ));
        }
        let branch = branch_result.out.trim().to_string();
        self.command("Branch", &["check-ref-format", "--branch", &branch])?;
        self.command("Branch", &["check-ref-format", "--branch", base])?;
        let head = self.run(&["rev-parse", "--verify", "HEAD"]);
        if head.code != 0 {
            return Err(OpFailure::plain(
                "Branch",
                "This branch has no commits yet. Commit your changes first.",
            ));
        }
        let head_sha = head.out.trim().to_string();
        if branch == base {
            return Err(OpFailure::plain(
                "Branch",
                format!(
                    "You're on {base}, the pull request's base branch. Create a feature branch, commit and push it, then open the pull request."
                ),
            ));
        }
        let fetch_ref = format!("refs/heads/{base}");
        self.command(
            "Fetch base",
            &["fetch", "--quiet", "--no-tags", "origin", &fetch_ref],
        )?;
        let base_sha = self
            .command("Fetch base", &["rev-parse", "--verify", "FETCH_HEAD"])?
            .trim()
            .to_string();
        let remote = self.run(&[
            "ls-remote",
            "--exit-code",
            "origin",
            &format!("refs/heads/{branch}"),
        ]);
        let remote_head = match remote.code {
            0 => {
                let value = remote
                    .out
                    .split('\t')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if value.is_empty() {
                    None
                } else {
                    Some(value)
                }
            }
            2 => None,
            _ => {
                return Err(OpFailure::from_git(
                    "Remote branch",
                    remote.code,
                    &format!("{}{}", remote.err, remote.out),
                ))
            }
        };
        let range = format!("{base_sha}..{head_sha}");
        let ahead: u32 = self
            .command("Compare", &["rev-list", "--count", &range])?
            .trim()
            .parse()
            .unwrap_or(0);
        let behind_range = format!("{head_sha}..{base_sha}");
        let behind: u32 = self
            .command("Compare", &["rev-list", "--count", &behind_range])?
            .trim()
            .parse()
            .unwrap_or(0);
        let commits_out = self.command(
            "Compare",
            &[
                "log",
                "--no-merges",
                "--format=%s",
                "-n",
                &self.max_pr_commits.to_string(),
                &range,
            ],
        )?;
        let commits: Vec<String> = commits_out
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect();
        let diff_range = format!("{base_sha}...{head_sha}");
        let numstat = self.command("Compare", &["diff", "--numstat", "-z", &diff_range])?;
        let files = parse_numstat(&numstat, self.max_pr_files);
        let status_out = self.command(
            "Files",
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        )?;
        let uncommitted = parse_git_changes(&status_out)
            .map(|changes| changes.len())
            .unwrap_or(0);
        Ok(PullRequestBranch {
            repository: repository.to_string(),
            branch,
            head: head_sha,
            base: base.to_string(),
            base_head: base_sha,
            remote_head,
            ahead,
            behind,
            commits,
            files,
            uncommitted,
        })
    }
}

/// Hide GitHub-shaped secrets in text that is about to be
/// shown, ported from the original's redactGitHubSecrets:
/// credential-bearing GitHub URLs lose their credential,
/// and token-shaped runs are replaced.
pub fn redact_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // https://<credential>@github.com/ loses the
        // credential segment.
        if text[i..].starts_with("https://") {
            if let Some(at_rel) = text[i + 8..].find('@') {
                let after_at = &text[i + 8 + at_rel + 1..];
                if after_at.starts_with("github.com/") {
                    out.push_str("https://github.com/");
                    i += 8 + at_rel + 1 + "github.com/".len();
                    continue;
                }
            }
        }
        // Token-shaped runs: gh[pousr]_... and
        // github_pat_... are replaced whole.
        let rest = &text[i..];
        let token_len = if rest.starts_with("github_pat_") {
            Some(
                11 + rest[11..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .count(),
            )
        } else if rest.len() > 5
            && rest.starts_with("gh")
            && matches!(rest.as_bytes()[2], b'p' | b'o' | b'u' | b's' | b'r')
            && rest.as_bytes()[3] == b'_'
        {
            Some(
                4 + rest[4..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .count(),
            )
        } else {
            None
        };
        if let Some(len) = token_len {
            if len > 4 {
                out.push_str("[hidden]");
                i += len;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Map a failed git call to the original's plain hint plus
/// the redacted tail of its output.
pub fn failure_hint(code: i32, output: &str) -> String {
    let redacted = redact_secrets(output);
    let detail_full = redacted.trim();
    let detail: String = {
        let chars: Vec<char> = detail_full.chars().collect();
        let start = chars.len().saturating_sub(2500);
        chars[start..].iter().collect()
    };
    let lower = detail.to_lowercase();
    let hint = if code == 127 || lower.contains("git: not found") {
        "Install the Linux environment in Terminal & device settings."
    } else if (lower.contains("cannot exec") && lower.contains("permission denied"))
        || lower.contains("could not spawn")
    {
        "Git could not start a required helper. Open Terminal & device settings, check missing packages and update the Linux environment, then retry. Your local commit is kept."
    } else if lower.contains("not a git repository") {
        "Import a GitHub repository, or connect this workspace to an existing GitHub repository."
    } else if lower.contains("non-fast-forward")
        || lower.contains("fetch first")
        || (lower.contains("rejected") && lower.contains("behind"))
    {
        "GitHub has newer commits. Pull and resolve any conflicts before retrying; your local commit is kept."
    } else if lower.contains("protected branch")
        || lower.contains("gh006")
        || lower.contains("gh013")
    {
        "The branch rules rejected this push. Use a permitted branch and open a pull request."
    } else if lower.contains("workflow")
        && (lower.contains("scope") || lower.contains("permission"))
    {
        "Updating GitHub Actions requires workflow access. Reconnect with workflow permission and retry the push."
    } else if lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("bad credentials")
    {
        "Reconnect GitHub. The token may be expired, revoked or unavailable to this workspace."
    } else if lower.contains("403")
        || lower.contains("permission")
        || lower.contains("repository not found")
    {
        "Check that this account has write access and the token includes this repository. Fine-grained PATs need Contents: read and write; your organization may require approval or SSO authorization."
    } else if lower.contains("unable to access")
        || lower.contains("resolve host")
        || lower.contains("timed out")
    {
        "Check your connection. The local commit is kept; use Push existing commits to retry."
    } else if lower.contains("unable to auto-detect email")
        || lower.contains("please tell me who you are")
    {
        "Configure your Git commit name and email in the repository."
    } else {
        "Review Git's details below, fix the reported problem and retry. Local commits are kept."
    };
    format!("{hint}\n\n{detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_redacted() {
        let text = "fatal: https://ghp_abc123XYZ@github.com/o/r.git failed, token github_pat_11ABCDEFG done";
        let out = redact_secrets(text);
        assert!(!out.contains("ghp_abc123XYZ"), "{out}");
        assert!(!out.contains("github_pat_11ABCDEFG"), "{out}");
        assert!(out.contains("https://github.com/o/r.git"), "{out}");
    }

    #[test]
    fn missing_git_gets_the_install_hint() {
        let hint = failure_hint(127, "git: not found");
        assert!(hint.starts_with("Install the Linux environment"), "{hint}");
    }

    #[test]
    fn identity_failure_gets_the_identity_hint() {
        let hint = failure_hint(128, "unable to auto-detect email address");
        assert!(
            hint.contains("Configure your Git commit name and email"),
            "{hint}"
        );
    }
}
