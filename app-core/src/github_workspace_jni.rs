//! The GitHub workspace `Core` JNI exports (NG28): the
//! native side of `GithubWorkspaceActivity`.
//!
//! One entry point, `nativeGithubWorkspace`, takes an
//! action JSON and the GitHub token (from KeyVault, held
//! by the shell) and returns a result JSON. Every action
//! is a thin wire to pa-github-workspace (module
//! 29-github-workspace, which owns the behavior): the
//! repository list, import, inspect, connect, the publish
//! prepare, the approval note, the publish itself, and
//! the pull request prepare and open.
//!
//! The approval note is the shell half of the two-stage
//! grant flow: the activity shows the prepare summary in
//! its approval step, and only when the user allows it
//! does the shell call the note action, which builds the
//! approval record (id from the approval time plus a
//! counter, the flow's stage for the call, and the payload
//! fingerprint), notes it on the flow, and appends it to
//! the persisted approval log, exactly like the GitHub
//! write tools' note path in `github_jni`. The publish
//! executors then run only against that grant.
//!
//! Secret handling, stated once for the whole file: the
//! token never reaches a diagnostic line, a pulse, or any
//! string built for logging. Diagnostics here carry only
//! an action word, an outcome word, and a failure stage.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;
use pa_github_workspace::flow::{self, PublishFlow};
use pa_github_workspace::{GhWorkspaceConfig, ProcessGitRunner};

use crate::approvals_jni;
use crate::github_jni::UreqHttp;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The publish flow's run state for the life of the app:
/// the grants the shell has noted and not yet consumed.
fn publish_flow() -> &'static Mutex<PublishFlow> {
    static FLOW: OnceLock<Mutex<PublishFlow>> = OnceLock::new();
    FLOW.get_or_init(|| Mutex::new(PublishFlow::new()))
}

/// The counter that makes approval record ids and import
/// folder suffixes unique within a run of the app.
static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Map the current settings into the workspace crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
fn workspace_config(settings: &Settings) -> GhWorkspaceConfig {
    GhWorkspaceConfig {
        git_path: settings.github_workspace_git_path.clone(),
        git_exec_path: settings.github_workspace_git_exec_path.clone(),
        clone_base: settings.github_workspace_clone_base.clone(),
        api_base: settings.github_workspace_api_base.clone(),
        api_requires_token: settings.github_workspace_api_requires_token,
        publish_enabled: settings.github_workspace_publish_enabled,
        git_output_max_bytes: settings.github_workspace_git_output_max_bytes as usize,
        max_pr_commits: settings.github_workspace_max_pr_commits,
        max_pr_files: settings.github_workspace_max_pr_files,
        pr_body_max_chars: settings.github_workspace_pr_body_max_chars as usize,
        repo_list_page_size: settings.github_workspace_repo_list_page_size,
        commit_name: settings.github_workspace_commit_name.clone(),
        commit_email: settings.github_workspace_commit_email.clone(),
    }
}

fn files_dir() -> Option<PathBuf> {
    state::with_state(|app_state| app_state.files_dir.clone())
}

fn ok_json(extra: serde_json::Value) -> String {
    let mut object = serde_json::json!({ "ok": true });
    if let (Some(target), Some(source)) = (object.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    object.to_string()
}

fn err_json(message: &str) -> String {
    serde_json::json!({ "ok": false, "error": message }).to_string()
}

fn failure_json(failure: &pa_github_workspace::OpFailure) -> String {
    err_json(&failure.to_string())
}

fn string_field<'a>(value: &'a serde_json::Value, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(|field| field.as_str())
        .unwrap_or("")
}

fn paths_field(value: &serde_json::Value) -> BTreeSet<String> {
    value
        .get("paths")
        .and_then(|paths| paths.as_array())
        .map(|paths| {
            paths
                .iter()
                .filter_map(|path| path.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn runner(config: &GhWorkspaceConfig) -> ProcessGitRunner {
    ProcessGitRunner::new(config.git_path.clone(), config.git_exec_path.clone())
}

/// The runner for the commit call only, carrying the
/// configured commit identity as `-c` pairs when both
/// halves are set. With no identity configured the plain
/// runner runs and the repository's own git configuration
/// decides, like the original.
fn commit_runner(config: &GhWorkspaceConfig) -> ProcessGitRunner {
    let base = runner(config);
    let pairs = pa_github_workspace::CommitIdentity {
        name: config.commit_name.clone(),
        email: config.commit_email.clone(),
    }
    .config_pairs();
    if pairs.is_empty() {
        base
    } else {
        base.with_extra_config(pairs)
    }
}

/// Run one action and return the result JSON. Split from
/// the JNI entry so the dispatch reads top to bottom.
fn run_action(action_json: &str, token: &str) -> String {
    let settings = state::settings_or_default();
    if !settings.github_workspace_enabled {
        state::diag_log("github workspace: action refused, github_workspace_enabled is false");
        return err_json("GitHub workspace is switched off in settings (github_workspace_enabled is false), so this cannot run.");
    }
    let value: serde_json::Value = match serde_json::from_str(action_json) {
        Ok(value) => value,
        Err(_) => return err_json("The workspace action did not parse."),
    };
    let action = string_field(&value, "action").to_string();
    let config = workspace_config(&settings);
    let git = runner(&config);
    let http = UreqHttp::new(&settings);
    let dir = PathBuf::from(string_field(&value, "dir"));
    let result = match action.as_str() {
        "list_repos" => {
            let page = value
                .get("page")
                .and_then(|page| page.as_u64())
                .unwrap_or(1) as u32;
            match flow::list_repositories(&http, &config, token, page) {
                Ok(repos) => ok_json(serde_json::json!({ "repos": repos })),
                Err(failure) => failure_json(&failure),
            }
        }
        "import" => {
            let Some(files) = files_dir() else {
                return err_json("The app files folder is not ready yet.");
            };
            let projects_root = files.join(&settings.github_workspace_projects_folder);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos() as u64)
                .unwrap_or(0);
            let suffix = format!(
                "{:08x}",
                (nanos ^ COUNTER.fetch_add(1, Ordering::Relaxed)) & 0xffff_ffff
            );
            match pa_github_workspace::flow::import_repository(
                &git,
                &config,
                &projects_root,
                string_field(&value, "input"),
                &suffix,
            ) {
                Ok((folder, line)) => ok_json(serde_json::json!({
                    "dir": folder.to_string_lossy(),
                    "message": line,
                })),
                Err(failure) => failure_json(&failure),
            }
        }
        "inspect" => {
            let repo = pa_github_workspace::RepoClient::new(
                &git,
                dir.clone(),
                config.git_output_max_bytes,
                config.max_pr_commits,
                config.max_pr_files,
            );
            match repo.inspect() {
                Ok(state) => match serde_json::to_value(&state) {
                    Ok(state_json) => ok_json(serde_json::json!({ "state": state_json })),
                    Err(_) => err_json("The repository state could not be encoded."),
                },
                Err(failure) => failure_json(&failure),
            }
        }
        "connect" => {
            let repo = pa_github_workspace::RepoClient::new(
                &git,
                dir.clone(),
                config.git_output_max_bytes,
                config.max_pr_commits,
                config.max_pr_files,
            );
            match repo.connect(string_field(&value, "input"), &config.clone_base) {
                Ok(()) => ok_json(serde_json::json!({
                    "message": "Connected this workspace to the repository."
                })),
                Err(failure) => failure_json(&failure),
            }
        }
        "prepare_publish" => {
            let selected = paths_field(&value);
            match flow::prepare_publish(
                &git,
                &config,
                &dir,
                &selected,
                string_field(&value, "message"),
                value
                    .get("commit")
                    .and_then(|flag| flag.as_bool())
                    .unwrap_or(true),
            ) {
                Ok(preview) => ok_json(serde_json::json!({
                    "summary": preview.summary,
                    "state": serde_json::to_value(&preview.state).unwrap_or(serde_json::Value::Null),
                })),
                Err(failure) => failure_json(&failure),
            }
        }
        "note_approval" => {
            let kind = string_field(&value, "kind");
            let (tool, payload) = match kind {
                "publish" => (
                    flow::PUBLISH_TOOL,
                    flow::publish_payload(
                        &dir,
                        &paths_field(&value),
                        string_field(&value, "message"),
                        value
                            .get("commit")
                            .and_then(|flag| flag.as_bool())
                            .unwrap_or(true),
                    ),
                ),
                "open_pr" => (
                    flow::OPEN_PR_TOOL,
                    flow::open_pr_payload(
                        &dir,
                        string_field(&value, "base"),
                        string_field(&value, "title"),
                        string_field(&value, "body"),
                        value
                            .get("draft")
                            .and_then(|flag| flag.as_bool())
                            .unwrap_or(false),
                    ),
                ),
                _ => return err_json("The approval kind did not parse."),
            };
            let Some(stage) = flow::stage_for(tool) else {
                return err_json("The approval kind did not parse.");
            };
            let at_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0);
            let record = flow::approval_record(
                format!("gw-{at_unix}-{}", COUNTER.fetch_add(1, Ordering::Relaxed)),
                tool,
                stage,
                &payload,
                value
                    .get("rung")
                    .and_then(|rung| rung.as_u64())
                    .unwrap_or(0) as u32,
                at_unix,
            );
            publish_flow()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .note_approval(record.clone());
            approvals_jni::record_approval(&record);
            ok_json(serde_json::json!({ "noted": true }))
        }
        "publish" => {
            let selected = paths_field(&value);
            let commit = value
                .get("commit")
                .and_then(|flag| flag.as_bool())
                .unwrap_or(true);
            let commit_git = commit_runner(&config);
            let mut flow_state = publish_flow()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match flow::publish(
                &mut flow_state,
                &git,
                &commit_git,
                &http,
                &config,
                token,
                &dir,
                &selected,
                string_field(&value, "message"),
                commit,
            ) {
                Ok(line) => ok_json(serde_json::json!({ "message": line })),
                Err(failure) => failure_json(&failure),
            }
        }
        "prepare_pr" => {
            let base = value
                .get("base")
                .and_then(|base| base.as_str())
                .filter(|base| !base.is_empty());
            match flow::prepare_pull_request(&git, &http, &config, token, &dir, base) {
                Ok(plan) => ok_json(serde_json::json!({
                    "plan": serde_json::to_value(&plan).unwrap_or(serde_json::Value::Null),
                    "suggested_title": flow::suggested_title(&plan),
                })),
                Err(failure) => failure_json(&failure),
            }
        }
        "open_pr" => {
            let base = string_field(&value, "base").to_string();
            let title = string_field(&value, "title").to_string();
            let body = string_field(&value, "body").to_string();
            let draft = value
                .get("draft")
                .and_then(|flag| flag.as_bool())
                .unwrap_or(false);
            let plan = match flow::prepare_pull_request(
                &git,
                &http,
                &config,
                token,
                &dir,
                if base.is_empty() { None } else { Some(&base) },
            ) {
                Ok(plan) => plan,
                Err(failure) => return failure_json(&failure),
            };
            let mut flow_state = publish_flow()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match flow::open_pull_request(
                &mut flow_state,
                &http,
                &config,
                token,
                &dir,
                &plan,
                &title,
                &body,
                draft,
            ) {
                Ok(info) => ok_json(serde_json::json!({
                    "pr": serde_json::to_value(&info).unwrap_or(serde_json::Value::Null),
                })),
                Err(failure) => failure_json(&failure),
            }
        }
        "branches" => {
            let repo = pa_github_workspace::RepoClient::new(
                &git,
                dir.clone(),
                config.git_output_max_bytes,
                config.max_pr_commits,
                config.max_pr_files,
            );
            match repo.origin_repository() {
                Ok(repository) => {
                    let pr_client = pa_github_workspace::PrClient::new(
                        &http,
                        &config.api_base,
                        token,
                        config.pr_body_max_chars,
                    );
                    match pr_client.branches(&repository) {
                        Ok(branches) => ok_json(serde_json::json!({ "branches": branches })),
                        Err(failure) => failure_json(&failure),
                    }
                }
                Err(failure) => failure_json(&failure),
            }
        }
        _ => err_json("The workspace action did not parse."),
    };
    let outcome = if result.contains("\"ok\":true") {
        "ok"
    } else {
        "failed"
    };
    state::diag_log(&format!(
        "github workspace: action {action} finished, {outcome}"
    ));
    result
}

/// `nativeGithubWorkspace(String actionJson, String token)`:
/// run one GitHub workspace action and return the result
/// JSON. The token crosses this seam only into the API
/// calls that need it; it is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubWorkspace<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    action_json: JString<'local>,
    bearer: JString<'local>,
) -> JString<'local> {
    let action_text = jstring_to_string(&mut env, &action_json);
    let token_text = jstring_to_string(&mut env, &bearer);
    let json = run_action(&action_text, &token_text);
    string_to_jstring(&mut env, &json)
}
