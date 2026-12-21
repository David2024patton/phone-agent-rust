//! Read tool tests against a fake Http returning fixture
//! bodies in the shapes the GitHub API documents.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_github::{is_github_tool, run_read_tool, tool_definitions, NOT_CONNECTED_TEXT};
use serde_json::json;

const API: &str = "https://api.github.com";
const TOKEN: &str = "gho_exampletoken";

const REPOS_BODY: &str = r#"[
    {
        "name": "alpha",
        "full_name": "octocat/alpha",
        "description": "Alpha project",
        "language": "Rust",
        "stargazers_count": 3,
        "updated_at": "2026-12-19T10:00:00Z"
    },
    {
        "name": "beta",
        "full_name": "octocat/beta",
        "description": null,
        "language": "Go",
        "stargazers_count": 0,
        "updated_at": "2026-12-18T10:00:00Z"
    }
]"#;

const FILES_BODY: &str = r#"[
    {"name": "src", "path": "src", "type": "dir", "size": 0},
    {"name": "Cargo.toml", "path": "Cargo.toml", "type": "file", "size": 210}
]"#;

// The content field is the base64 of
// "hello from the file\nsecond line\n", wrapped the way
// GitHub wraps it.
const FILE_BODY: &str = r#"{
    "name": "hello.txt",
    "path": "hello.txt",
    "type": "file",
    "size": 33,
    "encoding": "base64",
    "content": "aGVsbG8gZnJvbSB0aGUgZmlsZQpzZWNvbmQgbGluZQo=\n"
}"#;

const ISSUES_BODY: &str = r#"[
    {
        "number": 7,
        "title": "Crash on launch",
        "state": "open",
        "user": {"login": "octocat"}
    },
    {
        "number": 8,
        "title": "Add dark mode",
        "state": "open",
        "user": {"login": "hubot"},
        "pull_request": {"url": "https://api.github.com/repos/octocat/alpha/pulls/8"}
    }
]"#;

const ISSUE_BODY: &str = r#"{
    "number": 7,
    "title": "Crash on launch",
    "state": "open",
    "user": {"login": "octocat"},
    "body": "It crashes every time I open it."
}"#;

const PULLS_BODY: &str = r#"[
    {
        "number": 12,
        "title": "Fix the crash",
        "state": "open",
        "user": {"login": "hubot"}
    }
]"#;

const PULL_BODY: &str = r#"{
    "number": 12,
    "title": "Fix the crash",
    "state": "open",
    "user": {"login": "hubot"},
    "body": "This stops the crash on launch.",
    "draft": false,
    "merged": false
}"#;

const RUNS_BODY: &str = r#"{
    "total_count": 2,
    "workflow_runs": [
        {
            "id": 101,
            "name": "CI",
            "head_branch": "main",
            "status": "completed",
            "conclusion": "success"
        },
        {
            "id": 102,
            "name": "Lint",
            "head_branch": "fix-crash",
            "status": "in_progress",
            "conclusion": null
        }
    ]
}"#;

fn run(
    http: &FakeHttp,
    name: &str,
    args: serde_json::Value,
) -> pa_connector_github::ReadToolOutcome {
    run_read_tool(http, API, TOKEN, name, &args)
}

#[test]
fn tool_definitions_cover_the_eight_read_tools() {
    let defs = tool_definitions();
    let list = defs.as_array().expect("tools array");
    assert_eq!(list.len(), 8);
    for entry in list {
        let name = entry["function"]["name"].as_str().expect("tool name");
        assert!(is_github_tool(name), "{name}");
        assert!(entry["function"]["description"].as_str().is_some());
        assert_eq!(entry["function"]["parameters"]["type"], "object");
    }
    assert!(!is_github_tool("github_delete_repo"));
    assert!(!is_github_tool("shell_run"));
}

#[test]
fn list_repos_formats_names_and_facts() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "github_list_repos", json!({}));
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("octocat/alpha"), "{}", out.text);
    assert!(out.text.contains("Alpha project"), "{}", out.text);
    assert!(out.text.contains("octocat/beta"), "{}", out.text);
    assert!(
        http.url().contains("/user/repos?per_page=30&sort=updated"),
        "{}",
        http.url()
    );
}

#[test]
fn list_files_formats_entries() {
    let http = FakeHttp::with_body(FILES_BODY);
    let out = run(
        &http,
        "github_list_files",
        json!({"owner": "octocat", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("src (dir)"), "{}", out.text);
    assert!(
        out.text.contains("Cargo.toml (file, 210 bytes)"),
        "{}",
        out.text
    );
    assert!(http.url().ends_with("/contents"), "{}", http.url());
}

#[test]
fn read_file_decodes_base64() {
    let http = FakeHttp::with_body(FILE_BODY);
    let out = run(
        &http,
        "github_read_file",
        json!({"owner": "octocat", "repo": "alpha", "path": "hello.txt"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("hello from the file"), "{}", out.text);
    assert!(out.text.contains("second line"), "{}", out.text);
}

#[test]
fn list_issues_skips_pull_requests() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(
        &http,
        "github_list_issues",
        json!({"owner": "octocat", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#7 Crash on launch"), "{}", out.text);
    assert!(!out.text.contains("Add dark mode"), "{}", out.text);
    assert!(http.url().contains("/issues?state=open"), "{}", http.url());
}

#[test]
fn read_issue_formats_number_title_and_body() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "github_read_issue",
        json!({"owner": "octocat", "repo": "alpha", "number": 7}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Issue #7: Crash on launch (open)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("It crashes every time"), "{}", out.text);
    assert!(http.url().ends_with("/issues/7"), "{}", http.url());
}

#[test]
fn list_pull_requests_formats_entries() {
    let http = FakeHttp::with_body(PULLS_BODY);
    let out = run(
        &http,
        "github_list_pull_requests",
        json!({"owner": "octocat", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#12 Fix the crash"), "{}", out.text);
    assert!(http.url().contains("/pulls?state=open"), "{}", http.url());
}

#[test]
fn read_pull_request_formats_number_title_and_body() {
    let http = FakeHttp::with_body(PULL_BODY);
    let out = run(
        &http,
        "github_read_pull_request",
        json!({"owner": "octocat", "repo": "alpha", "number": 12}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Pull request #12: Fix the crash (open)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("This stops the crash"), "{}", out.text);
    assert!(http.url().ends_with("/pulls/12"), "{}", http.url());
}

#[test]
fn workflow_runs_format_status_and_result() {
    let http = FakeHttp::with_body(RUNS_BODY);
    let out = run(
        &http,
        "github_workflow_runs",
        json!({"owner": "octocat", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("CI on main (completed, success)"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("Lint on fix-crash (in_progress)"),
        "{}",
        out.text
    );
    assert!(
        http.url().contains("/actions/runs?per_page=10"),
        "{}",
        http.url()
    );
}

#[test]
fn empty_token_is_the_not_connected_outcome() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run_read_tool(&http, API, "", "github_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
}

#[test]
fn missing_owner_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(&http, "github_list_issues", json!({"repo": "alpha"}));
    assert!(out.is_error);
    assert!(out.text.contains("owner"), "{}", out.text);
}

#[test]
fn missing_number_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "github_read_issue",
        json!({"owner": "octocat", "repo": "alpha"}),
    );
    assert!(out.is_error);
    assert!(out.text.contains("number"), "{}", out.text);
}

#[test]
fn unknown_tool_is_an_error() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "github_delete_repo", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("read-only"), "{}", out.text);
}

#[test]
fn http_errors_map_to_plain_words() {
    for (failure, fragment) in [
        ("401 Unauthorized", "did not accept the saved sign-in"),
        ("404 Not Found", "could not find"),
        ("403 rate limit exceeded", "usage limit"),
    ] {
        let http = FakeHttp::with_error(failure);
        let out = run(&http, "github_list_repos", json!({}));
        assert!(out.is_error, "{failure}");
        assert!(out.text.contains(fragment), "{failure}: {}", out.text);
    }
}
