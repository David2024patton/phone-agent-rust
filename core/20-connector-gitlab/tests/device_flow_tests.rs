//! Device flow parsing, endpoint building, and poll clock
//! tests, using reply bodies in the shape GitLab documents
//! for the OAuth device authorization grant (17.1 and later).

use pa_connector_gitlab::{
    api_base, build_device_code_request, build_poll_request, device_code_from, device_code_url,
    parse_device_code_response, parse_poll_response, poll_outcome_from, token_url, FailureKind,
    PollClock, PollOutcome,
};

const DEVICE_CODE_BODY: &str = r#"{
    "device_code": "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2",
    "user_code": "WXYZ-1234",
    "verification_uri": "https://gitlab.com/oauth/device",
    "expires_in": 600,
    "interval": 5
}"#;

#[test]
fn endpoint_builders_come_from_the_instance_base() {
    assert_eq!(api_base("https://gitlab.com"), "https://gitlab.com/api/v4");
    assert_eq!(
        api_base("https://gitlab.example.com/"),
        "https://gitlab.example.com/api/v4"
    );
    assert_eq!(
        device_code_url("https://gitlab.com"),
        "https://gitlab.com/oauth/authorize_device"
    );
    assert_eq!(
        token_url("https://gitlab.com"),
        "https://gitlab.com/oauth/token"
    );
}

#[test]
fn device_code_request_fields_carry_client_and_scope() {
    let scopes = vec!["read_api".to_string(), "read_user".to_string()];
    let fields = build_device_code_request("client-123", &scopes);
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            ("scope".to_string(), "read_api read_user".to_string()),
        ]
    );
}

#[test]
fn poll_request_fields_carry_the_device_grant_type() {
    let fields = build_poll_request("client-123", "device-code-9");
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            ("device_code".to_string(), "device-code-9".to_string()),
            (
                "grant_type".to_string(),
                "urn:ietf:params:oauth:grant-type:device_code".to_string()
            ),
        ]
    );
}

#[test]
fn device_code_response_parses() {
    let grant = parse_device_code_response(DEVICE_CODE_BODY).expect("grant parses");
    assert_eq!(grant.user_code, "WXYZ-1234");
    assert_eq!(grant.verification_uri, "https://gitlab.com/oauth/device");
    assert_eq!(grant.expires_in, 600);
    assert_eq!(grant.interval, 5);
    assert!(grant.device_code.starts_with("a1b2c3d4"));
}

#[test]
fn device_code_response_rejects_garbage() {
    let err = parse_device_code_response("not json").expect_err("garbage fails");
    assert!(err.message.contains("could not be read"), "{err}");
    assert_eq!(err.kind.name(), "unreadable");
}

#[test]
fn poll_pending() {
    let body = r#"{"error": "authorization_pending"}"#;
    assert_eq!(parse_poll_response(body), PollOutcome::Pending);
}

#[test]
fn poll_slow_down_grows_the_clock_by_five() {
    let mut clock = PollClock::new(5, 5);
    let body = r#"{"error": "slow_down"}"#;
    assert_eq!(parse_poll_response(body), PollOutcome::SlowDown);
    clock.on_slow_down();
    assert_eq!(clock.interval_seconds, 10);
}

#[test]
fn poll_clock_never_drops_below_the_floor() {
    let clock = PollClock::new(1, 5);
    assert_eq!(clock.interval_seconds, 5);
    let clock = PollClock::new(9, 5);
    assert_eq!(clock.interval_seconds, 9);
}

#[test]
fn poll_success_with_refresh_token() {
    let body = r#"{
        "access_token": "glpat-access-token",
        "token_type": "Bearer",
        "expires_in": 7200,
        "refresh_token": "glpat-refresh-token",
        "scope": "read_api read_user",
        "created_at": 1766000000
    }"#;
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "glpat-access-token".to_string(),
            refresh_token: Some("glpat-refresh-token".to_string()),
            scope: "read_api read_user".to_string(),
            expires_in: Some(7200),
            refresh_token_expires_in: None,
        }
    );
}

#[test]
fn poll_success_without_refresh_token() {
    let body = r#"{
        "access_token": "glpat-access-token",
        "token_type": "Bearer",
        "scope": "read_api"
    }"#;
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "glpat-access-token".to_string(),
            refresh_token: None,
            scope: "read_api".to_string(),
            expires_in: None,
            refresh_token_expires_in: None,
        }
    );
}

#[test]
fn poll_expired() {
    let body = r#"{"error": "expired_token"}"#;
    assert_eq!(parse_poll_response(body), PollOutcome::Expired);
}

#[test]
fn poll_denied() {
    let body = r#"{"error": "access_denied"}"#;
    assert_eq!(parse_poll_response(body), PollOutcome::Denied);
}

#[test]
fn poll_incorrect_and_unknown_codes_are_plain_errors() {
    for (word, fragment) in [
        ("incorrect_device_code", "Start the GitLab sign-in again"),
        ("invalid_grant", "Start the GitLab sign-in again"),
        ("incorrect_client_credentials", "client id"),
        ("invalid_client", "client id"),
        ("unsupported_grant_type", "does not accept"),
        ("unauthorized_client", "not allowed"),
    ] {
        let body = format!(r#"{{"error": "{word}"}}"#);
        match parse_poll_response(&body) {
            PollOutcome::Failed { kind, message } => {
                assert!(message.contains(fragment), "{word}: {message}");
                assert_eq!(kind.error_word(), Some(word), "{word}");
            }
            other => panic!("{word}: expected Failed, got {other:?}"),
        }
    }
}

#[test]
fn poll_unknown_error_word_is_reported_in_plain_words() {
    let body = r#"{"error": "temporarily_unavailable"}"#;
    match parse_poll_response(body) {
        PollOutcome::Failed { kind, message } => {
            assert!(
                message.contains("GitLab reported a sign-in problem"),
                "{message}"
            );
            assert_eq!(kind.error_word(), Some("temporarily_unavailable"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

// ---- The form-encoded shape -------------------------------------
//
// The OAuth default reply shape for these endpoints, and
// the shape that intermittently reaches the phone even
// when JSON was asked for. Every state the JSON shape
// covers is covered here in the form shape too.

const DEVICE_CODE_FORM_BODY: &str = "device_code=a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2\
    &user_code=WXYZ-1234\
    &verification_uri=https%3A%2F%2Fgitlab.com%2Foauth%2Fdevice\
    &expires_in=600&interval=5";

#[test]
fn device_code_response_parses_form_encoded() {
    let grant = parse_device_code_response(DEVICE_CODE_FORM_BODY).expect("grant parses");
    assert_eq!(grant.user_code, "WXYZ-1234");
    assert_eq!(grant.verification_uri, "https://gitlab.com/oauth/device");
    assert_eq!(grant.expires_in, 600);
    assert_eq!(grant.interval, 5);
    assert!(grant.device_code.starts_with("a1b2c3d4"));
}

#[test]
fn poll_form_encoded_success() {
    let body = "access_token=glpat-access-token&token_type=Bearer\
        &expires_in=7200&refresh_token=glpat-refresh-token\
        &scope=read_api+read_user";
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "glpat-access-token".to_string(),
            refresh_token: Some("glpat-refresh-token".to_string()),
            scope: "read_api read_user".to_string(),
            expires_in: Some(7200),
            refresh_token_expires_in: None,
        }
    );
}

#[test]
fn poll_form_encoded_states_match_the_json_states() {
    assert_eq!(
        parse_poll_response("error=authorization_pending"),
        PollOutcome::Pending
    );
    assert_eq!(
        parse_poll_response("error=slow_down"),
        PollOutcome::SlowDown
    );
    assert_eq!(
        parse_poll_response("error=expired_token"),
        PollOutcome::Expired
    );
    assert_eq!(
        parse_poll_response("error=access_denied"),
        PollOutcome::Denied
    );
}

#[test]
fn poll_form_encoded_forge_error_carries_the_word() {
    match parse_poll_response("error=invalid_grant") {
        PollOutcome::Failed { kind, .. } => {
            assert_eq!(kind.name(), "forge");
            assert_eq!(kind.error_word(), Some("invalid_grant"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

// ---- Failure kinds ----------------------------------------------

#[test]
fn poll_unreadable_body_reports_the_unreadable_kind() {
    match parse_poll_response("not a reply at all") {
        PollOutcome::Failed { kind, message } => {
            assert_eq!(kind.name(), "unreadable");
            assert!(message.contains("could not be read"), "{message}");
            match kind {
                FailureKind::Unreadable {
                    body_len,
                    first_byte_json,
                } => {
                    assert_eq!(body_len, "not a reply at all".len());
                    assert!(!first_byte_json);
                }
                other => panic!("expected Unreadable, got {other:?}"),
            }
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn poll_truncated_json_reports_unreadable_with_json_first_byte() {
    // A JSON success reply cut off mid-body: neither the
    // JSON reader nor the form reader can use it.
    let body = "{\"access_token\": \"glpat-access-token\", \"scope\": \"read_api\"";
    match parse_poll_response(body) {
        PollOutcome::Failed { kind, .. } => match kind {
            FailureKind::Unreadable {
                body_len,
                first_byte_json,
            } => {
                assert_eq!(body_len, body.len());
                assert!(first_byte_json);
            }
            other => panic!("expected Unreadable, got {other:?}"),
        },
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn poll_transport_failure_reports_the_transport_kind() {
    match poll_outcome_from(Err("the request did not go through")) {
        PollOutcome::Failed { kind, .. } => {
            assert_eq!(kind, FailureKind::Transport);
            assert_eq!(kind.name(), "transport");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn device_code_transport_failure_reports_the_transport_kind() {
    let err = device_code_from(Err("the request did not go through"))
        .expect_err("transport failure is an error");
    assert_eq!(err.kind, FailureKind::Transport);
}

#[test]
fn device_code_forge_error_carries_the_word() {
    let err = parse_device_code_response("error=unauthorized_client")
        .expect_err("a forge error word is an error");
    assert_eq!(err.kind.name(), "forge");
    assert_eq!(err.kind.error_word(), Some("unauthorized_client"));
    assert!(err.message.contains("not allowed"), "{err}");
}

#[test]
fn diagnostics_for_a_form_encoded_success_body_carry_no_token() {
    // The no-content rule: a diagnostic built for a
    // form-encoded success-shaped body (the shape whose
    // first field is the token itself) may carry only the
    // kind, the byte length, and the first byte class.
    let fake_token = "glpat-FAKETOKENVALUE0123456789";
    let body = format!(
        "access_token={fake_token}&refresh_token=FAKE_REFRESH_VALUE&scope=read_api&token_type=Bearer"
    );
    let diagnostic = FailureKind::unreadable(&body).diagnostic();
    assert!(
        !diagnostic.contains(fake_token),
        "diagnostic leaked a token value: {diagnostic}"
    );
    assert!(
        !diagnostic.contains("FAKE_REFRESH_VALUE"),
        "diagnostic leaked a refresh value: {diagnostic}"
    );
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
    assert!(diagnostic.contains(&body.len().to_string()), "{diagnostic}");
}

#[test]
fn poll_diagnostic_for_an_unreadable_body_carry_no_token() {
    // A truncated JSON success body holds a token value;
    // the failed poll's diagnostic must not repeat it.
    let fake_token = "glpat-FAKETOKENVALUE0123456789";
    let body = format!("{{\"access_token\": \"{fake_token}\", \"scope\": \"read_api\"");
    let outcome = parse_poll_response(&body);
    let diagnostic = outcome.diagnostic().expect("a failure has a diagnostic");
    assert!(
        !diagnostic.contains(fake_token),
        "diagnostic leaked a token value: {diagnostic}"
    );
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
}
