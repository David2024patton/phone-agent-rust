//! Host proof: the whole git family against the real
//! git binary on this machine, through the production
//! process runner. This is the seam proof the emulator
//! cannot give today (no git binary runs under the app
//! there, NG28 and NG29); it proves the command
//! builders, the result shaping, and the identity flow
//! end to end wherever git does run.

use std::path::PathBuf;

use pa_tools_git::{run_tool, GitConfig};
use serde_json::json;

fn temp_repo() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "pa-tools-git-real-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn config(root: &std::path::Path) -> GitConfig {
    let mut config = GitConfig {
        root: root.to_path_buf(),
        shell_path: "/bin/sh".to_owned(),
        ..GitConfig::default()
    };
    // Every tool on for the host proof, world acting
    // included (the approvals ladder gates these in the
    // app; the crate level toggle is what is proven here).
    for spec in pa_tools_git::TOOL_SPECS {
        config.enabled.insert(spec.name.to_owned(), true);
    }
    config
}

#[test]
fn full_family_against_real_git() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        // No git on this host: the seam proof cannot run.
        // The unit tests still pin every command shape.
        return;
    }
    let root = temp_repo();
    let config = config(&root);
    let init = std::process::Command::new("git")
        .arg("init")
        .arg(&root)
        .output()
        .unwrap();
    assert!(init.status.success());
    // A fresh repo with no commits: status runs, log
    // reads its plain empty sentence.
    let status = run_tool("git_status", &json!({}), &config);
    assert!(!status.is_error, "{}", status.text);
    let log = run_tool("git_log", &json!({}), &config);
    assert!(!log.is_error, "{}", log.text);
    // Write a file and commit it. The host git may or may
    // not carry an identity; either way the commit must
    // land (the tool configures the named identity when
    // git reports none).
    std::fs::write(root.join("a.txt"), "hello\n").unwrap();
    std::fs::create_dir_all(root.join(".harness")).unwrap();
    std::fs::write(root.join(".harness/scratch.txt"), "runtime\n").unwrap();
    let commit = run_tool("git_commit", &json!({"message": "first commit"}), &config);
    assert!(!commit.is_error, "{}", commit.text);
    // The runtime artifact must not be in the commit.
    let log = run_tool("git_log", &json!({"limit": 5}), &config);
    assert!(log.text.contains("first commit"), "{}", log.text);
    let show = run_tool("git_show", &json!({}), &config);
    assert!(!show.is_error, "{}", show.text);
    assert!(show.text.contains("a.txt"), "{}", show.text);
    assert!(!show.text.contains("scratch.txt"), "{}", show.text);
    // Branch manage and checkout.
    let made = run_tool(
        "git_branch_manage",
        &json!({"action": "create", "name": "feat"}),
        &config,
    );
    assert!(!made.is_error, "{}", made.text);
    let branches = run_tool("git_branch", &json!({}), &config);
    assert!(branches.text.contains("feat"), "{}", branches.text);
    let switched = run_tool("git_checkout", &json!({"branch": "feat"}), &config);
    assert!(!switched.is_error, "{}", switched.text);
    // Diff of an unstaged change.
    std::fs::write(root.join("a.txt"), "hello\nworld\n").unwrap();
    let diff = run_tool("git_diff", &json!({}), &config);
    assert!(!diff.is_error, "{}", diff.text);
    assert!(diff.text.contains("world"), "{}", diff.text);
    // Restore it through checkout paths.
    let restored = run_tool("git_checkout", &json!({"paths": ["a.txt"]}), &config);
    assert!(!restored.is_error, "{}", restored.text);
    let diff = run_tool("git_diff", &json!({}), &config);
    assert!(!diff.text.contains("world"), "{}", diff.text);
    let _ = std::fs::remove_dir_all(&root);
}
