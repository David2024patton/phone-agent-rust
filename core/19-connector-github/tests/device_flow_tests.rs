//! Device flow parsing and poll clock tests, using reply
//! bodies in the shape GitHub documents for the device flow.

use pa_connector_github::{
    build_device_code_request, parse_device_code_response, parse_poll_response, PollClock,
    PollOutcome,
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
    assert!(err.contains("could not be read"), "{err}");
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
        PollOutcome::Error(text) => {
            assert!(text.contains("Start the GitHub sign-in again"), "{text}");
        }
        other => panic!("expected Error, got {other:?}"),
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
            PollOutcome::Error(text) => {
                assert!(text.contains(fragment), "{word}: {text}");
            }
            other => panic!("{word}: expected Error, got {other:?}"),
        }
    }
}
