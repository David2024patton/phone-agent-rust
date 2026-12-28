//! PAT fallback and refresh rotation tests (0.36.46,
//! NG30), using reply bodies in the shapes GitHub
//! documents and the crate's fake transport. Every token
//! value here is a fixture string; the no-leak tests pin
//! that no diagnostic ever carries one.

mod fake_http;

use fake_http::FakeHttp;
use pa_connector_github::{
    build_refresh_request, clean_pat, expiry_at_ms, parse_refresh_response, redeem_refresh,
    refresh_due, refresh_outcome_from, validate_pat, RefreshOutcome, RefreshThrottle,
    PAT_FORMAT_REFUSAL, REFRESH_TOKEN_GRANT_TYPE,
};

// ---- The PAT form -----------------------------------------------

#[test]
fn pat_shape_trims_the_ends() {
    assert_eq!(
        clean_pat("  github_pat_fixture  "),
        Ok("github_pat_fixture".to_string())
    );
}

#[test]
fn pat_shape_refuses_empty_and_whitespace_bearing_pastes() {
    for raw in ["", "   ", "ghp_fixture token", "ghp_fixture\ttoken"] {
        assert_eq!(
            clean_pat(raw),
            Err(PAT_FORMAT_REFUSAL.to_string()),
            "raw: {raw:?}"
        );
    }
}

#[test]
fn pat_validation_names_the_owner() {
    let http = FakeHttp::with_body(r#"{"login": "octo-fixture", "id": 7}"#);
    let identity = validate_pat(&http, "https://api.github.com", "github_pat_fixture")
        .expect("the fixture token validates");
    assert_eq!(identity.login, "octo-fixture");
    assert_eq!(http.url(), "https://api.github.com/user");
}

#[test]
fn pat_validation_refuses_a_token_the_api_cannot_name() {
    let http = FakeHttp::with_body(r#"{"message": "Bad credentials"}"#);
    let err = validate_pat(&http, "https://api.github.com", "github_pat_fixture")
        .expect_err("an unnamed token is refused");
    assert!(err.contains("did not say who"), "{err}");
    assert!(!err.contains("github_pat_fixture"), "{err}");
}

#[test]
fn pat_validation_refuses_on_transport_failure_without_leaking() {
    let http = FakeHttp::with_error("HTTP 401 Unauthorized");
    let err = validate_pat(&http, "https://api.github.com", "github_pat_fixture")
        .expect_err("a 401 refuses the token");
    assert!(err.contains("did not accept"), "{err}");
    assert!(!err.contains("github_pat_fixture"), "{err}");
}

// ---- The refresh request ----------------------------------------

#[test]
fn refresh_request_fields_carry_client_grant_and_token() {
    let fields = build_refresh_request("client-123", "ghr_old_fixture");
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            (
                "grant_type".to_string(),
                REFRESH_TOKEN_GRANT_TYPE.to_string()
            ),
            ("refresh_token".to_string(), "ghr_old_fixture".to_string()),
        ]
    );
    assert_eq!(REFRESH_TOKEN_GRANT_TYPE, "refresh_token");
}

// ---- The refresh reply, with rotation ---------------------------

#[test]
fn refresh_reply_rotates_both_tokens() {
    let body = r#"{
        "access_token": "gho_new_fixture",
        "expires_in": 28800,
        "refresh_token": "ghr_new_fixture",
        "refresh_token_expires_in": 15897600,
        "scope": "repo,workflow",
        "token_type": "bearer"
    }"#;
    match parse_refresh_response(body) {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.access_token, "gho_new_fixture");
            assert_eq!(grant.refresh_token.as_deref(), Some("ghr_new_fixture"));
            assert_eq!(grant.scope, "repo,workflow");
            assert_eq!(grant.expires_in, Some(28800));
            assert_eq!(grant.refresh_token_expires_in, Some(15897600));
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn refresh_reply_form_encoded_rotates_too() {
    let body = "access_token=gho_new_fixture&refresh_token=ghr_new_fixture\
        &expires_in=28800&refresh_token_expires_in=15897600&scope=repo";
    match parse_refresh_response(body) {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.access_token, "gho_new_fixture");
            assert_eq!(grant.refresh_token.as_deref(), Some("ghr_new_fixture"));
            assert_eq!(grant.expires_in, Some(28800));
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn refresh_reply_without_a_new_refresh_token_keeps_the_stored_one_live() {
    let body = r#"{"access_token": "gho_new_fixture", "scope": "repo"}"#;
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
    let body = r#"{"error": "bad_refresh_token"}"#;
    match parse_refresh_response(body) {
        RefreshOutcome::Failed { kind, message } => {
            assert_eq!(kind.name(), "forge");
            assert_eq!(kind.error_word(), Some("bad_refresh_token"));
            assert!(message.contains("expired"), "{message}");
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
    let body = "{\"access_token\": \"gho_secret_fixture\", \"scope\": \"repo\"";
    let outcome = parse_refresh_response(body);
    let diagnostic = outcome.diagnostic().expect("a failure has a diagnostic");
    assert!(!diagnostic.contains("gho_secret_fixture"), "{diagnostic}");
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
}

#[test]
fn redeem_refresh_round_trips_through_the_seam() {
    let http = FakeHttp::with_body(
        r#"{"access_token": "gho_new_fixture", "refresh_token": "ghr_new_fixture"}"#,
    );
    let outcome = redeem_refresh(
        &http,
        "https://github.com/login/oauth/access_token",
        "client-123",
        "ghr_old_fixture",
    );
    match outcome {
        RefreshOutcome::Done { grant } => {
            assert_eq!(grant.refresh_token.as_deref(), Some("ghr_new_fixture"));
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

// ---- When a refresh is due, and the failure throttle ------------

#[test]
fn refresh_due_follows_the_original_skew_rule() {
    let now = 1_700_000_000_000_i64;
    // Expiry inside the 60 second skew: due.
    assert!(refresh_due(Some(now + 30_000), now, 60));
    // Expiry exactly at the skew edge: due.
    assert!(refresh_due(Some(now + 60_000), now, 60));
    // Expiry past the skew: not due.
    assert!(!refresh_due(Some(now + 61_000), now, 60));
    // Already expired: due.
    assert!(refresh_due(Some(now - 1), now, 60));
    // No recorded expiry: never due.
    assert!(!refresh_due(None, now, 60));
}

#[test]
fn expiry_at_ms_adds_the_lifetime() {
    assert_eq!(expiry_at_ms(1_000_000, Some(28800)), Some(29_800_000));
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
