//! Write tool tests against a scripted fake Http
//! returning fixture bodies in the shapes the GitHub API
//! documents. No live GitHub call happens anywhere in
//! this file: every proof is fixture proof through the
//! crate's Http trait, like the read tool tests.
//!
//! The fixture token below is a made-up example with the
//! shape GitHub documents for its tokens. It is not a
//! real credential.

#[path = "write_fake_http.rs"]
mod write_fake_http;

use pa_approvals::{payload_fingerprint, ApprovalRecord, Decision};
use pa_connector_github::{
    is_github_write_tool, write_tool_info, GithubWriteTools, PreparedState, WriteToolClass,
    NOT_ENABLED_TEXT, WRITE_TOOL_NAMES,
};
use serde_json::{json, Value};
use write_fake_http::ScriptedHttp;

const API: &str = "https://api.github.com";
const TOKEN: &str = "gho_exampletoken";

// The content field is the base64 of "one\ntwo\n".
const FILE_A_BODY: &str = r#"{
    "name": "a.txt",
    "path": "a.txt",
    "type": "file",
    "size": 8,
    "encoding": "base64",
    "content": "b25lCnR3bwo=\n"
}"#;

// The content field is the base64 of "gone\n".
const FILE_OLD_BODY: &str = r#"{
    "name": "old.txt",
    "path": "old.txt",
    "type": "file",
    "size": 5,
    "encoding": "base64",
    "content": "Z29uZQo=\n"
}"#;

const BASE_REF_BODY: &str = r#"{
    "ref": "refs/heads/main",
    "object": {"sha": "base111", "type": "commit"}
}"#;

const CREATE_REF_BODY: &str = r#"{
    "ref": "refs/heads/fix-x",
    "object": {"sha": "base111", "type": "commit"}
}"#;

const BRANCH_REF_BODY: &str = r#"{
    "ref": "refs/heads/fix-x",
    "object": {"sha": "base111", "type": "commit"}
}"#;

const CONTENTS_A_BODY: &str = r#"{
    "name": "a.txt",
    "path": "a.txt",
    "sha": "sha-a",
    "type": "file"
}"#;

const CONTENTS_OLD_BODY: &str = r#"{
    "name": "old.txt",
    "path": "old.txt",
    "sha": "sha-old",
    "type": "file"
}"#;

const PUT_A_BODY: &str = r#"{"content": {"path": "a.txt"}, "commit": {"sha": "commit-a"}}"#;
const PUT_NEW_BODY: &str = r#"{"content": {"path": "new.txt"}, "commit": {"sha": "commit-new"}}"#;
const DELETE_OLD_BODY: &str = r#"{"content": null, "commit": {"sha": "commit-del"}}"#;

const PULL_BODY: &str = r#"{
    "number": 42,
    "html_url": "https://github.com/octocat/alpha/pull/42"
}"#;

const COMMENT_BODY: &str = r#"{
    "html_url": "https://github.com/octocat/alpha/issues/7#issuecomment-99"
}"#;

fn contents_url(path: &str) -> String {
    format!("{API}/repos/octocat/alpha/contents/{path}")
}

fn branch_contents_url(path: &str) -> String {
    format!("{}?ref=fix-x", contents_url(path))
}

fn prepare_args() -> Value {
    json!({
        "owner": "octocat",
        "repo": "alpha",
        "base": "main",
        "branch": "fix-x",
        "title": "Fix the crash",
        "body": "This stops the crash on launch.",
        "commit_message": "fix the crash",
        "changes": [
            {"path": "a.txt", "content": "one\ntwo\nthree\n"},
            {"path": "new.txt", "content": "fresh\nfile\n"},
            {"path": "old.txt", "delete": true}
        ]
    })
}

fn push_args() -> Value {
    json!({
        "prepare_id": "prep-1",
        "summary": "Push 3 file changes to branch fix-x in octocat/alpha: a.txt, new.txt, old.txt."
    })
}

fn open_args() -> Value {
    json!({
        "prepare_id": "prep-1",
        "summary": "Open a pull request for branch fix-x in octocat/alpha, as a draft."
    })
}

fn comment_args() -> Value {
    json!({"owner": "octocat", "repo": "alpha", "number": 7, "body": "Looks good to me."})
}

/// A fake Http carrying the read fixtures prepare needs:
/// a.txt and old.txt exist, new.txt does not.
fn prepare_http() -> ScriptedHttp {
    let mut http = ScriptedHttp::new();
    http.on("GET", &contents_url("a.txt"), FILE_A_BODY);
    http.on("GET", &contents_url("old.txt"), FILE_OLD_BODY);
    http
}

/// A fake Http carrying the fixtures a full push of the
/// standard change set needs, with the branch absent.
fn push_http() -> ScriptedHttp {
    let mut http = ScriptedHttp::new();
    http.on(
        "GET",
        &format!("{API}/repos/octocat/alpha/git/ref/heads/main"),
        BASE_REF_BODY,
    );
    http.on(
        "POST",
        &format!("{API}/repos/octocat/alpha/git/refs"),
        CREATE_REF_BODY,
    );
    http.on("GET", &branch_contents_url("a.txt"), CONTENTS_A_BODY);
    http.on("PUT", &branch_contents_url("a.txt"), PUT_A_BODY);
    http.on("PUT", &branch_contents_url("new.txt"), PUT_NEW_BODY);
    http.on("GET", &branch_contents_url("old.txt"), CONTENTS_OLD_BODY);
    http.on("DELETE", &branch_contents_url("old.txt"), DELETE_OLD_BODY);
    http
}

/// Run the standard prepare against its fixtures and
/// return the runner, ready for a push or an open.
fn prepared_tools() -> GithubWriteTools {
    let mut tools = GithubWriteTools::new(true);
    let http = prepare_http();
    let out = tools.run(
        &http,
        API,
        TOKEN,
        "github_prepare_pull_request",
        &prepare_args(),
    );
    assert!(!out.is_error, "{}", out.text);
    tools
}

/// Hand the runner an approval record for one exact call.
fn grant(tools: &mut GithubWriteTools, tool: &str, args: &Value, stage: u8, decision: Decision) {
    let (hash, recipient) = payload_fingerprint(tool, args);
    tools.note_approval(ApprovalRecord {
        id: "appr-1".to_string(),
        tool: tool.to_string(),
        stage,
        payload_hash: hash,
        recipient,
        decision,
        rung: 0,
        at_unix: 0,
    });
}

#[test]
fn prepare_makes_no_write_calls_and_returns_a_diff_summary() {
    let mut tools = GithubWriteTools::new(true);
    let http = prepare_http();
    let out = tools.run(
        &http,
        API,
        TOKEN,
        "github_prepare_pull_request",
        &prepare_args(),
    );
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.proof, "drafted");
    assert!(out.text.contains("prep-1"), "{}", out.text);
    assert!(
        out.text.contains("Nothing has been sent to GitHub"),
        "{}",
        out.text
    );
    assert!(
        out.text
            .contains("a.txt: changed, 2 lines before, 3 lines after"),
        "{}",
        out.text
    );
    assert!(out.text.contains("new.txt: added, 2 lines"), "{}", out.text);
    assert!(
        out.text.contains("old.txt: deleted, 1 line removed"),
        "{}",
        out.text
    );
    assert!(out.text.contains("Summary for approval:"), "{}", out.text);
    assert_eq!(http.write_call_count(), 0, "prepare made a write call");
    assert!(tools.prepared("prep-1").is_some());
}

#[test]
fn prepare_names_a_truncated_file_as_not_diffable() {
    let mut tools = GithubWriteTools::new(true);
    let mut http = ScriptedHttp::new();
    // 8100 copies of the letter a, base64 encoded in
    // groups of three: longer than the read path keeps.
    let big_body = json!({
        "name": "big.txt",
        "path": "big.txt",
        "type": "file",
        "encoding": "base64",
        "content": "YWFh".repeat(2700),
    });
    http.on("GET", &contents_url("big.txt"), &big_body.to_string());
    let args = json!({
        "owner": "octocat",
        "repo": "alpha",
        "base": "main",
        "branch": "fix-x",
        "title": "Replace the big file",
        "commit_message": "replace big",
        "changes": [{"path": "big.txt", "content": "small\n"}]
    });
    let out = tools.run(&http, API, TOKEN, "github_prepare_pull_request", &args);
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("big.txt: not diffable"), "{}", out.text);
    assert_eq!(http.write_call_count(), 0);
}

#[test]
fn push_without_a_grant_refuses_and_makes_no_calls() {
    let mut tools = prepared_tools();
    let http = push_http();
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert!(out.text.contains("no approval record"), "{}", out.text);
    assert!(http.calls().is_empty(), "a refused push made calls");
}

#[test]
fn push_with_a_wrong_stage_grant_refuses() {
    let mut tools = prepared_tools();
    let http = push_http();
    grant(
        &mut tools,
        "github_push_prepared",
        &push_args(),
        2,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert!(http.calls().is_empty());
}

#[test]
fn a_deny_record_is_not_a_grant() {
    let mut tools = prepared_tools();
    let http = ScriptedHttp::new();
    grant(
        &mut tools,
        "github_comment_issue",
        &comment_args(),
        0,
        Decision::Deny,
    );
    let out = tools.run(&http, API, TOKEN, "github_comment_issue", &comment_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert!(http.calls().is_empty());
}

#[test]
fn push_with_a_stage_one_grant_executes_in_order_and_consumes_the_grant() {
    let mut tools = prepared_tools();
    let http = push_http();
    grant(
        &mut tools,
        "github_push_prepared",
        &push_args(),
        1,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.proof, "executed");
    assert!(out.text.contains("Pushed branch fix-x"), "{}", out.text);
    assert!(out.text.contains("commit-del"), "{}", out.text);
    let calls_snapshot = http.calls();
    let methods: Vec<&str> = calls_snapshot
        .iter()
        .map(|call| call.method.as_str())
        .collect();
    assert_eq!(
        methods,
        ["GET", "GET", "POST", "GET", "PUT", "GET", "PUT", "GET", "DELETE"]
    );
    let calls = http.calls();
    assert!(calls[2].url.ends_with("/git/refs"), "{}", calls[2].url);
    assert!(
        calls[2].body.contains("refs/heads/fix-x"),
        "{}",
        calls[2].body
    );
    assert!(calls[2].body.contains("base111"), "{}", calls[2].body);
    // The a.txt update carries the current sha and the
    // base64 of the new content; the new.txt create
    // carries no sha.
    assert!(
        calls[4].body.contains("\"sha\":\"sha-a\""),
        "{}",
        calls[4].body
    );
    assert!(
        calls[4].body.contains("b25lCnR3bwp0aHJlZQo="),
        "{}",
        calls[4].body
    );
    assert!(!calls[6].body.contains("\"sha\""), "{}", calls[6].body);
    assert!(
        calls[8].body.contains("\"sha\":\"sha-old\""),
        "{}",
        calls[8].body
    );
    match &tools.prepared("prep-1").expect("stored").state {
        PreparedState::Pushed { branch, head_sha } => {
            assert_eq!(branch, "fix-x");
            assert_eq!(head_sha, "commit-del");
        }
        other => panic!("unexpected state {other:?}"),
    }
    // The grant is consumed: a second push with no new
    // approval refuses and makes no further calls.
    let calls_before = http.calls().len();
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert_eq!(http.calls().len(), calls_before);
}

#[test]
fn open_before_push_refuses() {
    let mut tools = prepared_tools();
    let http = ScriptedHttp::new();
    grant(
        &mut tools,
        "github_open_pull_request",
        &open_args(),
        2,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_open_pull_request", &open_args());
    assert!(out.is_error);
    assert!(out.text.contains("not been pushed yet"), "{}", out.text);
    assert!(http.calls().is_empty());
}

/// Push the standard change set and return the runner,
/// ready to open.
fn pushed_tools() -> GithubWriteTools {
    let mut tools = prepared_tools();
    let http = push_http();
    grant(
        &mut tools,
        "github_push_prepared",
        &push_args(),
        1,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(!out.is_error, "{}", out.text);
    tools
}

#[test]
fn open_with_a_stage_two_grant_posts_the_pr_as_a_draft_by_default() {
    let mut tools = pushed_tools();
    let mut http = ScriptedHttp::new();
    http.on(
        "POST",
        &format!("{API}/repos/octocat/alpha/pulls"),
        PULL_BODY,
    );
    grant(
        &mut tools,
        "github_open_pull_request",
        &open_args(),
        2,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_open_pull_request", &open_args());
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("https://github.com/octocat/alpha/pull/42"),
        "{}",
        out.text
    );
    assert!(out.text.contains("as a draft"), "{}", out.text);
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].body.contains("\"draft\":true"),
        "{}",
        calls[0].body
    );
    assert!(
        calls[0].body.contains("\"head\":\"fix-x\""),
        "{}",
        calls[0].body
    );
    assert!(
        calls[0].body.contains("\"base\":\"main\""),
        "{}",
        calls[0].body
    );
    match &tools.prepared("prep-1").expect("stored").state {
        PreparedState::Opened { pr_url, pr_number } => {
            assert_eq!(pr_url, "https://github.com/octocat/alpha/pull/42");
            assert_eq!(*pr_number, 42);
        }
        other => panic!("unexpected state {other:?}"),
    }
}

#[test]
fn open_honors_draft_false_when_the_approved_call_says_so() {
    let mut tools = pushed_tools();
    let mut http = ScriptedHttp::new();
    http.on(
        "POST",
        &format!("{API}/repos/octocat/alpha/pulls"),
        PULL_BODY,
    );
    let args = json!({
        "prepare_id": "prep-1",
        "summary": "Open a pull request for branch fix-x in octocat/alpha, ready for review.",
        "draft": false
    });
    grant(
        &mut tools,
        "github_open_pull_request",
        &args,
        2,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_open_pull_request", &args);
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("ready for review"), "{}", out.text);
    assert!(http.calls()[0].body.contains("\"draft\":false"));
}

#[test]
fn comment_without_a_grant_refuses_and_with_a_grant_posts() {
    let mut tools = GithubWriteTools::new(true);
    let mut http = ScriptedHttp::new();
    http.on(
        "POST",
        &format!("{API}/repos/octocat/alpha/issues/7/comments"),
        COMMENT_BODY,
    );
    let out = tools.run(&http, API, TOKEN, "github_comment_issue", &comment_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert!(http.calls().is_empty());
    grant(
        &mut tools,
        "github_comment_issue",
        &comment_args(),
        0,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_comment_issue", &comment_args());
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("issuecomment-99"), "{}", out.text);
    // The grant is consumed by the post.
    let out = tools.run(&http, API, TOKEN, "github_comment_issue", &comment_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert_eq!(http.calls().len(), 1);
}

#[test]
fn write_tools_are_absent_from_definitions_when_disabled() {
    let disabled = GithubWriteTools::new(false);
    let disabled_defs = disabled.definitions();
    let names: Vec<String> = disabled_defs
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|entry| entry["function"]["name"].as_str().map(str::to_string))
        .collect();
    assert_eq!(names.len(), 8);
    for name in WRITE_TOOL_NAMES {
        assert!(
            !names.iter().any(|offered| offered == name),
            "{name} offered while disabled"
        );
        assert!(is_github_write_tool(name));
    }
    let enabled = GithubWriteTools::new(true);
    let enabled_defs = enabled.definitions();
    let names: Vec<String> = enabled_defs
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|entry| entry["function"]["name"].as_str().map(str::to_string))
        .collect();
    assert_eq!(names.len(), 12);
    for name in WRITE_TOOL_NAMES {
        assert!(
            names.iter().any(|offered| offered == name),
            "{name} missing while enabled"
        );
    }
    // A call while disabled gets the honest not-enabled
    // text and makes no calls.
    let mut tools = GithubWriteTools::new(false);
    let http = ScriptedHttp::new();
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(out.is_error);
    assert_eq!(out.proof, "refused");
    assert_eq!(out.text, NOT_ENABLED_TEXT);
    assert!(http.calls().is_empty());
}

#[test]
fn an_http_failure_mid_push_stops_and_reports_the_file() {
    let mut tools = GithubWriteTools::new(true);
    let read_http = ScriptedHttp::new();
    let args = json!({
        "owner": "octocat",
        "repo": "alpha",
        "base": "main",
        "branch": "fix-x",
        "title": "Two files",
        "commit_message": "two files",
        "changes": [
            {"path": "f1.txt", "content": "first\n"},
            {"path": "f2.txt", "content": "second\n"}
        ]
    });
    let out = tools.run(&read_http, API, TOKEN, "github_prepare_pull_request", &args);
    assert!(!out.is_error, "{}", out.text);
    let mut http = ScriptedHttp::new();
    http.on(
        "GET",
        &format!("{API}/repos/octocat/alpha/git/ref/heads/fix-x"),
        BRANCH_REF_BODY,
    );
    http.on(
        "PUT",
        &branch_contents_url("f1.txt"),
        r#"{"content": {"path": "f1.txt"}, "commit": {"sha": "commit-f1"}}"#,
    );
    http.on_error(
        "PUT",
        &branch_contents_url("f2.txt"),
        "500 Internal Server Error",
    );
    grant(
        &mut tools,
        "github_push_prepared",
        &push_args(),
        1,
        Decision::Allow,
    );
    let out = tools.run(&http, API, TOKEN, "github_push_prepared", &push_args());
    assert!(out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Pushing stopped at f2.txt"),
        "{}",
        out.text
    );
    assert!(
        out.text
            .contains("Files already committed on branch fix-x: f1.txt"),
        "{}",
        out.text
    );
    assert!(out.text.contains("still marked not pushed"), "{}", out.text);
    assert_eq!(
        tools.prepared("prep-1").expect("stored").state,
        PreparedState::Prepared
    );
}

#[test]
fn tool_info_reports_the_write_tool_classes() {
    let prepare = write_tool_info("github_prepare_pull_request").expect("prepare info");
    assert_eq!(prepare.class, WriteToolClass::DraftIntent);
    assert_eq!(prepare.class.as_str(), "draft_intent");
    assert_eq!(prepare.family, "github");
    for name in [
        "github_push_prepared",
        "github_open_pull_request",
        "github_comment_issue",
    ] {
        let info = write_tool_info(name).expect("write info");
        assert_eq!(info.class, WriteToolClass::WorldActing, "{name}");
        assert_eq!(info.class.as_str(), "world_acting");
        assert_eq!(info.family, "github");
    }
    assert!(write_tool_info("github_read_file").is_none());
    assert!(write_tool_info("shell_run").is_none());
}
