//! Refresh rotation tests (0.36.105, the GitLab half of
//! U23), using reply bodies in the shapes GitLab
//! documents and the crate's fake transport. Every token
//! value here is a fixture string; the no-leak test pins
//! that no diagnostic ever carries one.

mod fake_http;

use fake_http::FakeHttp;
use pa_connector_gitlab::{
    build_refresh_request, expiry_at_ms, parse_refresh_response, redeem_refresh, refresh_due,
    refresh_outcome_from, RefreshOutcome, RefreshThrottle, REFRESH_TOKEN_GRANT_TYPE,
};

#[test]
fn refresh_request_fields_carry_client_grant_and_token() {
    let fields = build_refresh_request("client-123", "fixture-old-refresh");
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            (
                "grant_type".to_string(),
                REFRESH_TOKEN_GRANT_TYPE.to_string()
            ),
            (
                "refresh_token".to_string(),
                "fixture-old-refresh".to_string()
            ),
        ]
    );
    assert_eq!(REFRESH_TOKEN_GRANT_TYPE, "refresh_token");
}

#[test]
fn refresh_reply_rotates_both_tokens() {
    let body = r#"{
        "access_token": "fixture-new-access",
        "token_type": "Bearer",
        "expires_in": 7200,
        "refresh_token": "fixture-new-refresh",
        "refresh_token_expires_in": 15897600,
        "scope": "read_api read_user",
        "created_at": 1766000000
    }"#;
    match parse_refresh_response(body) {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.access_token, "fixture-new-access");
            assert_eq!(grant.refresh_token.as_deref(), Some("fixture-new-refresh"));
            assert_eq!(grant.scope, "read_api read_user");
            assert_eq!(grant.expires_in, Some(7200));
            assert_eq!(grant.refresh_token_expires_in, Some(15897600));
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn refresh_reply_form_encoded_rotates_too() {
    let body = "access_token=fixture-new-access\
        &expires_in=7200&refresh_token=fixture-new-refresh&scope=read_api";
    match parse_refresh_response(body) {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.access_token, "fixture-new-access");
            assert_eq!(grant.refresh_token.as_deref(), Some("fixture-new-refresh"));
            assert_eq!(grant.expires_in, Some(7200));
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn refresh_reply_without_a_new_refresh_token_keeps_the_stored_one_live() {
    let body = r#"{"access_token": "fixture-new-access", "scope": "read_api"}"#;
    match parse_refresh_response(body) {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.refresh_token, None);
            assert_eq!(grant.expires_in, None);
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn refresh_bad_token_is_a_plain_failure() {
    let body = r#"{"error": "invalid_grant", "error_description": "fixture"}"#;
    match parse_refresh_response(body) {
        RefreshOutcome::Failed { kind, message } => {
            assert_eq!(kind.name(), "forge");
            assert_eq!(kind.error_word(), Some("invalid_grant"));
            assert!(message.contains("expired"), "{message}");
            assert!(!message.contains("fixture-old-refresh"), "{message}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn refresh_transport_failure_reports_the_transport_kind() {
    match refresh_outcome_from(Err("the request did not go through")) {
        RefreshOutcome::Failed { kind, .. } => assert_eq!(kind.name(), "transport"),
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn refresh_diagnostic_carries_no_token() {
    let body = "{\"access_token\": \"fixture-secret-access\", \"scope\": \"read_api\"";
    let outcome = parse_refresh_response(body);
    let diagnostic = outcome.diagnostic().expect("a failure has a diagnostic");
    assert!(
        !diagnostic.contains("fixture-secret-access"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
}

#[test]
fn redeem_refresh_round_trips_through_the_seam() {
    let http = FakeHttp::with_body(
        r#"{"access_token": "fixture-new-access", "refresh_token": "fixture-new-refresh"}"#,
    );
    let outcome = redeem_refresh(
        &http,
        "https://gitlab.com/oauth/token",
        "client-123",
        "fixture-old-refresh",
    );
    match outcome {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.refresh_token.as_deref(), Some("fixture-new-refresh"));
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(http.url(), "https://gitlab.com/oauth/token");
}

#[test]
fn refresh_due_follows_the_skew_rule() {
    let now = 1_700_000_000_000_i64;
    assert!(refresh_due(Some(now + 30_000), now, 60));
    assert!(refresh_due(Some(now + 60_000), now, 60));
    assert!(!refresh_due(Some(now + 61_000), now, 60));
    assert!(refresh_due(Some(now - 1), now, 60));
    assert!(!refresh_due(None, now, 60));
}

#[test]
fn expiry_at_ms_adds_the_lifetime() {
    assert_eq!(expiry_at_ms(1_000_000, Some(7200)), Some(8_200_000));
    assert_eq!(expiry_at_ms(1_000_000, None), None);
}

#[test]
fn refresh_throttle_holds_the_window_and_clears_on_success() {
    let mut throttle = RefreshThrottle::default();
    assert!(throttle.allows(1_000_000, 60));
    throttle.note_failure(1_000_000);
    assert!(!throttle.allows(1_030_000, 60));
    assert!(throttle.allows(1_060_000, 60));
    throttle.note_failure(1_060_000);
    throttle.note_success();
    assert!(throttle.allows(1_060_001, 60));
}
