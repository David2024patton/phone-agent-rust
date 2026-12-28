//! Read tool tests against a fake Http returning fixture
//! bodies in the shapes the Bitbucket 2.0 API documents:
//! list replies in the `{values, pagelen, page, size}`
//! envelope, errors in the `{error: {message}}` envelope, and
//! file reads as raw text.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_bitbucket::{
    is_bitbucket_tool, run_read_tool, tool_definitions, NOT_CONNECTED_TEXT,
};
use serde_json::json;

const API: &str = "https://api.bitbucket.org/2.0";
const EMAIL: &str = "fake@example.com";
const TOKEN: &str = "fake-token-123";

const REPOS_BODY: &str = r#"{
    "values": [
        {"full_name": "fakews/alpha", "name": "alpha", "type": "repository"},
        {"full_name": "fakews/beta", "name": "beta", "type": "repository"}
    ],
    "pagelen": 30,
    "page": 1,
    "size": 2
}"#;

const FILES_BODY: &str = r#"{
    "values": [
        {"path": "src", "type": "commit_directory"},
        {"path": "Cargo.toml", "type": "blob", "size": 210}
    ],
    "pagelen": 30,
    "page": 1,
    "size": 2
}"#;

// The src endpoint answers a file read with the file's own
// text, not JSON.
const FILE_BODY: &str = "hello from the file\nsecond line\n";

const ISSUES_BODY: &str = r#"{
    "values": [
        {
            "id": 7,
            "title": "Crash on launch",
            "state": "new",
            "reporter": {"display_name": "Fake User"}
        },
        {
            "id": 8,
            "title": "Add dark mode",
            "state": "open",
            "reporter": {"display_name": "Other Fake"}
        }
    ],
    "pagelen": 30,
    "page": 1,
    "size": 2
}"#;

const ISSUE_BODY: &str = r#"{
    "id": 7,
    "title": "Crash on launch",
    "state": "new",
    "reporter": {"display_name": "Fake User"},
    "content": {"raw": "It crashes every time I open it.", "markup": "markdown"}
}"#;

// The shape Bitbucket sends when a repository has no issue
// tracker turned on.
const ISSUES_OFF_BODY: &str = r#"{
    "type": "error",
    "error": {"message": "Repository fakews/alpha does not have an issue tracker."}
}"#;

const PULLS_BODY: &str = r#"{
    "values": [
        {
            "id": 12,
            "title": "Fix the crash",
            "state": "OPEN",
            "author": {"display_name": "Other Fake"}
        }
    ],
    "pagelen": 30,
    "page": 1,
    "size": 1
}"#;

const PULL_BODY: &str = r#"{
    "id": 12,
    "title": "Fix the crash",
    "state": "OPEN",
    "author": {"display_name": "Other Fake"},
    "description": "This stops the crash on launch."
}"#;

const PIPELINES_BODY: &str = r#"{
    "values": [
        {
            "uuid": "{fake-uuid-1}",
            "state": {"name": "COMPLETED", "result": {"name": "SUCCESSFUL"}},
            "target": {"type": "pipeline_ref_target", "ref_name": "main"}
        },
        {
            "uuid": "{fake-uuid-2}",
            "state": {"name": "IN_PROGRESS"},
            "target": {"type": "pipeline_ref_target", "ref_name": "fix-crash"}
        }
    ],
    "pagelen": 30,
    "page": 1,
    "size": 2
}"#;

// The shape Bitbucket sends when pipelines are not turned on
// for a repository.
const PIPELINES_OFF_BODY: &str = r#"{
    "type": "error",
    "error": {"message": "Pipelines are not enabled for this repository."}
}"#;

const ERROR_BODY: &str = r#"{
    "type": "error",
    "error": {"message": "No such workspace."}
}"#;

fn run(
    http: &FakeHttp,
    name: &str,
    args: serde_json::Value,
) -> pa_connector_bitbucket::ReadToolOutcome {
    run_read_tool(http, API, EMAIL, TOKEN, name, &args)
}

#[test]
fn tool_definitions_cover_the_eight_read_tools() {
    let defs = tool_definitions();
    let list = defs.as_array().expect("tools array");
    assert_eq!(list.len(), 8);
    for entry in list {
        let name = entry["function"]["name"].as_str().expect("tool name");
        assert!(is_bitbucket_tool(name), "{name}");
        assert!(entry["function"]["description"].as_str().is_some());
        assert_eq!(entry["function"]["parameters"]["type"], "object");
    }
    assert!(!is_bitbucket_tool("bitbucket_delete_repo"));
    assert!(!is_bitbucket_tool("shell_run"));
}

#[test]
fn list_repos_formats_the_envelope_values() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "bitbucket_list_repos", json!({}));
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("fakews/alpha"), "{}", out.text);
    assert!(out.text.contains("fakews/beta"), "{}", out.text);
    assert!(
        http.url().contains("/repositories?role=member&pagelen=30"),
        "{}",
        http.url()
    );
    assert_eq!(http.basic_user(), EMAIL);
    assert!(!http.used_bearer());
}

#[test]
fn list_repos_error_reply_is_plain_words() {
    let http = FakeHttp::with_body(ERROR_BODY);
    let out = run(&http, "bitbucket_list_repos", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("No such workspace"), "{}", out.text);
    assert!(!out.text.contains("values"), "{}", out.text);
}

#[test]
fn list_files_defaults_to_the_main_branch_root() {
    let http = FakeHttp::with_body(FILES_BODY);
    let out = run(
        &http,
        "bitbucket_list_files",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("src (folder)"), "{}", out.text);
    assert!(
        out.text.contains("Cargo.toml (file, 210 bytes)"),
        "{}",
        out.text
    );
    assert!(http.url().ends_with("/src/main/"), "{}", http.url());
}

#[test]
fn list_files_uses_the_revision_and_path_given() {
    let http = FakeHttp::with_body(FILES_BODY);
    let out = run(
        &http,
        "bitbucket_list_files",
        json!({"workspace": "fakews", "repo": "alpha", "path": "src", "revision": "dev"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(http.url().ends_with("/src/dev/src"), "{}", http.url());
}

#[test]
fn read_file_returns_the_raw_text_body() {
    let http = FakeHttp::with_body(FILE_BODY);
    let out = run(
        &http,
        "bitbucket_read_file",
        json!({"workspace": "fakews", "repo": "alpha", "path": "hello.txt"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("hello from the file"), "{}", out.text);
    assert!(out.text.contains("second line"), "{}", out.text);
    assert!(
        http.url().ends_with("/src/main/hello.txt"),
        "{}",
        http.url()
    );
}

#[test]
fn read_file_returns_json_shaped_files_as_text() {
    // A file whose contents happen to be JSON still comes
    // back as the file text, never parsed.
    let http = FakeHttp::with_body("{\"enabled\": true}\n");
    let out = run(
        &http,
        "bitbucket_read_file",
        json!({"workspace": "fakews", "repo": "alpha", "path": "config.json"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("\"enabled\": true"), "{}", out.text);
}

#[test]
fn list_issues_formats_ids_and_titles() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(
        &http,
        "bitbucket_list_issues",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#7 Crash on launch"), "{}", out.text);
    assert!(out.text.contains("#8 Add dark mode"), "{}", out.text);
    assert!(http.url().contains("/issues?pagelen=30"), "{}", http.url());
}

#[test]
fn issues_off_is_answered_plainly_not_faked() {
    let http = FakeHttp::with_body(ISSUES_OFF_BODY);
    let out = run(
        &http,
        "bitbucket_list_issues",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(out.is_error);
    assert!(
        out.text.contains("no issue tracker turned on"),
        "{}",
        out.text
    );
    // Not dressed up as an empty list.
    assert!(
        !out.text.contains("No issues were returned"),
        "{}",
        out.text
    );
}

#[test]
fn read_issue_formats_id_title_and_body() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "bitbucket_read_issue",
        json!({"workspace": "fakews", "repo": "alpha", "id": 7}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Issue #7: Crash on launch (new)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("It crashes every time"), "{}", out.text);
    assert!(http.url().ends_with("/issues/7"), "{}", http.url());
}

#[test]
fn list_pull_requests_asks_for_open_ones() {
    let http = FakeHttp::with_body(PULLS_BODY);
    let out = run(
        &http,
        "bitbucket_list_pull_requests",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("#12 Fix the crash"), "{}", out.text);
    assert!(
        http.url().contains("/pullrequests?state=OPEN&pagelen=30"),
        "{}",
        http.url()
    );
}

#[test]
fn read_pull_request_formats_id_title_and_body() {
    let http = FakeHttp::with_body(PULL_BODY);
    let out = run(
        &http,
        "bitbucket_read_pull_request",
        json!({"workspace": "fakews", "repo": "alpha", "id": 12}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Pull request #12: Fix the crash (OPEN)"),
        "{}",
        out.text
    );
    assert!(out.text.contains("This stops the crash"), "{}", out.text);
    assert!(http.url().ends_with("/pullrequests/12"), "{}", http.url());
}

#[test]
fn list_pipelines_formats_state_and_branch() {
    let http = FakeHttp::with_body(PIPELINES_BODY);
    let out = run(
        &http,
        "bitbucket_list_pipelines",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("{fake-uuid-1} on main (COMPLETED, SUCCESSFUL)"),
        "{}",
        out.text
    );
    assert!(
        out.text
            .contains("{fake-uuid-2} on fix-crash (IN_PROGRESS)"),
        "{}",
        out.text
    );
    assert!(
        http.url().contains("/pipelines?pagelen=30"),
        "{}",
        http.url()
    );
}

#[test]
fn pipelines_off_is_answered_plainly() {
    let http = FakeHttp::with_body(PIPELINES_OFF_BODY);
    let out = run(
        &http,
        "bitbucket_list_pipelines",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(out.is_error);
    assert!(
        out.text.contains("Pipelines are not turned on"),
        "{}",
        out.text
    );
}

#[test]
fn empty_pair_is_the_not_connected_outcome() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run_read_tool(&http, API, "", TOKEN, "bitbucket_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
    let out = run_read_tool(&http, API, EMAIL, "", "bitbucket_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
}

#[test]
fn missing_workspace_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUES_BODY);
    let out = run(&http, "bitbucket_list_issues", json!({"repo": "alpha"}));
    assert!(out.is_error);
    assert!(out.text.contains("workspace"), "{}", out.text);
}

#[test]
fn missing_id_is_a_plain_error() {
    let http = FakeHttp::with_body(ISSUE_BODY);
    let out = run(
        &http,
        "bitbucket_read_issue",
        json!({"workspace": "fakews", "repo": "alpha"}),
    );
    assert!(out.is_error);
    assert!(out.text.contains("id"), "{}", out.text);
}

#[test]
fn unknown_tool_is_an_error() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "bitbucket_delete_repo", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("read-only"), "{}", out.text);
}

#[test]
fn http_errors_map_to_plain_words() {
    for (failure, fragment) in [
        (
            "401 Unauthorized",
            "did not accept the saved email and API token",
        ),
        ("404 Not Found", "could not find"),
        ("429 Too Many Requests", "usage limit"),
    ] {
        let http = FakeHttp::with_error(failure);
        let out = run(&http, "bitbucket_list_repos", json!({}));
        assert!(out.is_error, "{failure}");
        assert!(out.text.contains(fragment), "{failure}: {}", out.text);
        // The token never appears in an outcome.
        assert!(!out.text.contains(TOKEN), "{failure}: {}", out.text);
    }
}
