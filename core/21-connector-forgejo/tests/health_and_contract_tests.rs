//! Health check and connector contract tests.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_forgejo::{
    api_base, check_health, AuthState, Connector, ForgejoConnector, HONESTY_LINE,
};

const INSTANCE: &str = "https://codeberg.org";
const USER_BODY: &str =
    r#"{"id": 1, "login": "david", "full_name": "David", "email": "david@example.org"}"#;

#[test]
fn api_base_appends_api_v1_to_the_instance() {
    assert_eq!(api_base(INSTANCE), "https://codeberg.org/api/v1");
    assert_eq!(
        api_base("https://git.example.org/"),
        "https://git.example.org/api/v1"
    );
}

#[test]
fn health_ok_reports_the_login() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, INSTANCE, "test-token");
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("david"), "{}", report.detail);
    assert_eq!(http.url(), "https://codeberg.org/api/v1/user");
}

#[test]
fn health_401_is_a_sign_in_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, INSTANCE, "stale-token");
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
    let report = check_health(&http, INSTANCE, "");
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = ForgejoConnector::new();
    assert_eq!(signed_out.id(), "forgejo");
    assert_eq!(signed_out.display_name(), "Forgejo / Gitea / Codeberg");
    assert_eq!(signed_out.tool_family(), "forgejo_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);

    // The scopes list is empty on purpose: this family has
    // no OAuth scopes. See the contract docs.
    let signed_in = ForgejoConnector::signed_in("david".to_string(), "test-token".to_string());
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "david".to_string(),
            scopes: Vec::new(),
        }
    );
}

#[test]
fn honesty_line_says_what_a_token_can_do() {
    assert!(HONESTY_LINE.contains("no OAuth scopes"), "{HONESTY_LINE}");
    assert!(
        HONESTY_LINE.contains("carries everything the account can do"),
        "{HONESTY_LINE}"
    );
    assert!(HONESTY_LINE.contains("no writing tools"), "{HONESTY_LINE}");
}

#[test]
fn connector_health_uses_the_stored_token() {
    let http = FakeHttp::with_body(USER_BODY);
    let connector = ForgejoConnector::signed_in("david".to_string(), "test-token".to_string());
    let report = connector.check_health(&http, INSTANCE);
    assert!(report.ok, "{}", report.detail);

    let signed_out = ForgejoConnector::new();
    let report = signed_out.check_health(&http, INSTANCE);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn sign_out_drops_the_sign_in() {
    let mut connector = ForgejoConnector::signed_in("david".to_string(), "test-token".to_string());
    connector.sign_out();
    assert_eq!(connector.auth_state(), &AuthState::SignedOut);
    assert_eq!(connector.token(), None);
}
