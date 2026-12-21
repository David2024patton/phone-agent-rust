//! Read tool tests against a fake Http returning fixture
//! bodies in the shapes the GitLab API documents.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_gitlab::{is_gitlab_tool, run_read_tool, tool_definitions, NOT_CONNECTED_TEXT};
use serde_json::json;

const BASE: &str = "https://gitlab.com";
const TOKEN: &str = "glpat-test-token";

const PROJECTS_BODY: &str = r#"[
    {
        "id": 101,
        "name": "alpha",
        "path_with_namespace": "dpatton/alpha",
        "description": "Alpha project",
        "default_branch": "main",
        "visibility": "private"
    },
    {
        "id": 102,
        "name": "beta",
        "path_with_namespace": "group/beta",
        "description": null,
        "default_branch": "master",
        "visibility": "internal"
    }
]"#;

const TREE_BODY: &str = r#"[
    {"id": "a1", "name": "src", "type": "tree", "path": "src", "mode": "040000"},
    {"id": "b2", "name": "Cargo.toml", "type": "blob", "path": "Cargo.toml", "mode": "100644"}
]"#;

// The raw file endpoint returns the file text itself, with
// no JSON wrapper and no base64.
const FILE_BODY: &str = "hello from the file\nsecond line\n";

const ISSUES_BODY: &str = r#"[
    {
        "id": 501,
        "iid": 7,
        "project_id": 101,
        "title": "Crash on launch",
        "state": "opened",
        "author": {"id": 42, "username": "dpatton", "name": "David Patton"},
        "description": "It crashes every time I open it."
    },
    {
        "id": 502,
        "iid": 8,
        "project_id": 101,
        "title": "Add dark mode",
        "state": "opened",
        "author": {"id": 43, "username": "hubot", "name": "Hubot"}
    }
]"#;

const ISSUE_BODY: &str = r#"{
    "id": 501,
    "iid": 7,
    "project_id": 101,
    "title": "Crash on launch",
    "state": "opened",
    "author": {"id": 42, "username": "dpatton", "name": "David Patton"},
    "description": "It crashes every time I open it."
}"#;

const MERGE_REQUESTS_BODY: &str = r#"[
    {
        "id": 601,
        "iid": 12,
        "project_id": 101,
        "title": "Fix the crash",
        "state": "opened",
        "author": {"id": 43, "username": "hubot", "name": "Hubot"},
        "source_branch": "fix-crash",
        "target_branch": "main"
    }
]"#;

const MERGE_REQUEST_BODY: &str = r#"{
    "id": 601,
    "iid": 12,
    "project_id": 101,
    "title": "Fix the crash",
    "state": "opened",
    "author": {"id": 43, "username": "hubot", "name": "Hubot"},
    "description": "This stops the crash on launch.",
    "source_branch": "fix-crash",
    "target_branch": "main",
    "draft": false
}"#;

const PIPELINES_BODY: &str = r#"[
    {"id": 1001, "iid": 3, "project_id": 101, "ref": "main", "status": "success", "source": "push"},
    {"id": 1002, "iid": 4, "project_id": 101, "ref": "fix-crash", "status": "running", "source": "push"}
]"#;

fn run(
    http: &FakeHttp,
    name: &str,
    args: serde_json::Value,
) -> pa_connector_gitlab::ReadToolOutcome {
    run_read_tool(http, BASE, TOKEN, name, &args)
}

#[test]
fn tool_definitions_cover_the_eight_read_tools() {
    let defs = tool_definitions();
    let list = defs.as_array().expect("tools array");
    assert_eq!(list.len(), 8);
    for entry in list {
        let name = entry["function"]["name"].as_str().expect("tool name");
        assert!(is_gitlab_tool(name), "{name}");
        assert!(entry["function"]["description"].as_str().is_some());
        assert_eq!(entry["function"]["parameters"]["type"], "object");
    }
    assert!(!is_gitlab_tool("gitlab_list_projects"));
    assert!(!is_gitlab_tool("gitlab_delete_project"));
    assert!(!is_gitlab_tool("shell_run"));
}

#[test]
fn list_repos_formats_paths_and_default_branches() {
    let http = FakeHttp::with_body(PROJECTS_BODY);
    let out = run(&http, "gitlab_list_repos", json!({}));
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("dpatton/alpha"), "{}", out.text);
    assert!(out.text.contains("(default branch: main)"), "{}", out.text);
    assert!(out.text.contains("Alpha project"), "{}", out.text);
    assert!(out.text.contains("group/beta"), "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects?membership=true&per_page=30"
    );
    assert!(!out.text.contains(TOKEN), "token leaked: {}", out.text);
}

#[test]
fn list_files_formats_entries_and_encodes_the_project() {
    let http = FakeHttp::with_body(TREE_BODY);
    let out = run(
        &http,
        "gitlab_list_files",
        json!({"project": "dpatton/alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("src (dir)"), "{}", out.text);
    assert!(out.text.contains("Cargo.toml (file)"), "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects/dpatton%2Falpha/repository/tree"
    );
}

#[test]
fn list_files_passes_path_and_ref_as_query() {
    let http = FakeHttp::with_body(TREE_BODY);
    let out = run(
        &http,
        "gitlab_list_files",
        json!({"project": "101", "path": "src", "ref": "dev branch"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects/101/repository/tree?path=src&ref=dev%20branch"
    );
}

#[test]
fn read_file_returns_the_raw_text() {
    let http = FakeHttp::with_body(FILE_BODY);
    let out = run(
        &http,
        "gitlab_read_file",
        json!({"project": "dpatton/alpha", "path": "docs/hello.txt", "ref": "main"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("hello from the file"), "{}", out.text);
    assert!(out.text.contains("second line"), "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects/dpatton%2Falpha/repository/files/docs%2Fhello.txt/raw?ref=main"
    );
}

#[test]
fn read_file_falls_back_to_default_branch() {
    let http = FakeHttp::with_body(FILE_BODY);
    let out = run(
        &http,
        "gitlab_read_file",
        json!({"project": "101", "path": "README.md", "default_branch": "master"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(http.url().ends_with("/raw?ref=master"), "{}", http.url());
}

#[test]
fn read_file_without_a_ref_is_a_plain_error() {
    let http = FakeHttp::with_body(FILE_BODY);
    let out = run(
        &http,
        "gitlab_read_file",
        json!({"project": "101", "path": "README.md"}),
    );
    assert!(out.is_error);
    assert!(out.text.contains("ref is needed"), "{}", out.text);
}

#[test]
fn list_issues_formats_iid_title_and_author() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(
        &http,
        "gitlab_list_issues",
        json!({"project": "dpatton/alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("#7 Crash on launch (opened, by dpatton)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("#8 Add dark mode"), "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects/dpatton%2Falpha/issues?state=opened"
    );
}

#[test]
fn read_issue_formats_iid_title_and_description() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "gitlab_read_issue",
        json!({"project": "dpatton/alpha", "iid": 7}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Issue #7: Crash on launch (opened)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("It crashes every time"), "{}", out.text);
    assert!(http.url().ends_with("/issues/7"), "{}", http.url());
}

#[test]
fn list_merge_requests_formats_entries() {
    let http = FakeHttp::with_body(MERGE_REQUESTS_BODY);
    let out = run(
        &http,
        "gitlab_list_merge_requests",
        json!({"project": "dpatton/alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#12 Fix the crash"), "{}", out.text);
    assert_eq!(
        http.url(),
        "https://gitlab.com/api/v4/projects/dpatton%2Falpha/merge_requests?state=opened"
    );
}

#[test]
fn read_merge_request_formats_branches_and_description() {
    let http = FakeHttp::with_body(MERGE_REQUEST_BODY);
    let out = run(
        &http,
        "gitlab_read_merge_request",
        json!({"project": "dpatton/alpha", "iid": 12}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("Merge request #12: Fix the crash (opened)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("This stops the crash"), "{}", out.text);
    assert!(
        out.text.contains("Branch: fix-crash into main"),
        "{}",
        out.text
    );
    assert!(http.url().ends_with("/merge_requests/12"), "{}", http.url());
}

#[test]
fn list_pipelines_formats_ref_and_status() {
    let http = FakeHttp::with_body(PIPELINES_BODY);
    let out = run(
        &http,
        "gitlab_list_pipelines",
        json!({"project": "dpatton/alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#1001 on main (success)"), "{}", out.text);
    assert!(
        out.text.contains("#1002 on fix-crash (running)"),
        "{}",
        out.text
    );
    assert!(http.url().ends_with("/pipelines"), "{}", http.url());
}

#[test]
fn empty_token_is_the_not_connected_outcome() {
    let http = FakeHttp::with_body(PROJECTS_BODY);
    let out = run_read_tool(&http, BASE, "", "gitlab_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
}

#[test]
fn missing_project_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(&http, "gitlab_list_issues", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("project"), "{}", out.text);
}

#[test]
fn missing_iid_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "gitlab_read_issue",
        json!({"project": "dpatton/alpha"}),
    );
    assert!(out.is_error);
    assert!(out.text.contains("iid"), "{}", out.text);
}

#[test]
fn unknown_tool_is_an_error() {
    let http = FakeHttp::with_body(PROJECTS_BODY);
    let out = run(&http, "gitlab_delete_project", json!({}));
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
        let out = run(&http, "gitlab_list_repos", json!({}));
        assert!(out.is_error, "{failure}");
        assert!(out.text.contains(fragment), "{failure}: {}", out.text);
    }
}
