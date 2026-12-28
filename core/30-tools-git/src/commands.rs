//! The git command builders: the original's GitTools.kt
//! command shapes, ported one for one.
//!
//! Every git invocation runs with the base args below.
//! Repos can be owned by a different uid than whoever
//! executes git, which otherwise trips "detected dubious
//! ownership in repository" on the very first command.
//! gc.auto=0 and maintenance.auto=false stop git from
//! spawning its detached auto-maintenance subprocess
//! after commits: the sandbox cannot exec it, and the
//! resulting "fatal: cannot exec 'maintenance'" noise
//! made successful commits look failed in the original's
//! on-device QA.

use crate::quote::shell_quote;

/// The base args every git step carries.
pub const GIT_BASE_ARGS: &str = "-c 'safe.directory=*' -c gc.auto=0 -c maintenance.auto=false";

/// The runtime artifacts folder name that must never be
/// swept into a commit, matched at any depth (the
/// original's HARNESS_DIR; the workspace is not always
/// the repository root, so a root anchored pattern kept
/// leaking runtime files into commits).
pub const HARNESS_DIR: &str = ".harness";

const HARNESS_DIR_GLOB: &str = ":(glob)**/.harness";
const HARNESS_TREE_GLOB: &str = ":(glob)**/.harness/**";
const HARNESS_DIR_EXCLUDE: &str = ":(exclude,glob)**/.harness";
const HARNESS_TREE_EXCLUDE: &str = ":(exclude,glob)**/.harness/**";

/// Build a shell command where every git step carries
/// the base args. Multi-step commands need the flags on
/// each segment, not just the first.
pub fn git_cmd(steps: &[&str]) -> String {
    steps
        .iter()
        .map(|step| format!("git {GIT_BASE_ARGS} {}", step.trim()))
        .collect::<Vec<String>>()
        .join(" && ")
}

/// The diff command: repository context first (outside a
/// repo, plain git diff can enter no-index mode and load
/// a different config path), then the stat and the diff.
pub fn git_diff_cmd(path: Option<&str>, staged: bool) -> String {
    let flags = if staged { " --staged" } else { "" };
    let path_part = match path {
        Some(path) if !path.trim().is_empty() => format!(" -- {}", shell_quote(path)),
        _ => String::new(),
    };
    git_cmd(&[
        "rev-parse --git-dir >/dev/null",
        &format!("diff{flags} --stat"),
        &format!("diff{flags}{path_part}"),
    ])
}

/// The commit command: the .harness exclusions on the
/// add, with the tracked-artifact sweep before and after
/// (belt and braces, the original's self-heal shape).
pub fn git_commit_cmd(message: &str) -> String {
    let sweep = format!(
        "rm -r --cached --ignore-unmatch {} {}",
        shell_quote(HARNESS_DIR_GLOB),
        shell_quote(HARNESS_TREE_GLOB)
    );
    git_cmd(&[
        &sweep,
        &format!(
            "add -A -- {} {}",
            shell_quote(HARNESS_DIR_EXCLUDE),
            shell_quote(HARNESS_TREE_EXCLUDE)
        ),
        &sweep,
        &format!("commit -m {}", shell_quote(message)),
    ])
}

/// The log command: limit clamped to 1..=max_limit by
/// the caller, short date format the original used.
pub fn git_log_cmd(limit: u32, path: Option<&str>, stat: bool) -> String {
    let mut step = format!("log -n {limit} --date=short --pretty=format:'%h %ad %an  %s'");
    if stat {
        step.push_str(" --stat");
    }
    if let Some(path) = path {
        if !path.trim().is_empty() {
            step.push_str(&format!(" -- {}", shell_quote(path)));
        }
    }
    git_cmd(&[&step])
}

/// The show command: stats always, patch unless no_patch.
pub fn git_show_cmd(hash: &str, no_patch: bool) -> String {
    let step = format!(
        "show --stat{} {}",
        if no_patch { " -s" } else { " --patch" },
        shell_quote(hash.trim())
    );
    git_cmd(&[&step])
}

/// The checkout command. Err is the plain refusal text
/// when neither a branch nor paths were given.
pub fn git_checkout_cmd(
    branch: Option<&str>,
    create: bool,
    paths: &[String],
) -> Result<String, String> {
    let clean: Vec<&str> = paths
        .iter()
        .map(|path| path.trim())
        .filter(|path| !path.is_empty())
        .collect();
    let branch = branch.map(str::trim).unwrap_or("");
    if branch.is_empty() && clean.is_empty() {
        return Err("checkout needs a branch, paths, or both".to_owned());
    }
    let mut step = "checkout".to_owned();
    if !branch.is_empty() {
        if create {
            step.push_str(" -b");
        }
        step.push_str(&format!(" {}", shell_quote(branch)));
    } else {
        step.push_str(" --");
    }
    if !clean.is_empty() {
        if !branch.is_empty() {
            step.push_str(" --");
        }
        for path in clean {
            step.push_str(&format!(" {}", shell_quote(path)));
        }
    }
    Ok(git_cmd(&[&step]))
}

/// The push command: remote defaults to origin, branch
/// defaults to HEAD (the caller resolves the real branch
/// first so the upstream check targets it).
pub fn git_push_cmd(remote: Option<&str>, branch: Option<&str>, set_upstream: bool) -> String {
    let remote = remote
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("origin");
    let mut step = "push".to_owned();
    if set_upstream {
        step.push_str(" -u");
    }
    step.push_str(&format!(" {}", shell_quote(remote)));
    match branch.map(str::trim).filter(|b| !b.is_empty()) {
        Some(branch) => step.push_str(&format!(" {}", shell_quote(branch))),
        None => step.push_str(" HEAD"),
    }
    git_cmd(&[&step])
}

/// The current branch name command.
pub fn git_head_branch_cmd() -> String {
    git_cmd(&["rev-parse --abbrev-ref HEAD"])
}

/// The upstream check command: reads branch.<branch>.merge,
/// the ref git_pull merges from. Mere existence of @{u}
/// is not enough (the original's on-device QA finding:
/// a branch cut from origin/main records merge=main, and
/// the next ff-only pull then aborts).
pub fn git_upstream_check_cmd(branch: &str) -> String {
    git_cmd(&[&format!(
        "config --get {}",
        shell_quote(&format!("branch.{branch}.merge"))
    )])
}

/// The pull command. Err is the plain refusal text for
/// an unknown mode.
pub fn git_pull_cmd(remote: Option<&str>, mode: Option<&str>) -> Result<String, String> {
    let remote = remote
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("origin");
    let remote = shell_quote(remote);
    let step = match mode.map(|m| m.trim().to_lowercase()).as_deref() {
        None | Some("") | Some("ff-only") => format!("pull --ff-only {remote}"),
        Some("merge") => format!("pull {remote}"),
        Some("rebase") => format!("pull --rebase {remote}"),
        Some(other) => {
            return Err(format!(
                "Unknown pull mode '{other}' (use ff-only, merge or rebase)"
            ))
        }
    };
    Ok(git_cmd(&[&step]))
}

/// True when the output carries the dubious ownership
/// wording.
pub fn is_dubious_ownership(output: &str) -> bool {
    output.to_lowercase().contains("dubious ownership")
}

/// True when the output says the index is locked by
/// another git process.
pub fn is_index_locked(output: &str) -> bool {
    let lower = output.to_lowercase();
    lower.contains("index.lock") || lower.contains("another git process seems to be running")
}

/// True when the output says git has no identity to
/// commit with.
pub fn is_identity_unknown(output: &str) -> bool {
    let lower = output.to_lowercase();
    lower.contains("author identity unknown")
        || lower.contains("tell me who you are")
        || lower.contains("empty ident name")
        || lower.contains("please tell me who you are")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_carries_the_base_args() {
        let cmd = git_cmd(&["status --short --branch"]);
        assert_eq!(
            cmd,
            "git -c 'safe.directory=*' -c gc.auto=0 -c maintenance.auto=false status --short --branch"
        );
        let two = git_cmd(&["config user.name 'X'", "config user.email 'x@y'"]);
        assert_eq!(two.matches("safe.directory").count(), 2);
        assert!(two.contains(" && "));
    }

    #[test]
    fn diff_establishes_repo_context_first() {
        let cmd = git_diff_cmd(Some("src/a.rs"), true);
        assert!(cmd.starts_with(
            "git -c 'safe.directory=*' -c gc.auto=0 -c maintenance.auto=false rev-parse --git-dir >/dev/null && "
        ));
        assert!(cmd.contains("diff --staged --stat"));
        assert!(cmd.contains("diff --staged -- 'src/a.rs'"));
        let plain = git_diff_cmd(None, false);
        assert!(plain.contains("diff --stat"));
        assert!(!plain.contains("--staged"));
    }

    #[test]
    fn commit_excludes_harness_at_any_depth() {
        let cmd = git_commit_cmd("fix: thing");
        assert!(cmd.contains("':(exclude,glob)**/.harness'"));
        assert!(cmd.contains("':(exclude,glob)**/.harness/**'"));
        assert!(cmd.contains("commit -m 'fix: thing'"));
        assert_eq!(cmd.matches("rm -r --cached").count(), 2);
    }

    #[test]
    fn log_and_show_shapes() {
        let cmd = git_log_cmd(20, None, false);
        assert!(cmd.contains("log -n 20 --date=short --pretty=format:'%h %ad %an  %s'"));
        let stat = git_log_cmd(5, Some("a.rs"), true);
        assert!(stat.contains(" --stat -- 'a.rs'"));
        assert!(git_show_cmd("HEAD", false).contains("show --stat --patch 'HEAD'"));
        assert!(git_show_cmd("abc123", true).contains("show --stat -s 'abc123'"));
    }

    #[test]
    fn checkout_shapes_and_refusal() {
        assert_eq!(
            git_checkout_cmd(None, false, &[]).unwrap_err(),
            "checkout needs a branch, paths, or both"
        );
        let create = git_checkout_cmd(Some("feat"), true, &[]).unwrap();
        assert!(create.contains("checkout -b 'feat'"));
        let restore = git_checkout_cmd(None, false, &["a.rs".to_owned()]).unwrap();
        assert!(restore.contains("checkout -- 'a.rs'"));
        let both = git_checkout_cmd(Some("main"), false, &["a.rs".to_owned()]).unwrap();
        assert!(both.contains("checkout 'main' -- 'a.rs'"));
    }

    #[test]
    fn push_pull_and_upstream_shapes() {
        assert!(git_push_cmd(None, None, false).contains("push 'origin' HEAD"));
        assert!(git_push_cmd(Some("up"), Some("feat"), true).contains("push -u 'up' 'feat'"));
        assert!(git_head_branch_cmd().contains("rev-parse --abbrev-ref HEAD"));
        assert!(git_upstream_check_cmd("feat").contains("config --get 'branch.feat.merge'"));
        assert!(git_pull_cmd(None, None)
            .unwrap()
            .contains("pull --ff-only 'origin'"));
        assert!(git_pull_cmd(None, Some("rebase"))
            .unwrap()
            .contains("pull --rebase 'origin'"));
        assert!(git_pull_cmd(None, Some("sideways")).is_err());
    }

    #[test]
    fn output_classifiers() {
        assert!(is_dubious_ownership("detected Dubious Ownership in repo"));
        assert!(is_index_locked(
            "fatal: Unable to create index.lock: File exists"
        ));
        assert!(is_identity_unknown(
            "Author identity unknown\nPlease tell me who you are"
        ));
        assert!(!is_identity_unknown("all good"));
    }
}
