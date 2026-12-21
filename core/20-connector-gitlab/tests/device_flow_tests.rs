//! Device flow parsing, endpoint building, and poll clock
//! tests, using reply bodies in the shape GitLab documents
//! for the OAuth device authorization grant (17.1 and later).

use pa_connector_gitlab::{
    api_base, build_device_code_request, build_poll_request, device_code_url,
    parse_device_code_response, parse_poll_response, token_url, PollClock, PollOutcome,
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
            PollOutcome::Error(text) => {
                assert!(text.contains(fragment), "{word}: {text}");
            }
            other => panic!("{word}: expected Error, got {other:?}"),
        }
    }
}

#[test]
fn poll_unknown_error_word_is_reported_in_plain_words() {
    let body = r#"{"error": "temporarily_unavailable"}"#;
    match parse_poll_response(body) {
        PollOutcome::Error(text) => {
            assert!(text.contains("GitLab reported a sign-in problem"), "{text}");
        }
        other => panic!("expected Error, got {other:?}"),
    }
}
