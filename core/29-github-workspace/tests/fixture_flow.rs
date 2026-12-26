//! End-to-end proof of the NG28 flow against a local
//! fixture: a bare repository on disk stands in for the
//! remote, the real git program runs every command, and a
//! fake `Http` stands in for the GitHub API. No network,
//! no real repository, no real token.
//!
//! The test is skipped (with a printed note) when no git
//! program is available on the machine running it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use pa_connector_github::Http;
use pa_connector_github::{OPEN_STAGE, PUSH_STAGE};
use pa_github_workspace::flow::{
    approval_record, open_pull_request, prepare_publish, prepare_pull_request, publish,
    PublishFlow, OPEN_PR_TOOL, PUBLISH_TOOL,
};
use pa_github_workspace::{GhWorkspaceConfig, ProcessGitRunner, RepoClient};
use serde_json::{json, Value};

fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn unique_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pa-gw-fixture-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// A fake GitHub API: the repository reads succeed with
/// push permission, and the pull request create is
/// captured and answered with a fixture pull request.
struct FakeApi {
    posted: Mutex<Vec<Value>>,
}

impl Http for FakeApi {
    fn get(&self, url: &str, _bearer: Option<&str>) -> Result<String, String> {
        if url.contains("/pulls?") {
            return Ok("[]".to_string());
        }
        if url.contains("/branches") {
            return Ok("[{\"name\":\"main\"},{\"name\":\"feature-x\"}]".to_string());
        }
        if url.contains("/repos/") {
            return Ok(
                "{\"default_branch\":\"main\",\"archived\":false,\"permissions\":{\"push\":true}}"
                    .to_string(),
            );
        }
        Err(format!("unexpected GET {url}"))
    }

    fn post_form(&self, _url: &str, _fields: &[(String, String)]) -> Result<String, String> {
        Err("form posts are not used by this flow".to_string())
    }

    fn post_json(&self, _url: &str, _bearer: Option<&str>, body: &Value) -> Result<String, String> {
        self.posted.lock().unwrap().push(body.clone());
        Ok(json!({
            "number": 3,
            "html_url": "https://github.com/fixture-owner/fixture-repo/pull/3",
            "title": body.get("title").cloned().unwrap_or(json!("")),
            "draft": body.get("draft").cloned().unwrap_or(json!(false)),
            "base": {"ref": body.get("base").cloned().unwrap_or(json!(""))},
            "head": {"ref": body.get("head").cloned().unwrap_or(json!(""))}
        })
        .to_string())
    }
}

#[test]
fn import_connect_publish_and_pull_request_against_a_fixture() {
    if !git_available() {
        eprintln!("skipping fixture flow test: no git program on this machine");
        return;
    }
    // The fixture remote: fixture-owner/fixture-repo.git,
    // seeded with one commit on main through a seed clone.
    let root = unique_dir("flow");
    let remotes = root.join("remotes");
    let bare = remotes.join("fixture-owner").join("fixture-repo.git");
    std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
    run_git(
        &root,
        &["init", "--bare", "-b", "main", bare.to_str().unwrap()],
    );
    let seed = root.join("seed");
    run_git(
        &root,
        &[
            "clone",
            "--quiet",
            bare.to_str().unwrap(),
            seed.to_str().unwrap(),
        ],
    );
    run_git(&seed, &["config", "user.name", "Fixture Seed"]);
    run_git(&seed, &["config", "user.email", "seed@example.invalid"]);
    std::fs::write(seed.join("README.md"), "fixture readme\n").unwrap();
    run_git(&seed, &["add", "README.md"]);
    run_git(&seed, &["commit", "--quiet", "-m", "seed commit"]);
    run_git(&seed, &["push", "--quiet", "origin", "main"]);

    let config = GhWorkspaceConfig {
        clone_base: format!("{}/", remotes.to_string_lossy()),
        api_base: "https://fixture.invalid".to_string(),
        api_requires_token: false,
        publish_enabled: true,
        commit_name: "Fixture Author".to_string(),
        commit_email: "author@example.invalid".to_string(),
        ..GhWorkspaceConfig::default()
    };
    let runner = ProcessGitRunner::new("git".to_string(), String::new());
    let commit_runner = runner.with_extra_config(vec![
        "user.name=Fixture Author".to_string(),
        "user.email=author@example.invalid".to_string(),
    ]);
    let api = FakeApi {
        posted: Mutex::new(Vec::new()),
    };

    // Import: the clone lands in its own workspace folder
    // and inspects clean against the fixture remote.
    let projects = root.join("github-projects");
    let (folder, line) = pa_github_workspace::flow::import_repository(
        &runner,
        &config,
        &projects,
        "fixture-owner/fixture-repo",
        "test0001",
    )
    .expect("import");
    assert!(line.contains("Imported fixture-repo"), "{line}");
    assert!(folder.join("README.md").is_file());
    let repo = RepoClient::new(&runner, folder.clone(), 256_000, 50, 300);
    let state = repo.inspect().expect("inspect after import");
    assert_eq!(state.branch, "main");
    assert!(state.changes.is_empty());

    // Connect: a plain folder connects to the same
    // repository under the configured base.
    let plain = root.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let plain_repo = RepoClient::new(&runner, plain.clone(), 256_000, 50, 300);
    plain_repo
        .connect("fixture-owner/fixture-repo", &config.clone_base)
        .expect("connect");
    let origin = run_git(&plain, &["config", "--get", "remote.origin.url"]);
    assert!(
        origin.ends_with("fixture-owner/fixture-repo.git"),
        "{origin}"
    );
    // Connecting again to a different repository refuses.
    assert!(plain_repo
        .connect("fixture-owner/other-repo", &config.clone_base)
        .is_err());

    // Work on a feature branch in the imported workspace.
    run_git(&folder, &["checkout", "--quiet", "-b", "feature-x"]);
    std::fs::write(folder.join("picked.txt"), "picked content\n").unwrap();
    std::fs::write(folder.join("unpicked.txt"), "not picked\n").unwrap();
    let selected: BTreeSet<String> = ["picked.txt".to_string()].into_iter().collect();
    let preview =
        prepare_publish(&runner, &config, &folder, &selected, "add picked", true).expect("prepare");
    assert!(
        preview.summary.contains("Commit 1 picked file"),
        "{}",
        preview.summary
    );
    assert_eq!(preview.state.changes.len(), 2);

    // Publish without a grant refuses and commits nothing.
    let mut flow = PublishFlow::new();
    let refused = publish(
        &mut flow,
        &runner,
        &commit_runner,
        &api,
        &config,
        "",
        &folder,
        &selected,
        "add picked",
        true,
    );
    assert!(refused.is_err());
    assert_eq!(
        run_git(&folder, &["rev-list", "--count", "HEAD"]),
        "1",
        "no commit was made without a grant"
    );

    // Publish with the stage-one grant: the picked file is
    // committed and pushed, the unpicked file is not in
    // the commit, and the remote head matches.
    let payload =
        pa_github_workspace::flow::publish_payload(&folder, &selected, "add picked", true);
    flow.note_approval(approval_record(
        "gw-test-1".to_string(),
        PUBLISH_TOOL,
        PUSH_STAGE,
        &payload,
        1,
        1_700_000_000,
    ));
    let line = publish(
        &mut flow,
        &runner,
        &commit_runner,
        &api,
        &config,
        "",
        &folder,
        &selected,
        "add picked",
        true,
    )
    .expect("publish");
    assert!(line.starts_with("Published "), "{line}");
    let show = run_git(&folder, &["show", "--name-only", "--format=%s", "HEAD"]);
    assert!(show.contains("add picked"), "{show}");
    assert!(show.contains("picked.txt"), "{show}");
    assert!(!show.contains("unpicked.txt"), "{show}");
    let remote_head = run_git(
        &root,
        &[
            "--git-dir",
            bare.to_str().unwrap(),
            "rev-parse",
            "refs/heads/feature-x",
        ],
    );
    assert_eq!(remote_head, run_git(&folder, &["rev-parse", "HEAD"]));
    let author = run_git(&folder, &["log", "-1", "--format=%an"]);
    assert_eq!(author, "Fixture Author");

    // The pull request plan compares against main, and
    // stage two opens it against the fake API.
    let plan = prepare_pull_request(&runner, &api, &config, "", &folder, None).expect("prepare pr");
    assert_eq!(plan.branch.ahead, 1);
    assert!(plan.branch.pushed());
    assert!(plan.existing.is_none());
    let pr_payload = pa_github_workspace::flow::open_pr_payload(
        &folder,
        &plan.branch.base,
        "Add picked",
        "body",
        true,
    );
    flow.note_approval(approval_record(
        "gw-test-2".to_string(),
        OPEN_PR_TOOL,
        OPEN_STAGE,
        &pr_payload,
        1,
        1_700_000_001,
    ));
    let info = open_pull_request(
        &mut flow,
        &api,
        &config,
        "",
        &folder,
        &plan,
        "Add picked",
        "body",
        true,
    )
    .expect("open pr");
    assert_eq!(info.number, 3);
    assert!(info.draft);
    let posted = api.posted.lock().unwrap();
    assert_eq!(posted.len(), 1);
    assert_eq!(
        posted[0].get("head").and_then(|v| v.as_str()),
        Some("feature-x")
    );
    assert_eq!(posted[0].get("base").and_then(|v| v.as_str()), Some("main"));

    let _ = std::fs::remove_dir_all(&root);
}
