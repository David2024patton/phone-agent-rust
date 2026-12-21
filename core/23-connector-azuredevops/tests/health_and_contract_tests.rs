//! Health check and connector contract tests.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_azuredevops::{
    check_health, effective_base, AuthState, AzureDevOpsConnector, Connector,
};

/// The effective base for a fake organization.
const BASE: &str = "https://dev.azure.com/fake-org";
const VERSION: &str = "7.1";
const PAT: &str = "fake-pat-123";

const CONNECTION_DATA_BODY: &str = r#"{
    "authenticatedUser": {
        "id": "00000000-0000-0000-0000-000000000000",
        "providerDisplayName": "Fake Person",
        "isAuthenticated": true
    }
}"#;

#[test]
fn health_ok_reports_the_display_name() {
    let http = FakeHttp::with_get_body(CONNECTION_DATA_BODY);
    let report = check_health(&http, BASE, PAT, VERSION);
    assert!(report.ok, "{}", report.detail);
    assert!(report.detail.contains("Fake Person"), "{}", report.detail);
    assert!(
        http.get_url()
            .ends_with("/_apis/connectionData?api-version=7.1"),
        "{}",
        http.get_url()
    );
    // The token went to the transport as the Basic password,
    // with an empty user name, and nowhere else.
    assert_eq!(http.last_user.borrow().as_deref(), Some(""));
    assert_eq!(http.last_pass.borrow().as_deref(), Some(PAT));
    assert!(!report.detail.contains(PAT), "{}", report.detail);
}

#[test]
fn health_401_is_a_token_problem() {
    let http = FakeHttp::with_error("401 Unauthorized");
    let report = check_health(&http, BASE, PAT, VERSION);
    assert!(!report.ok);
    assert!(
        report
            .detail
            .contains("did not accept the saved personal access token"),
        "{}",
        report.detail
    );
    assert!(!report.detail.contains(PAT), "{}", report.detail);
}

#[test]
fn health_without_a_token_is_not_connected() {
    let http = FakeHttp::with_get_body(CONNECTION_DATA_BODY);
    let report = check_health(&http, BASE, "", VERSION);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn effective_base_joins_base_and_org() {
    assert_eq!(
        effective_base("https://dev.azure.com", "fake-org"),
        "https://dev.azure.com/fake-org"
    );
    assert_eq!(
        effective_base("https://dev.azure.com/", "fake-org"),
        "https://dev.azure.com/fake-org"
    );
    assert_eq!(
        effective_base("https://dev.azure.com", ""),
        "https://dev.azure.com"
    );
}

#[test]
fn connector_contract_identity_and_auth_state() {
    let signed_out = AzureDevOpsConnector::new();
    assert_eq!(signed_out.id(), "azuredevops");
    assert_eq!(signed_out.display_name(), "Azure DevOps");
    assert_eq!(signed_out.tool_family(), "azuredevops_read");
    assert_eq!(signed_out.auth_state(), &AuthState::SignedOut);

    let signed_in = AzureDevOpsConnector::signed_in("Fake Person".to_string(), PAT.to_string());
    // The scopes vec is empty by design: PAT scopes are chosen
    // when the token is created and the API does not report
    // them.
    assert_eq!(
        signed_in.auth_state(),
        &AuthState::SignedIn {
            login: "Fake Person".to_string(),
            scopes: Vec::new(),
        }
    );
}

#[test]
fn connector_health_uses_the_stored_token() {
    let http = FakeHttp::with_get_body(CONNECTION_DATA_BODY);
    let connector = AzureDevOpsConnector::signed_in("Fake Person".to_string(), PAT.to_string());
    let report = connector.check_health(&http, BASE, VERSION);
    assert!(report.ok, "{}", report.detail);

    let signed_out = AzureDevOpsConnector::new();
    let report = signed_out.check_health(&http, BASE, VERSION);
    assert!(!report.ok);
    assert!(
        report.detail.contains("not connected yet"),
        "{}",
        report.detail
    );
}

#[test]
fn sign_out_drops_the_sign_in() {
    let mut connector = AzureDevOpsConnector::signed_in("Fake Person".to_string(), PAT.to_string());
    connector.sign_out();
    assert_eq!(connector.auth_state(), &AuthState::SignedOut);
    assert_eq!(connector.token(), None);
}
