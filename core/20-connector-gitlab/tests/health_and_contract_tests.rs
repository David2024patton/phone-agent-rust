//! Health check and connector contract tests.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_gitlab::{check_health, AuthState, Connector, GitlabConnector};

const BASE: &str = "https://gitlab.com";
const USER_BODY: &str =
    r#"{"id": 42, "username": "dpatton", "name": "David Patton", "state": "active"}"#;

#[test]
fn health_ok_reports_the_username() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, BASE, "glpat-test-token");
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("dpatton"), "{}", report.detail);
    assert_eq!(http.url(), "https://gitlab.com/api/v4/user");
}

#[test]
fn health_401_is_a_sign_in_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, BASE, "glpat-stale");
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
    let report = check_health(&http, BASE, "");
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = GitlabConnector::new();
    assert_eq!(signed_out.id(), "gitlab");
    assert_eq!(signed_out.display_name(), "GitLab");
    assert_eq!(signed_out.tool_family(), "gitlab_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);
    assert_eq!(signed_out.refresh_token(), None);

    let signed_in = GitlabConnector::signed_in_with_refresh(
        "dpatton".to_string(),
        vec!["read_api".to_string(), "read_user".to_string()],
        "glpat-test-token".to_string(),
        Some("glpat-refresh-token".to_string()),
    );
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "dpatton".to_string(),
            scopes: vec!["read_api".to_string(), "read_user".to_string()],
        }
    );
    assert_eq!(signed_in.refresh_token(), Some("glpat-refresh-token"));
}

#[test]
fn connector_sign_out_drops_both_tokens() {
    let mut connector = GitlabConnector::signed_in_with_refresh(
        "dpatton".to_string(),
        vec!["read_api".to_string()],
        "glpat-test-token".to_string(),
        Some("glpat-refresh-token".to_string()),
    );
    connector.sign_out();
    assert_eq!(connector.auth_state(), &AuthState::SignedOut);
    assert_eq!(connector.token(), None);
    assert_eq!(connector.refresh_token(), None);
}

#[test]
fn connector_health_uses_the_stored_token() {
    let http = FakeHttp::with_body(USER_BODY);
    let connector = GitlabConnector::signed_in(
        "dpatton".to_string(),
        vec!["read_api".to_string()],
        "glpat-test-token".to_string(),
    );
    let report = connector.check_health(&http, BASE);
    assert!(report.ok, "{}", report.detail);

    let signed_out = GitlabConnector::new();
    let report = signed_out.check_health(&http, BASE);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}
