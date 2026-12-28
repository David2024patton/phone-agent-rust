//! Device flow parsing and poll clock tests, using reply
//! bodies in the shape GitHub documents for the device flow.

use pa_connector_github::{
    build_device_code_request, device_code_from, parse_device_code_response, parse_poll_response,
    poll_outcome_from, FailureKind, PollClock, PollOutcome,
};

const DEVICE_CODE_BODY: &str = r#"{
    "device_code": "3584d838442b0f8c5fd2e0b8ad9d8e0822e0d0b1",
    "user_code": "WDJB-MJHT",
    "verification_uri": "https://github.com/login/device",
    "expires_in": 900,
    "interval": 5
}"#;

#[test]
fn device_code_request_fields_carry_client_and_scope() {
    let scopes = vec!["repo".to_string(), "read:user".to_string()];
    let fields = build_device_code_request("client-123", &scopes);
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            ("scope".to_string(), "repo read:user".to_string()),
        ]
    );
}

#[test]
fn device_code_response_parses() {
    let grant = parse_device_code_response(DEVICE_CODE_BODY).expect("grant parses");
    assert_eq!(grant.user_code, "WDJB-MJHT");
    assert_eq!(grant.verification_uri, "https://github.com/login/device");
    assert_eq!(grant.expires_in, 900);
    assert_eq!(grant.interval, 5);
    assert!(grant.device_code.starts_with("3584d838"));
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
        "access_token": "gho_exampletoken",
        "expires_in": 28800,
        "refresh_token": "ghr_examplerefresh",
        "refresh_token_expires_in": 15897600,
        "scope": "repo,read:user",
        "token_type": "bearer"
    }"#;
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "gho_exampletoken".to_string(),
            refresh_token: Some("ghr_examplerefresh".to_string()),
            scope: "repo,read:user".to_string(),
            expires_in: Some(28800),
            refresh_token_expires_in: Some(15897600),
        }
    );
}

#[test]
fn poll_success_without_refresh_token() {
    let body = r#"{
        "access_token": "gho_exampletoken",
        "scope": "repo",
        "token_type": "bearer"
    }"#;
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "gho_exampletoken".to_string(),
            refresh_token: None,
            scope: "repo".to_string(),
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
fn poll_incorrect_device_code_is_a_plain_error() {
    let body = r#"{"error": "incorrect_device_code"}"#;
    match parse_poll_response(body) {
        PollOutcome::Failed { kind, message } => {
            assert!(
                message.contains("Start the GitHub sign-in again"),
                "{message}"
            );
            assert_eq!(kind.name(), "forge");
            assert_eq!(kind.error_word(), Some("incorrect_device_code"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn poll_other_error_words_get_plain_sentences() {
    for (word, fragment) in [
        ("incorrect_client_credentials", "client id"),
        ("unsupported_grant_type", "does not accept"),
        ("device_flow_disabled", "turned off"),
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

// ---- The form-encoded shape -------------------------------------
//
// GitHub's default reply shape for these endpoints, and
// the shape that intermittently reaches the phone even
// when JSON was asked for. Every state the JSON shape
// covers is covered here in the form shape too.

const DEVICE_CODE_FORM_BODY: &str = "device_code=3584d838442b0f8c5fd2e0b8ad9d8e0822e0d0b1\
    &user_code=WDJB-MJHT\
    &verification_uri=https%3A%2F%2Fgithub.com%2Flogin%2Fdevice\
    &expires_in=900&interval=5";

#[test]
fn device_code_response_parses_form_encoded() {
    let grant = parse_device_code_response(DEVICE_CODE_FORM_BODY).expect("grant parses");
    assert_eq!(grant.user_code, "WDJB-MJHT");
    assert_eq!(grant.verification_uri, "https://github.com/login/device");
    assert_eq!(grant.expires_in, 900);
    assert_eq!(grant.interval, 5);
    assert!(grant.device_code.starts_with("3584d838"));
}

#[test]
fn poll_form_encoded_success() {
    let body = "access_token=gho_exampletoken\
        &refresh_token=ghr_examplerefresh\
        &scope=repo%2Cread%3Auser&token_type=bearer";
    assert_eq!(
        parse_poll_response(body),
        PollOutcome::Done {
            access_token: "gho_exampletoken".to_string(),
            refresh_token: Some("ghr_examplerefresh".to_string()),
            scope: "repo,read:user".to_string(),
            expires_in: None,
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
    match parse_poll_response("error=incorrect_device_code") {
        PollOutcome::Failed { kind, .. } => {
            assert_eq!(kind.name(), "forge");
            assert_eq!(kind.error_word(), Some("incorrect_device_code"));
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
    let body = "{\"access_token\": \"gho_exampletoken\", \"scope\": \"repo\"";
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
    let err = parse_device_code_response("error=device_flow_disabled")
        .expect_err("a forge error word is an error");
    assert_eq!(err.kind.name(), "forge");
    assert_eq!(err.kind.error_word(), Some("device_flow_disabled"));
    assert!(err.message.contains("turned off"), "{err}");
}

#[test]
fn diagnostics_for_a_form_encoded_success_body_carry_no_token() {
    // The no-content rule: a diagnostic built for a
    // form-encoded success-shaped body (the shape whose
    // first field is the token itself) may carry only the
    // kind, the byte length, and the first byte class.
    let fake_token = "gho_FAKETOKENVALUE0123456789";
    let body = format!(
        "access_token={fake_token}&refresh_token=ghr_FAKE_REFRESH&scope=repo&token_type=bearer"
    );
    let diagnostic = FailureKind::unreadable(&body).diagnostic();
    assert!(
        !diagnostic.contains(fake_token),
        "diagnostic leaked a token value: {diagnostic}"
    );
    assert!(
        !diagnostic.contains("ghr_FAKE_REFRESH"),
        "diagnostic leaked a refresh value: {diagnostic}"
    );
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
    assert!(diagnostic.contains(&body.len().to_string()), "{diagnostic}");
}

#[test]
fn poll_diagnostic_for_an_unreadable_body_carry_no_token() {
    // A truncated JSON success body holds a token value;
    // the failed poll's diagnostic must not repeat it.
    let fake_token = "gho_FAKETOKENVALUE0123456789";
    let body = format!("{{\"access_token\": \"{fake_token}\", \"scope\": \"repo\"");
    let outcome = parse_poll_response(&body);
    let diagnostic = outcome.diagnostic().expect("a failure has a diagnostic");
    assert!(
        !diagnostic.contains(fake_token),
        "diagnostic leaked a token value: {diagnostic}"
    );
    assert!(diagnostic.contains("unreadable"), "{diagnostic}");
}
