//! Door tool tests (0.36.95, KG38) against a stub Http
//! door: every proof is fixture proof through the crate's
//! Http trait, like the read and write tool tests. No live
//! GitHub call happens anywhere in this file.
//!
//! The fixture token below is a made-up example. It is
//! not a real credential, and a test below pins that it
//! never appears in any door output.

use std::cell::RefCell;

use pa_approvals::{payload_fingerprint, ApprovalRecord, Decision};
use pa_connector_github::{
    api_tool_definitions, is_github_api_tool, ApiDoorConfig, GithubApiDoor, Http,
    DELETE_REFUSED_TEXT,
};
use serde_json::{json, Value};

const API: &str = "https://api.github.com";
const TOKEN: &str = "<redacted>";

/// A stub door: records every request (method, url, body)
/// and answers with one canned body per method.
struct StubHttp {
    body: String,
    calls: RefCell<Vec<(String, String, Option<Value>)>>,
}

impl StubHttp {
    fn new(body: &str) -> Self {
        StubHttp {
            body: body.to_string(),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.borrow().len()
    }

    fn last_call(&self) -> (String, String, Option<Value>) {
        self.calls.borrow().last().cloned().unwrap()
    }
}

impl Http for StubHttp {
    fn get(&self, url: &str, _bearer: Option<&str>) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(("GET".to_string(), url.to_string(), None));
        Ok(self.body.clone())
    }

    fn post_form(&self, _url: &str, _fields: &[(String, String)]) -> Result<String, String> {
        Ok(self.body.clone())
    }

    fn request_json(
        &self,
        method: &str,
        url: &str,
        _bearer: Option<&str>,
        body: Option<&Value>,
    ) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push((method.to_string(), url.to_string(), body.cloned()));
        Ok(self.body.clone())
    }
}

fn door(writes_enabled: bool) -> GithubApiDoor {
    GithubApiDoor::new(ApiDoorConfig::default(), true, writes_enabled)
}

fn grant_for(args: &Value) -> ApprovalRecord {
    let (payload_hash, recipient) = payload_fingerprint("github_api", args);
    ApprovalRecord {
        id: "gh-test-1".to_string(),
        tool: "github_api".to_string(),
        stage: pa_connector_github::API_WRITE_STAGE,
        payload_hash,
        recipient,
        decision: Decision::Allow,
        rung: 1,
        at_unix: 1_700_000_000,
    }
}

#[test]
fn definitions_carry_both_tools() {
    let defs = api_tool_definitions();
    let names: Vec<&str> = defs
        .as_array()
        .unwrap()
        .iter()
        .map(|def| def["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["github_api", "github_search"]);
    assert!(is_github_api_tool("github_api"));
    assert!(is_github_api_tool("github_search"));
    assert!(!is_github_api_tool("github_list_repos"));
}

#[test]
fn delete_is_refused_with_no_http_call() {
    let http = StubHttp::new("{}");
    let mut door = door(true);
    door.note_approval(grant_for(&json!({
        "method": "DELETE",
        "path": "/repos/octocat/alpha"
    })));
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "method": "DELETE", "path": "/repos/octocat/alpha" }),
    );
    assert!(outcome.is_error);
    assert_eq!(outcome.proof, "refused");
    assert_eq!(outcome.text, DELETE_REFUSED_TEXT);
    assert_eq!(http.call_count(), 0);
}

#[test]
fn delete_is_refused_even_when_settings_list_it() {
    let mut config = ApiDoorConfig::default();
    config.allowed_methods.push("DELETE".to_string());
    let http = StubHttp::new("{}");
    let mut door = GithubApiDoor::new(config, true, true);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "method": "delete", "path": "/repos/octocat/alpha" }),
    );
    assert!(outcome.is_error);
    assert_eq!(outcome.text, DELETE_REFUSED_TEXT);
    assert_eq!(http.call_count(), 0);
}

#[test]
fn write_without_grant_is_refused_with_no_http_call() {
    let http = StubHttp::new("{}");
    let mut door = door(true);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({
            "method": "POST",
            "path": "/repos/octocat/alpha/issues",
            "body": { "title": "A bug" }
        }),
    );
    assert!(outcome.is_error);
    assert_eq!(outcome.proof, "refused");
    assert!(outcome.text.contains("no approval record"));
    assert_eq!(http.call_count(), 0);
}

#[test]
fn write_with_grant_runs_once_and_consumes_the_grant() {
    let http = StubHttp::new(r#"{"number": 7, "title": "A bug"}"#);
    let mut door = door(true);
    let args = json!({
        "method": "POST",
        "path": "/repos/octocat/alpha/issues",
        "body": { "title": "A bug" }
    });
    door.note_approval(grant_for(&args));
    let outcome = door.run(&http, API, TOKEN, "github_api", &args);
    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.proof, "executed");
    assert!(outcome
        .text
        .contains("GitHub API POST /repos/octocat/alpha/issues"));
    assert!(outcome.text.contains("\"number\": 7"));
    assert!(!outcome.text.contains(TOKEN));
    let (method, url, body) = http.last_call();
    assert_eq!(method, "POST");
    assert_eq!(url, "https://api.github.com/repos/octocat/alpha/issues");
    assert_eq!(body, Some(json!({ "title": "A bug" })));
    // The grant bought exactly one execution.
    let second = door.run(&http, API, TOKEN, "github_api", &args);
    assert!(second.is_error);
    assert_eq!(second.proof, "refused");
    assert_eq!(http.call_count(), 1);
}

#[test]
fn write_with_writes_switched_off_is_refused_even_with_a_grant() {
    let http = StubHttp::new("{}");
    let mut door = door(false);
    let args = json!({
        "method": "PUT",
        "path": "/repos/octocat/alpha/contents/a.txt",
        "body": { "message": "x", "content": "eA==" }
    });
    door.note_approval(grant_for(&args));
    let outcome = door.run(&http, API, TOKEN, "github_api", &args);
    assert!(outcome.is_error);
    assert_eq!(outcome.proof, "refused");
    assert!(outcome.text.contains("write tools are not enabled"));
    assert_eq!(http.call_count(), 0);
}

#[test]
fn unlisted_method_is_refused() {
    let http = StubHttp::new("{}");
    let mut door = door(true);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "method": "HEAD", "path": "/repos/octocat/alpha" }),
    );
    assert!(outcome.is_error);
    assert_eq!(outcome.proof, "refused");
    assert_eq!(http.call_count(), 0);
}

#[test]
fn read_against_the_stub_is_shaped_and_capped() {
    let mut config = ApiDoorConfig::default();
    config.max_output_chars = 60;
    let http = StubHttp::new(
        r#"{"full_name": "octocat/alpha", "stargazers_count": 42, "description": "a long enough description to push the pretty reply past the cap"}"#,
    );
    let mut door = GithubApiDoor::new(config, true, false);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "path": "/repos/octocat/alpha" }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome
        .text
        .starts_with("GitHub API GET /repos/octocat/alpha (connected account)"));
    assert!(outcome.text.contains("[truncated at 60 characters]"));
    assert!(!outcome.text.contains(TOKEN));
    let (method, url, _) = http.last_call();
    assert_eq!(method, "GET");
    assert_eq!(url, "https://api.github.com/repos/octocat/alpha");
}

#[test]
fn read_accepts_a_full_url_on_the_api_host() {
    let http = StubHttp::new(r#"{"login": "octocat"}"#);
    let mut door = door(false);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "path": "https://api.github.com/users/octocat" }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    let (_, url, _) = http.last_call();
    assert_eq!(url, "https://api.github.com/users/octocat");
}

#[test]
fn foreign_host_and_dot_segments_are_refused() {
    let http = StubHttp::new("{}");
    let mut door = door(false);
    let foreign = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "path": "https://example.com/repos/octocat/alpha" }),
    );
    assert!(foreign.is_error);
    assert_eq!(foreign.proof, "refused");
    let dotted = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "path": "/repos/octocat/../alpha" }),
    );
    assert!(dotted.is_error);
    assert_eq!(dotted.proof, "refused");
    assert_eq!(http.call_count(), 0);
}

#[test]
fn get_with_a_body_does_not_run() {
    let http = StubHttp::new("{}");
    let mut door = door(true);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_api",
        &json!({ "path": "/repos/octocat/alpha", "body": { "x": 1 } }),
    );
    assert!(outcome.is_error);
    assert_eq!(http.call_count(), 0);
}

#[test]
fn door_switched_off_refuses_reads_and_search() {
    let http = StubHttp::new("{}");
    let mut door = GithubApiDoor::new(ApiDoorConfig::default(), false, false);
    let read = door.run(&http, API, TOKEN, "github_api", &json!({ "path": "/user" }));
    assert!(read.is_error);
    assert_eq!(read.proof, "refused");
    let search = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "alpha" }),
    );
    assert!(search.is_error);
    assert_eq!(http.call_count(), 0);
}

#[test]
fn no_token_is_the_not_connected_text() {
    let http = StubHttp::new("{}");
    let mut door = door(false);
    let outcome = door.run(&http, API, "", "github_api", &json!({ "path": "/user" }));
    assert!(outcome.is_error);
    assert!(outcome.text.contains("GitHub is not connected yet"));
    assert_eq!(http.call_count(), 0);
}

const SEARCH_REPOS_BODY: &str = r#"{
    "total_count": 2,
    "items": [
        {
            "full_name": "octocat/alpha",
            "private": false,
            "stargazers_count": 42,
            "language": "Rust",
            "description": "The alpha repo",
            "html_url": "https://github.com/octocat/alpha"
        },
        {
            "full_name": "octocat/beta",
            "private": true,
            "archived": true,
            "stargazers_count": 3,
            "language": "Go",
            "description": null,
            "html_url": "https://github.com/octocat/beta"
        }
    ]
}"#;

#[test]
fn search_repositories_are_shaped() {
    let http = StubHttp::new(SEARCH_REPOS_BODY);
    let mut door = door(false);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "alpha language:rust" }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome
        .text
        .starts_with("2 results for \"alpha language:rust\" (repositories, showing 2):"));
    assert!(outcome.text.contains("1. octocat/alpha · 42 stars · Rust"));
    assert!(outcome
        .text
        .contains("2. octocat/beta (private) (archived) · 3 stars · Go"));
    assert!(!outcome.text.contains(TOKEN));
    let (method, url, _) = http.last_call();
    assert_eq!(method, "GET");
    assert_eq!(
        url,
        "https://api.github.com/search/repositories?q=alpha%20language%3Arust&per_page=10"
    );
}

#[test]
fn search_issues_lines_name_pull_requests() {
    let body = r#"{
        "total_count": 1,
        "items": [
            {
                "repository_url": "https://api.github.com/repos/octocat/alpha",
                "number": 9,
                "pull_request": { "url": "https://api.github.com/repos/octocat/alpha/pulls/9" },
                "state": "open",
                "title": "Fix the crash",
                "html_url": "https://github.com/octocat/alpha/pull/9"
            }
        ]
    }"#;
    let http = StubHttp::new(body);
    let mut door = door(false);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "crash", "kind": "issues", "limit": 5 }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome
        .text
        .contains("1. octocat/alpha#9 · pull request · open"));
    let (_, url, _) = http.last_call();
    assert!(url.ends_with("per_page=5"), "{url}");
}

#[test]
fn search_rejects_an_unlisted_kind_and_clamps_the_limit() {
    let http = StubHttp::new(SEARCH_REPOS_BODY);
    let mut door = door(false);
    let bad = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "alpha", "kind": "gists" }),
    );
    assert!(bad.is_error);
    assert!(bad
        .text
        .contains("Use kind repositories, code, issues, commits, or users."));
    let clamped = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "alpha", "limit": 500 }),
    );
    assert!(!clamped.is_error, "{}", clamped.text);
    let (_, url, _) = http.last_call();
    assert!(url.ends_with("per_page=30"), "{url}");
}

#[test]
fn search_with_no_matches_says_so() {
    let http = StubHttp::new(r#"{"total_count": 0, "items": []}"#);
    let mut door = door(false);
    let outcome = door.run(
        &http,
        API,
        TOKEN,
        "github_search",
        &json!({ "query": "nothingmatches" }),
    );
    assert!(!outcome.is_error);
    assert_eq!(
        outcome.text,
        "No GitHub repositories matched \"nothingmatches\"."
    );
}
