//! The surface the shell drives: the repository list,
//! import, and the two-stage publish flow.
//!
//! The grant rule is the GitHub write tools' rule, copied
//! in shape: no publish executor runs without an approval
//! record. The shell calls `note_approval` when the user
//! allows the exact call in the publish sheet's approval
//! step; this module stores that record as a grant keyed
//! by its payload fingerprint and stage, and an executor
//! runs only when a grant matches its own payload and
//! stage. Running consumes the grant, so one approval buys
//! exactly one execution. Stage one is commit and push
//! (the connector's PUSH_STAGE); stage two is opening the
//! pull request (the connector's OPEN_STAGE). The BLOCKED
//! floor in pa-approvals is untouched by this module: it
//! only ever consumes Allow records the shell noted
//! through the same approvals path the write tools use.
//!
//! The publish switch (`publish_enabled`) ships off. With
//! it off, both executors refuse before any grant is even
//! looked up, and nothing touches git or the network.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pa_approvals::{payload_fingerprint, ApprovalRecord, Decision};
use pa_connector_github::{Http, OPEN_STAGE, PUSH_STAGE};
use serde_json::{json, Value};

use crate::config::GhWorkspaceConfig;
use crate::git_runner::GitRunner;
use crate::pr::{suggest_title, PrClient, PrInfo, PrPlan};
use crate::repo::{OpFailure, RepoClient, RepoState};
use crate::url;

/// The tool name the stage-one payload fingerprint binds
/// to. It is a flow name, not an agent tool: the publish
/// sheet is the caller, and the name keeps this flow's
/// grants distinct from the write tools' grants.
pub const PUBLISH_TOOL: &str = "github_workspace_publish";
/// The tool name the stage-two payload fingerprint binds
/// to.
pub const OPEN_PR_TOOL: &str = "github_workspace_open_pull_request";

/// Said when a publish executor runs while the publish
/// switch is off.
pub const NOT_ENABLED_TEXT: &str = "GitHub workspace publishing is not enabled, so this call could not run. Turn on the github_workspace_publish_enabled setting to allow workspace publishing, then ask again.";

/// Said when a publish executor runs with no matching
/// approval grant. Nothing was sent anywhere.
pub const NO_APPROVAL_TEXT: &str = "This publish has no approval record, so it did not run and nothing was sent. It needs an approval for this exact call first.";

/// Said when a step needs a sign-in token and none was
/// handed in.
pub const NOT_CONNECTED_TEXT: &str = "Connect GitHub in Settings before publishing.";

/// The canonical payload for a stage-one publish call.
/// The fingerprint binds to exactly this shape, so the
/// approval the user gave and the call that runs are the
/// same call or the grant does not match.
pub fn publish_payload(dir: &Path, paths: &BTreeSet<String>, message: &str, commit: bool) -> Value {
    json!({
        "dir": dir.to_string_lossy(),
        "paths": paths.iter().collect::<Vec<_>>(),
        "message": message,
        "commit": commit,
    })
}

/// The canonical payload for a stage-two pull request
/// call.
pub fn open_pr_payload(dir: &Path, base: &str, title: &str, body: &str, draft: bool) -> Value {
    json!({
        "dir": dir.to_string_lossy(),
        "base": base,
        "title": title,
        "body": body,
        "draft": draft,
    })
}

/// The publish flow's run state: the switch as it stood
/// when the flow was built, and the grants noted so far.
/// Grants live for the life of one flow instance, exactly
/// like the write tools' grants live for one registry.
#[derive(Debug, Default)]
pub struct PublishFlow {
    grants: Vec<ApprovalRecord>,
}

impl PublishFlow {
    /// An empty flow.
    pub fn new() -> Self {
        PublishFlow { grants: Vec::new() }
    }

    /// Note one approval record as a grant. Called by the
    /// shell when the user allows a parked publish call,
    /// through the same record shape the agent loop uses
    /// for the GitHub write tools.
    pub fn note_approval(&mut self, record: ApprovalRecord) {
        self.grants.push(record);
    }

    /// Take the grant matching this exact call, if one was
    /// noted. A match is consumed: one approval buys one
    /// execution.
    fn take_grant(&mut self, tool: &str, payload: &Value, stage: u8) -> bool {
        let (hash, _recipient) = payload_fingerprint(tool, payload);
        match self.grants.iter().position(|record| {
            record.tool == tool
                && record.stage == stage
                && record.payload_hash == hash
                && record.decision == Decision::Allow
        }) {
            Some(index) => {
                self.grants.remove(index);
                true
            }
            None => false,
        }
    }

    /// How many grants are currently held. Diagnostics and
    /// tests only; the count never names a payload.
    pub fn grant_count(&self) -> usize {
        self.grants.len()
    }
}

/// Build the approval record the shell notes for a call
/// the user just allowed. The id and time are the
/// caller's; this helper only does the fingerprint and
/// field assembly both stages share.
pub fn approval_record(
    id: String,
    tool: &str,
    stage: u8,
    payload: &Value,
    rung: u32,
    at_unix: i64,
) -> ApprovalRecord {
    let (payload_hash, recipient) = payload_fingerprint(tool, payload);
    ApprovalRecord {
        id,
        tool: tool.to_string(),
        stage,
        payload_hash,
        recipient,
        decision: Decision::Allow,
        rung,
        at_unix,
    }
}

/// The stage for one flow tool name.
pub fn stage_for(tool: &str) -> Option<u8> {
    match tool {
        PUBLISH_TOOL => Some(PUSH_STAGE),
        OPEN_PR_TOOL => Some(OPEN_STAGE),
        _ => None,
    }
}

fn client<'a>(runner: &'a dyn GitRunner, config: &GhWorkspaceConfig, dir: &Path) -> RepoClient<'a> {
    RepoClient::new(
        runner,
        dir.to_path_buf(),
        config.git_output_max_bytes,
        config.max_pr_commits,
        config.max_pr_files,
    )
}

/// List the signed-in account's repositories, one page,
/// most recently updated first. Ported from the original's
/// listRepositories.
pub fn list_repositories(
    http: &dyn Http,
    config: &GhWorkspaceConfig,
    token: &str,
    page: u32,
) -> Result<Vec<String>, OpFailure> {
    if token.is_empty() {
        return Err(OpFailure::plain(
            "Repositories",
            "Sign in to list your repositories. A public repository can also be imported by URL.",
        ));
    }
    let url = format!(
        "{}/user/repos?sort=updated&per_page={}&page={page}",
        config.api_base.trim_end_matches('/'),
        config.repo_list_page_size
    );
    let body = http
        .get(&url, Some(token))
        .map_err(|detail| OpFailure::plain("Repositories", detail))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| OpFailure::plain("Repositories", "GitHub returned an unreadable reply."))?;
    let names = value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("full_name").and_then(|name| name.as_str()))
                .map(|name| name.to_string())
                .collect()
        })
        .unwrap_or_default();
    Ok(names)
}

/// Import a repository: clone it from the configured clone
/// base into its own new folder under `projects_root`, and
/// return the folder and the plain result line. A failed
/// import deletes its partial folder and never touches an
/// existing project, exactly like the original. `suffix`
/// makes the folder unique; the shell passes a short
/// random-looking string, tests pass a fixed one.
pub fn import_repository(
    runner: &dyn GitRunner,
    config: &GhWorkspaceConfig,
    projects_root: &Path,
    input: &str,
    suffix: &str,
) -> Result<(PathBuf, String), OpFailure> {
    let clone_target = url::clone_url(input, &config.clone_base)
        .map_err(|detail| OpFailure::plain("Import", detail))?;
    let name = url::repository_name(input).map_err(|detail| OpFailure::plain("Import", detail))?;
    if !projects_root.is_dir() {
        std::fs::create_dir_all(projects_root).map_err(|_| {
            OpFailure::plain("Import", "Could not create the repository storage folder.")
        })?;
    }
    let folder = projects_root.join(format!("{name}-{suffix}"));
    let args: Vec<String> = vec![
        "clone".to_string(),
        "--".to_string(),
        clone_target,
        folder.to_string_lossy().into_owned(),
    ];
    let out = runner.run(projects_root, &args);
    if out.code != 0 {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(OpFailure::from_git(
            "Import",
            out.code,
            &format!("{}{}", out.err, out.out),
        ));
    }
    if !folder.is_dir() {
        return Err(OpFailure::plain(
            "Import",
            "The clone finished without leaving a folder. Check the repository address and retry.",
        ));
    }
    Ok((folder, format!("Imported {name} into its own workspace.")))
}

/// What a publish would do, worked out without writing
/// anything: the inspected state plus the plain summary
/// the approval step shows.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PublishPreview {
    /// The inspected repository state the publish binds
    /// to.
    pub state: RepoState,
    /// The plain-words summary for the approval step.
    pub summary: String,
}

/// Prepare a publish: inspect, check the picked files are
/// exactly a subset of the current changes, and build the
/// approval summary. No git write, no network call.
pub fn prepare_publish(
    runner: &dyn GitRunner,
    config: &GhWorkspaceConfig,
    dir: &Path,
    selected: &BTreeSet<String>,
    message: &str,
    commit: bool,
) -> Result<PublishPreview, OpFailure> {
    let state = client(runner, config, dir).inspect()?;
    if commit {
        if message.trim().is_empty() {
            return Err(OpFailure::plain("Commit", "Enter a commit message."));
        }
        let known: BTreeSet<&str> = state.changes.iter().map(|c| c.path.as_str()).collect();
        if selected.is_empty() || !selected.iter().all(|path| known.contains(path.as_str())) {
            return Err(OpFailure::plain(
                "Commit",
                "The selected files changed. Refresh and review them.",
            ));
        }
    }
    let repository = url::repository_path_from_remote(&state.remote_url)
        .unwrap_or_else(|_| state.remote_url.clone());
    let summary = if commit {
        format!(
            "Commit {} picked file{} in {} on branch {} with the message \"{}\", then push branch {} to {}. Only with a second, separate approval, a pull request can be opened afterwards.",
            selected.len(),
            if selected.len() == 1 { "" } else { "s" },
            repository,
            state.branch,
            message.trim(),
            state.branch,
            repository,
        )
    } else {
        format!(
            "Push the existing commits on branch {} in {} to {} without a new commit.",
            state.branch, repository, repository
        )
    };
    Ok(PublishPreview { state, summary })
}

/// Stage one: commit the picked files and push, behind
/// the publish switch and a matching stage-one grant. The
/// access check runs first when a token is present (and is
/// required when the API base demands one).
#[allow(clippy::too_many_arguments)]
pub fn publish(
    flow: &mut PublishFlow,
    runner: &dyn GitRunner,
    commit_runner: &dyn GitRunner,
    http: &dyn Http,
    config: &GhWorkspaceConfig,
    token: &str,
    dir: &Path,
    selected: &BTreeSet<String>,
    message: &str,
    commit: bool,
) -> Result<String, OpFailure> {
    if !config.publish_enabled {
        return Err(OpFailure::plain("Publish", NOT_ENABLED_TEXT));
    }
    let payload = publish_payload(dir, selected, message, commit);
    if !flow.take_grant(PUBLISH_TOOL, &payload, PUSH_STAGE) {
        return Err(OpFailure::plain("Publish", NO_APPROVAL_TEXT));
    }
    let repo = client(runner, config, dir);
    let preview = prepare_publish(runner, config, dir, selected, message, commit)?;
    if token.is_empty() {
        if config.api_requires_token {
            return Err(OpFailure::plain("Publish", NOT_CONNECTED_TEXT));
        }
    } else {
        let repository = url::repository_path_from_remote(&preview.state.remote_url)
            .map_err(|detail| OpFailure::plain("Publish", detail))?;
        let pr = PrClient::new(http, &config.api_base, token, config.pr_body_max_chars);
        pr.check_access(&repository)?;
    }
    repo.publish(&preview.state, selected, message, commit, commit_runner)
}

/// Prepare a pull request: the branch comparison, the
/// default branch, and any already-open pull request from
/// this branch. Read-only on GitHub; the one git write is
/// the base fetch into FETCH_HEAD, which changes no ref.
pub fn prepare_pull_request(
    runner: &dyn GitRunner,
    http: &dyn Http,
    config: &GhWorkspaceConfig,
    token: &str,
    dir: &Path,
    base: Option<&str>,
) -> Result<PrPlan, OpFailure> {
    if token.is_empty() && config.api_requires_token {
        return Err(OpFailure::plain("Pull request", NOT_CONNECTED_TEXT));
    }
    let repo = client(runner, config, dir);
    let repository = repo.origin_repository()?;
    let pr = PrClient::new(http, &config.api_base, token, config.pr_body_max_chars);
    let default_branch = pr.default_branch(&repository)?;
    let base_name = base
        .map(|base| base.trim())
        .filter(|base| !base.is_empty())
        .unwrap_or(&default_branch)
        .to_string();
    let branch = repo.pull_request_branch(&repository, &base_name)?;
    let existing = pr.find_open(&repository, &branch.branch)?;
    Ok(PrPlan {
        branch,
        default_branch,
        existing,
    })
}

/// Stage two: open the pull request for a prepared plan,
/// behind the publish switch and a matching stage-two
/// grant. An already-open pull request for the branch is
/// returned instead of opening a duplicate.
pub fn open_pull_request(
    flow: &mut PublishFlow,
    http: &dyn Http,
    config: &GhWorkspaceConfig,
    token: &str,
    dir: &Path,
    plan: &PrPlan,
    title: &str,
    body: &str,
    draft: bool,
) -> Result<PrInfo, OpFailure> {
    if !config.publish_enabled {
        return Err(OpFailure::plain("Pull request", NOT_ENABLED_TEXT));
    }
    let payload = open_pr_payload(dir, &plan.branch.base, title, body, draft);
    if !flow.take_grant(OPEN_PR_TOOL, &payload, OPEN_STAGE) {
        return Err(OpFailure::plain("Pull request", NO_APPROVAL_TEXT));
    }
    if token.is_empty() && config.api_requires_token {
        return Err(OpFailure::plain("Pull request", NOT_CONNECTED_TEXT));
    }
    if let Some(existing) = &plan.existing {
        return Ok(existing.clone());
    }
    if title.trim().is_empty() {
        return Err(OpFailure::plain(
            "Pull request",
            "Enter a pull request title.",
        ));
    }
    let branch = &plan.branch;
    if branch.ahead == 0 {
        return Err(OpFailure::plain(
            "Pull request",
            format!(
                "{} has no commits that aren't already on {}.",
                branch.branch, branch.base
            ),
        ));
    }
    if !branch.pushed() {
        return Err(OpFailure::plain(
            "Pull request",
            if branch.remote_head.is_none() {
                format!("{} isn't on GitHub yet. Push it first.", branch.branch)
            } else {
                format!(
                    "GitHub's copy of {} doesn't match your latest commit. Push first.",
                    branch.branch
                )
            },
        ));
    }
    let pr = PrClient::new(http, &config.api_base, token, config.pr_body_max_chars);
    pr.create(
        &branch.repository,
        &branch.branch,
        &branch.base,
        title,
        body,
        draft,
    )
}

/// The pull request title suggestion for a plan, exposed
/// for the shell so the sheet can prefill it.
pub fn suggested_title(plan: &PrPlan) -> String {
    suggest_title(&plan.branch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git_runner::GitOutput;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// A git runner that plays back a queue of outputs and
    /// records every call.
    struct ScriptRunner {
        outputs: RefCell<VecDeque<GitOutput>>,
        calls: RefCell<Vec<Vec<String>>>,
    }

    impl ScriptRunner {
        fn new(outputs: Vec<GitOutput>) -> Self {
            ScriptRunner {
                outputs: RefCell::new(outputs.into()),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl GitRunner for ScriptRunner {
        fn run(&self, _dir: &Path, args: &[String]) -> GitOutput {
            self.calls.borrow_mut().push(args.to_vec());
            self.outputs.borrow_mut().pop_front().unwrap_or(GitOutput {
                code: 0,
                out: String::new(),
                err: String::new(),
            })
        }
    }

    struct NoHttp;
    impl Http for NoHttp {
        fn get(&self, _url: &str, _bearer: Option<&str>) -> Result<String, String> {
            Err("no http in this test".to_string())
        }
        fn post_form(&self, _url: &str, _fields: &[(String, String)]) -> Result<String, String> {
            Err("no http in this test".to_string())
        }
    }

    fn ok(out: &str) -> GitOutput {
        GitOutput {
            code: 0,
            out: out.to_string(),
            err: String::new(),
        }
    }

    fn inspect_script() -> Vec<GitOutput> {
        vec![
            ok(""),                                     // show-prefix
            ok("https://github.com/octocat/alpha.git"), // origin
            GitOutput {
                code: 1,
                out: String::new(),
                err: String::new(),
            }, // pushurl
            ok("main"),                                 // branch
            ok(""),                                     // check-ref-format
            ok("abc123"),                               // head
            ok(" M a.txt\0"),                           // status
        ]
    }

    fn config_on() -> GhWorkspaceConfig {
        GhWorkspaceConfig {
            publish_enabled: true,
            api_requires_token: false,
            ..GhWorkspaceConfig::default()
        }
    }

    #[test]
    fn publish_refuses_without_the_switch() {
        let runner = ScriptRunner::new(vec![]);
        let mut flow = PublishFlow::new();
        let config = GhWorkspaceConfig::default();
        let selected: BTreeSet<String> = ["a.txt".to_string()].into_iter().collect();
        let err = publish(
            &mut flow,
            &runner,
            &runner,
            &NoHttp,
            &config,
            "",
            Path::new("/ws"),
            &selected,
            "msg",
            true,
        )
        .unwrap_err();
        assert!(err.detail.contains("not enabled"), "{}", err.detail);
        assert!(runner.calls.borrow().is_empty());
    }

    #[test]
    fn publish_refuses_without_a_grant_and_runs_no_git() {
        let runner = ScriptRunner::new(vec![]);
        let mut flow = PublishFlow::new();
        let config = config_on();
        let selected: BTreeSet<String> = ["a.txt".to_string()].into_iter().collect();
        let err = publish(
            &mut flow,
            &runner,
            &runner,
            &NoHttp,
            &config,
            "",
            Path::new("/ws"),
            &selected,
            "msg",
            true,
        )
        .unwrap_err();
        assert!(err.detail.contains("no approval record"), "{}", err.detail);
        assert!(runner.calls.borrow().is_empty());
    }

    #[test]
    fn publish_with_a_grant_commits_and_pushes_once() {
        // inspect (prepare), inspect (publish recheck),
        // add, commit, rev-parse, push, ls-remote.
        let mut script = inspect_script();
        script.extend(inspect_script());
        script.push(ok("")); // add
        script.push(ok("[main abc1234] msg")); // commit
        script.push(ok("abc1234")); // rev-parse HEAD
        script.push(ok("")); // push
        script.push(ok("abc1234\trefs/heads/main")); // ls-remote
        let runner = ScriptRunner::new(script);
        let mut flow = PublishFlow::new();
        let config = config_on();
        let dir = Path::new("/ws");
        let selected: BTreeSet<String> = ["a.txt".to_string()].into_iter().collect();
        let payload = publish_payload(dir, &selected, "msg", true);
        flow.note_approval(approval_record(
            "gw-1".to_string(),
            PUBLISH_TOOL,
            PUSH_STAGE,
            &payload,
            1,
            1_700_000_000,
        ));
        let line = publish(
            &mut flow, &runner, &runner, &NoHttp, &config, "", dir, &selected, "msg", true,
        )
        .expect("publish");
        assert!(line.starts_with("Published abc1234"), "{line}");
        assert_eq!(flow.grant_count(), 0, "the grant is consumed");
        // A second run with the same (now consumed) grant
        // refuses before touching git again.
        let calls_before = runner.calls.borrow().len();
        let err = publish(
            &mut flow, &runner, &runner, &NoHttp, &config, "", dir, &selected, "msg", true,
        )
        .unwrap_err();
        assert!(err.detail.contains("no approval record"));
        assert_eq!(runner.calls.borrow().len(), calls_before);
    }

    #[test]
    fn a_grant_for_another_payload_does_not_match() {
        let runner = ScriptRunner::new(vec![]);
        let mut flow = PublishFlow::new();
        let config = config_on();
        let dir = Path::new("/ws");
        let selected: BTreeSet<String> = ["a.txt".to_string()].into_iter().collect();
        let other = publish_payload(dir, &selected, "a different message", true);
        flow.note_approval(approval_record(
            "gw-2".to_string(),
            PUBLISH_TOOL,
            PUSH_STAGE,
            &other,
            1,
            1_700_000_000,
        ));
        let err = publish(
            &mut flow, &runner, &runner, &NoHttp, &config, "", dir, &selected, "msg", true,
        )
        .unwrap_err();
        assert!(err.detail.contains("no approval record"));
        assert_eq!(
            flow.grant_count(),
            1,
            "a non-matching grant is not consumed"
        );
    }
}
