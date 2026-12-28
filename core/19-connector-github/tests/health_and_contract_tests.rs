//! Health check and connector contract tests.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_github::{check_health, AuthState, Connector, GithubConnector};

const API: &str = "https://api.github.com";
const USER_BODY: &str = r#"{"login": "octocat", "id": 1, "type": "User"}"#;

#[test]
fn health_ok_reports_the_login() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, API, "gho_exampletoken");
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("octocat"), "{}", report.detail);
    assert!(http.url().ends_with("/user"), "{}", http.url());
}

#[test]
fn health_401_is_a_sign_in_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, API, "gho_stale");
    assert!(!report.ok);
    assert!(
        report.detail.contains("did not accept the saved sign-in"),
        "{}",
        report.detail
    );
}

#[test]
fn health_without_a_token_is_not_connected() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, API, "");
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = GithubConnector::new();
    assert_eq!(signed_out.id(), "github");
    assert_eq!(signed_out.display_name(), "GitHub");
    assert_eq!(signed_out.tool_family(), "github_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);

    let signed_in = GithubConnector::signed_in(
        "octocat".to_string(),
        vec!["repo".to_string(), "read:user".to_string()],
        "gho_exampletoken".to_string(),
    );
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "octocat".to_string(),
            scopes: vec!["repo".to_string(), "read:user".to_string()],
        }
    );
}

#[test]
fn connector_health_uses_the_stored_token() {
    let http = FakeHttp::with_body(USER_BODY);
    let connector = GithubConnector::signed_in(
        "octocat".to_string(),
        vec!["repo".to_string()],
        "gho_exampletoken".to_string(),
    );
    let report = connector.check_health(&http, API);
    assert!(report.ok, "{}", report.detail);

    let signed_out = GithubConnector::new();
    let report = signed_out.check_health(&http, API);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}
