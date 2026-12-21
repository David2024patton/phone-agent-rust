//! Read tool tests against a fake Http returning fixture
//! bodies in the shapes SourceHut's GraphQL APIs document.
//! All fixture values are obviously fake.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_sourcehut::{
    is_sourcehut_tool, run_read_tool, tool_definitions, NOT_CONNECTED_TEXT,
};
use serde_json::json;

const META: &str = "https://meta.sr.ht/query";
const GIT: &str = "https://git.sr.ht/query";
const TOKEN: &str = "fake-sourcehut-token-for-tests-only";

const PROFILE_BODY: &str = r#"{
    "data": {
        "me": {"id": 4242, "canonicalName": "~fakeuser"}
    }
}"#;

const PROFILE_ERRORS_BODY: &str = r#"{
    "errors": [{"message": "fake GraphQL problem for tests"}]
}"#;

const REPOS_BODY: &str = r#"{
    "data": {
        "me": {
            "repositories": {
                "results": [
                    {
                        "name": "fake-alpha",
                        "description": "A fake first repository",
                        "visibility": "PUBLIC"
                    },
                    {
                        "name": "fake-beta",
                        "description": null,
                        "visibility": "PRIVATE"
                    }
                ]
            }
        }
    }
}"#;

const REPOS_EMPTY_BODY: &str = r#"{
    "data": {
        "me": {
            "repositories": {"results": []}
        }
    }
}"#;

const REPOS_ERRORS_BODY: &str = r#"{
    "errors": [{"message": "fake git query problem for tests"}]
}"#;

fn run(http: &FakeHttp, name: &str) -> pa_connector_sourcehut::ReadToolOutcome {
    run_read_tool(http, META, GIT, TOKEN, name, &json!({}))
}

#[test]
fn tool_definitions_cover_the_two_read_tools() {
    let defs = tool_definitions();
    let list = defs.as_array().expect("tools array");
    assert_eq!(list.len(), 2);
    for entry in list {
        let name = entry["function"]["name"].as_str().expect("tool name");
        assert!(is_sourcehut_tool(name), "{name}");
        assert!(entry["function"]["description"].as_str().is_some());
        assert_eq!(entry["function"]["parameters"]["type"], "object");
    }
    assert!(!is_sourcehut_tool("sourcehut_list_issues"));
    assert!(!is_sourcehut_tool("sourcehut_delete_repo"));
    assert!(!is_sourcehut_tool("shell_run"));
}

#[test]
fn profile_formats_canonical_name_and_id() {
    let http = FakeHttp::with_body(PROFILE_BODY);
    let out = run(&http, "sourcehut_profile");
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("~fakeuser"), "{}", out.text);
    assert!(out.text.contains("4242"), "{}", out.text);
    assert_eq!(http.url(), META);
    assert!(
        http.sent_body().contains("canonicalName"),
        "{}",
        http.sent_body()
    );
    // The token is a credential, never part of tool output.
    assert!(!out.text.contains(TOKEN), "{}", out.text);
}

#[test]
fn profile_graphql_errors_reply_surfaces_the_first_message() {
    let http = FakeHttp::with_body(PROFILE_ERRORS_BODY);
    let out = run(&http, "sourcehut_profile");
    assert!(out.is_error);
    assert!(
        out.text.contains("fake GraphQL problem for tests"),
        "{}",
        out.text
    );
}

#[test]
fn list_repos_formats_two_entries() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "sourcehut_list_repos");
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("fake-alpha"), "{}", out.text);
    assert!(out.text.contains("A fake first repository"), "{}", out.text);
    assert!(out.text.contains("PUBLIC"), "{}", out.text);
    assert!(out.text.contains("fake-beta"), "{}", out.text);
    assert!(out.text.contains("PRIVATE"), "{}", out.text);
    assert_eq!(http.url(), GIT);
    assert_eq!(http.bearer(), TOKEN);
    assert!(
        http.sent_body().contains("repositories"),
        "{}",
        http.sent_body()
    );
}

#[test]
fn list_repos_empty_says_no_repositories_visible() {
    let http = FakeHttp::with_body(REPOS_EMPTY_BODY);
    let out = run(&http, "sourcehut_list_repos");
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("no git repositories visible"),
        "{}",
        out.text
    );
}

#[test]
fn list_repos_graphql_errors_reply_surfaces_the_first_message() {
    let http = FakeHttp::with_body(REPOS_ERRORS_BODY);
    let out = run(&http, "sourcehut_list_repos");
    assert!(out.is_error);
    assert!(
        out.text.contains("fake git query problem for tests"),
        "{}",
        out.text
    );
}

#[test]
fn transport_401_is_a_plain_error() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let out = run(&http, "sourcehut_list_repos");
    assert!(out.is_error);
    assert!(
        out.text.contains("did not accept the saved token"),
        "{}",
        out.text
    );
    assert!(!out.text.contains(TOKEN), "{}", out.text);
}

#[test]
fn empty_token_is_the_not_connected_outcome() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run_read_tool(&http, META, GIT, "", "sourcehut_list_repos", &json!({}));
    assert!(out.is_error);
    assert_eq!(out.text, NOT_CONNECTED_TEXT);
}

#[test]
fn unknown_tool_is_an_error() {
    let http = FakeHttp::with_body(REPOS_BODY);
    let out = run(&http, "sourcehut_list_issues");
    assert!(out.is_error);
    assert!(out.text.contains("read-only"), "{}", out.text);
}
