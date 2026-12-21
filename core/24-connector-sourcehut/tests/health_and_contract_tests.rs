//! Health check, token sign-in, and connector contract
//! tests. All fixture values are obviously fake.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_sourcehut::{
    check_health, complete_token_sign_in, normalize_token, AuthState, Connector, SourcehutConnector,
};

const META: &str = "https://meta.sr.ht/query";
const TOKEN: &str = "fake-sourcehut-token-for-tests-only";

const PROFILE_BODY: &str = r#"{
    "data": {
        "me": {"id": 4242, "canonicalName": "~fakeuser"}
    }
}"#;

const PROFILE_ERRORS_BODY: &str = r#"{
    "errors": [{"message": "fake GraphQL problem for tests"}]
}"#;

#[test]
fn health_ok_reports_the_canonical_name() {
    let http = FakeHttp::with_body(PROFILE_BODY);
    let report = check_health(&http, META, TOKEN);
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("~fakeuser"), "{}", report.detail);
    assert_eq!(http.url(), META);
    assert_eq!(http.bearer(), TOKEN);
    assert!(
        http.sent_body().contains("canonicalName"),
        "{}",
        http.sent_body()
    );
    // The token is a credential, never part of a report.
    assert!(!report.detail.contains(TOKEN), "{}", report.detail);
}

#[test]
fn health_graphql_errors_reply_is_not_ok() {
    let http = FakeHttp::with_body(PROFILE_ERRORS_BODY);
    let report = check_health(&http, META, TOKEN);
    assert!(!report.ok);
    assert!(
        report.detail.contains("fake GraphQL problem for tests"),
        "{}",
        report.detail
    );
}

#[test]
fn health_401_is_a_token_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, META, TOKEN);
    assert!(!report.ok);
    assert!(
        report.detail.contains("did not accept the saved token"),
        "{}",
        report.detail
    );
}

#[test]
fn health_without_a_token_is_not_connected() {
    let http = FakeHttp::with_body(PROFILE_BODY);
    let report = check_health(&http, META, "");
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = SourcehutConnector::new();
    assert_eq!(signed_out.id(), "sourcehut");
    assert_eq!(signed_out.display_name(), "SourceHut");
    assert_eq!(signed_out.tool_family(), "sourcehut_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);

    let signed_in = SourcehutConnector::signed_in("~fakeuser".to_string(), TOKEN.to_string());
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "~fakeuser".to_string(),
            // Personal tokens carry no granted scope list, so
            // the recorded scopes are empty.
            scopes: Vec::new(),
        }
    );
}

#[test]
fn connector_health_uses_the_stored_token() {
    let http = FakeHttp::with_body(PROFILE_BODY);
    let connector = SourcehutConnector::signed_in("~fakeuser".to_string(), TOKEN.to_string());
    let report = connector.check_health(&http, META);
    assert!(report.ok, "{}", report.detail);

    let signed_out = SourcehutConnector::new();
    let report = signed_out.check_health(&http, META);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn token_sign_in_records_the_canonical_name_and_no_scopes() {
    let http = FakeHttp::with_body(PROFILE_BODY);
    let connector = complete_token_sign_in(&http, META, TOKEN).expect("sign-in");
    assert_eq!(
        connector.auth_state(),
        &AuthState::SignedIn {
            login: "~fakeuser".to_string(),
            scopes: Vec::new(),
        }
    );
}

#[test]
fn normalize_token_trims_and_rejects_an_empty_paste() {
    assert_eq!(
        normalize_token("  fake-token  ").expect("trimmed"),
        "fake-token"
    );
    let err = normalize_token("   ").expect_err("empty paste");
    assert!(err.contains("meta.sr.ht"), "{err}");
}
