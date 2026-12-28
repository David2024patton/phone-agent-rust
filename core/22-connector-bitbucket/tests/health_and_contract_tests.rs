//! Health check and connector contract tests.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_bitbucket::{check_health, AuthState, BitbucketConnector, Connector};

const API: &str = "https://api.bitbucket.org/2.0";
const EMAIL: &str = "fake@example.com";
const TOKEN: &str = "fake-token-123";
const USER_BODY: &str = r#"{
    "display_name": "Fake User",
    "account_id": "{fake-account-id}",
    "type": "account"
}"#;

#[test]
fn health_ok_reports_the_display_name() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, API, EMAIL, TOKEN);
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("Fake User"), "{}", report.detail);
    assert!(http.url().ends_with("/user"), "{}", http.url());
    // The health call authenticated with Basic, not a bearer.
    assert_eq!(http.basic_user(), EMAIL);
    assert!(!http.used_bearer());
}

#[test]
fn health_401_is_a_sign_in_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, API, EMAIL, "stale-fake-token");
    assert!(!report.ok);
    assert!(
        report
            .detail
            .contains("did not accept the saved email and API token"),
        "{}",
        report.detail
    );
    // The token never appears in the report.
    assert!(
        !report.detail.contains("stale-fake-token"),
        "{}",
        report.detail
    );
}

#[test]
fn health_without_a_pair_is_not_connected() {
    let http = FakeHttp::with_body(USER_BODY);
    let report = check_health(&http, API, "", TOKEN);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
    let report = check_health(&http, API, EMAIL, "");
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = BitbucketConnector::new();
    assert_eq!(signed_out.id(), "bitbucket");
    assert_eq!(signed_out.display_name(), "Bitbucket");
    assert_eq!(signed_out.tool_family(), "bitbucket_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);

    let signed_in = BitbucketConnector::signed_in(
        "Fake User".to_string(),
        EMAIL.to_string(),
        TOKEN.to_string(),
    );
    // The login carries the account display name, and scopes
    // is empty: Bitbucket token scopes live on the token
    // itself and the API does not report them.
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "Fake User".to_string(),
            scopes: Vec::new(),
        }
    );
    assert_eq!(signed_in.email(), Some(EMAIL));
}

#[test]
fn connector_debug_never_shows_the_pair() {
    let connector = BitbucketConnector::signed_in(
        "Fake User".to_string(),
        EMAIL.to_string(),
        TOKEN.to_string(),
    );
    let debug = format!("{connector:?}");
    assert!(!debug.contains(TOKEN), "{debug}");
    assert!(!debug.contains(EMAIL), "{debug}");
}

#[test]
fn connector_health_uses_the_stored_pair() {
    let http = FakeHttp::with_body(USER_BODY);
    let connector = BitbucketConnector::signed_in(
        "Fake User".to_string(),
        EMAIL.to_string(),
        TOKEN.to_string(),
    );
    let report = connector.check_health(&http, API);
    assert!(report.ok, "{}", report.detail);

    let signed_out = BitbucketConnector::new();
    let report = signed_out.check_health(&http, API);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}
