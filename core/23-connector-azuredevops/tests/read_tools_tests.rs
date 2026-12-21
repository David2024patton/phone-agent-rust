//! Read tool tests against a fake Http returning fixture
//! bodies in the shapes the Azure DevOps API documents,
//! including the `{count, value}` list envelope.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_azuredevops::{
    is_azure_tool, run_read_tool, tool_definitions, NOT_CONNECTED_TEXT,
};
use serde_json::json;

/// The effective base for a fake organization.
const BASE: &str = "https://dev.azure.com/fake-org";
const VERSION: &str = "7.1";
const PAT: &str = "fake-pat-123";

const REPOS_BODY: &str = r#"{
    "count": 2,
    "value": [
        {
            "name": "alpha",
            "project": {"name": "FakeProject"},
            "defaultBranch": "refs/heads/main"
        },
        {
            "name": "beta",
            "project": {"name": "FakeProject"},
            "defaultBranch": "refs/heads/develop"
        }
    ]
}"#;

const FILES_BODY: &str = r#"{
    "count": 2,
    "value": [
        {"path": "/src", "isFolder": true},
        {"path": "/src/main.rs", "isFolder": false}
    ]
}"#;

const FILE_BODY: &str = r#"{
    "path": "/hello.txt",
    "isFolder": false,
    "content": "hello from the file\nsecond line\n"
}"#;

const WIQL_BODY: &str = r#"{
    "queryType": "flat",
    "workItems": [
        {"id": 101, "url": "https://dev.azure.com/fake-org/_apis/wit/workItems/101"},
        {"id": 102, "url": "https://dev.azure.com/fake-org/_apis/wit/workItems/102"}
    ]
}"#;

const WORK_ITEMS_BODY: &str = r#"{
    "count": 2,
    "value": [
        {
            "id": 101,
            "fields": {
                "System.Title": "Crash on launch",
                "System.State": "Active",
                "System.WorkItemType": "Bug"
            }
        },
        {
            "id": 102,
            "fields": {
                "System.Title": "Add dark mode",
                "System.State": "New",
                "System.WorkItemType": "Task"
            }
        }
    ]
}"#;

const EMPTY_WIQL_BODY: &str = r#"{"queryType": "flat", "workItems": []}"#;

const WORK_ITEM_BODY: &str = r#"{
    "id": 101,
    "fields": {
        "System.Title": "Crash on launch",
        "System.State": "Active",
        "System.WorkItemType": "Bug",
        "System.Description": "<p>The app <b>crashes</b> every time I open it.</p>"
    }
}"#;

const PULLS_BODY: &str = r#"{
    "count": 1,
    "value": [
        {
            "pullRequestId": 12,
            "title": "Fix the crash",
            "status": "active",
            "repository": {"name": "alpha"},
            "createdBy": {"displayName": "Fake Person"}
        }
    ]
}"#;

const PULL_BODY: &str = r#"{
    "pullRequestId": 12,
    "title": "Fix the crash",
    "status": "active",
    "repository": {"name": "alpha"},
    "createdBy": {"displayName": "Fake Person"},
    "sourceRefName": "refs/heads/fix-crash",
    "targetRefName": "refs/heads/main",
    "description": "This stops the crash on launch."
}"#;

const PIPELINES_BODY: &str = r#"{
    "count": 2,
    "value": [
        {"name": "alpha-ci", "folder": "\\"},
        {"name": "alpha-release", "folder": "\\releases"}
    ]
}"#;

fn run(
    http: &FakeHttp,
    name: &str,
    args: serde_json::Value,
) -> pa_connector_azuredevops::ReadToolOutcome {
    run_read_tool(http, BASE, PAT, VERSION, name, &args)
}

#[test]
fn tool_definitions_cover_the_eight_read_tools() {
    let defs = tool_definitions();
    let list = defs.as_array().expect("tools array");
    assert_eq!(list.len(), 8);
    for entry in list {
        let name = entry["function"]["name"].as_str().expect("tool name");
        assert!(is_azure_tool(name), "{name}");
        assert!(entry["function"]["description"].as_str().is_some());
        assert_eq!(entry["function"]["parameters"]["type"], "object");
    }
    assert!(!is_azure_tool("azure_delete_repo"));
    assert!(!is_azure_tool("shell_run"));
}

#[test]
fn list_repos_formats_names_project_and_branch() {
    let http = FakeHttp::with_get_body(REPOS_BODY);
    let out = run(&http, "azure_list_repos", json!({}));
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("alpha"), "{}", out.text);
    assert!(out.text.contains("project FakeProject"), "{}", out.text);
    assert!(out.text.contains("refs/heads/main"), "{}", out.text);
    assert!(out.text.contains("beta"), "{}", out.text);
    assert!(
        http.get_url()
            .ends_with("/_apis/git/repositories?api-version=7.1"),
        "{}",
        http.get_url()
    );
    assert!(!out.text.contains(PAT), "{}", out.text);
}

#[test]
fn list_files_formats_entries_and_defaults_to_root() {
    let http = FakeHttp::with_get_body(FILES_BODY);
    let out = run(
        &http,
        "azure_list_files",
        json!({"project": "FakeProject", "repo": "alpha"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("/src (folder)"), "{}", out.text);
    assert!(out.text.contains("/src/main.rs (file)"), "{}", out.text);
    let url = http.get_url();
    assert!(url.contains("path=/&recursionLevel=OneLevel"), "{url}");
    assert!(url.contains("&api-version=7.1"), "{url}");
}

#[test]
fn read_file_returns_the_content() {
    let http = FakeHttp::with_get_body(FILE_BODY);
    let out = run(
        &http,
        "azure_read_file",
        json!({"project": "FakeProject", "repo": "alpha", "path": "/hello.txt"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("hello from the file"), "{}", out.text);
    assert!(out.text.contains("second line"), "{}", out.text);
    assert!(
        http.get_url().contains("includeContent=true"),
        "{}",
        http.get_url()
    );
}

#[test]
fn list_issues_runs_the_two_step_work_item_flow() {
    let http = FakeHttp::with_bodies(WORK_ITEMS_BODY, WIQL_BODY);
    let out = run(
        &http,
        "azure_list_issues",
        json!({"project": "FakeProject"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("#101 Crash on launch (Active, Bug)"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("#102 Add dark mode (New, Task)"),
        "{}",
        out.text
    );
    // Step one was the WIQL POST against the project.
    let post_url = http.post_url();
    assert!(
        post_url.contains("/FakeProject/_apis/wit/wiql?api-version=7.1"),
        "{post_url}"
    );
    assert!(
        http.post_body().contains("System.ChangedDate"),
        "{}",
        http.post_body()
    );
    // Step two was the batch GET with the ids from step one.
    let get_url = http.get_url();
    assert!(
        get_url.contains("/_apis/wit/workitems?ids=101,102"),
        "{get_url}"
    );
    assert!(
        get_url.contains("fields=System.Title,System.State,System.WorkItemType"),
        "{get_url}"
    );
    assert!(!out.text.contains(PAT), "{}", out.text);
}

#[test]
fn list_issues_with_no_work_items_says_so() {
    let http = FakeHttp::with_bodies(WORK_ITEMS_BODY, EMPTY_WIQL_BODY);
    let out = run(
        &http,
        "azure_list_issues",
        json!({"project": "FakeProject"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("The project FakeProject has no work items."),
        "{}",
        out.text
    );
    // No batch call was made.
    assert!(http.get_url().is_empty(), "{}", http.get_url());
}

#[test]
fn list_issues_without_a_project_is_a_plain_error() {
    let http = FakeHttp::with_bodies(WORK_ITEMS_BODY, WIQL_BODY);
    let out = run(&http, "azure_list_issues", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("project"), "{}", out.text);
}

#[test]
fn read_issue_strips_the_description_html() {
    let http = FakeHttp::with_get_body(WORK_ITEM_BODY);
    let out = run(&http, "azure_read_issue", json!({"id": 101}));
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("Work item #101: Crash on launch (Active, Bug)"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("The app crashes every time I open it."),
        "{}",
        out.text
    );
    assert!(!out.text.contains("<p>"), "{}", out.text);
    assert!(
        http.get_url()
            .ends_with("/_apis/wit/workitems/101?api-version=7.1"),
        "{}",
        http.get_url()
    );
}

#[test]
fn list_pull_requests_formats_entries() {
    let http = FakeHttp::with_get_body(PULLS_BODY);
    let out = run(&http, "azure_list_pull_requests", json!({}));
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text
            .contains("#12 Fix the crash (active), in alpha, by Fake Person"),
        "{}",
        out.text
    );
    assert!(
        http.get_url()
            .ends_with("/_apis/git/pullrequests?api-version=7.1"),
        "{}",
        http.get_url()
    );
}

#[test]
fn read_pull_request_formats_facts_and_branches() {
    let http = FakeHttp::with_get_body(PULL_BODY);
    let out = run(&http, "azure_read_pull_request", json!({"id": 12}));
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("#12 Fix the crash (active)"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("Merges fix-crash into main"),
        "{}",
        out.text
    );
    assert!(out.text.contains("This stops the crash"), "{}", out.text);
    assert!(
        http.get_url()
            .ends_with("/_apis/git/pullrequests/12?api-version=7.1"),
        "{}",
        http.get_url()
    );
}

#[test]
fn list_pipelines_formats_names_and_folders() {
    let http = FakeHttp::with_get_body(PIPELINES_BODY);
    let out = run(
        &http,
        "azure_list_pipelines",
        json!({"project": "FakeProject"}),
    );
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("alpha-ci"), "{}", out.text);
    assert!(
        out.text.contains("alpha-release (\\releases)"),
        "{}",
        out.text
    );
    assert!(
        http.get_url()
            .ends_with("/FakeProject/_apis/pipelines?api-version=7.1"),
        "{}",
        http.get_url()
    );
}

#[test]
fn list_pipelines_without_a_project_is_a_plain_error() {
    let http = FakeHttp::with_get_body(PIPELINES_BODY);
    let out = run(&http, "azure_list_pipelines", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("project"), "{}", out.text);
}

#[test]
fn empty_token_is_the_not_connected_outcome() {
    let http = FakeHttp::with_get_body(REPOS_BODY);
    let out = run_read_tool(&http, BASE, "", VERSION, "azure_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
}

#[test]
fn missing_repo_is_a_plain_error() {
    let http = FakeHttp::with_get_body(FILES_BODY);
    let out = run(&http, "azure_list_files", json!({"project": "FakeProject"}));
    assert!(out.is_error);
    assert!(out.text.contains("repo"), "{}", out.text);
}

#[test]
fn missing_id_is_a_plain_error() {
    let http = FakeHttp::with_get_body(WORK_ITEM_BODY);
    let out = run(&http, "azure_read_issue", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("id"), "{}", out.text);
}

#[test]
fn unknown_tool_is_an_error() {
    let http = FakeHttp::with_get_body(REPOS_BODY);
    let out = run(&http, "azure_delete_repo", json!({}));
    assert!(out.is_error);
    assert!(out.text.contains("read-only"), "{}", out.text);
}

#[test]
fn http_errors_map_to_plain_words_and_never_carry_the_pat() {
    for (failure, fragment) in [
        (
            "401 Unauthorized",
            "did not accept the saved personal access token",
        ),
        ("404 Not Found", "could not find"),
        ("403 Forbidden", "refused that call"),
    ] {
        let http = FakeHttp::with_error(failure);
        let out = run(&http, "azure_list_repos", json!({}));
        assert!(out.is_error, "{failure}");
        assert!(out.text.contains(fragment), "{failure}: {}", out.text);
        assert!(!out.text.contains(PAT), "{failure}: {}", out.text);
    }
}
