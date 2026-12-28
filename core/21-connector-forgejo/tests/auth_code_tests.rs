//! Authorization code with PKCE tests: authorize URL shape,
//! the RFC 7636 challenge vector, verifier shape checks, and
//! token reply parsing, against reply bodies in the shape
//! Forgejo and Gitea document for the OAuth endpoints.

#[path = "fake_http.rs"]
mod fake_http;

use fake_http::FakeHttp;
use pa_connector_forgejo::pkce::{generate_challenge, is_valid_verifier};
use pa_connector_forgejo::{
    build_authorize_url, build_refresh_request, build_token_exchange_request, exchange_code,
    parse_token_response, refresh_tokens, token_url,
};

const INSTANCE: &str = "https://codeberg.org";
// The test vector from RFC 7636, appendix B.
const RFC_VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const RFC_CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

const TOKEN_BODY: &str = r#"{
    "access_token": "test-access-token",
    "token_type": "bearer",
    "expires_in": 3600,
    "refresh_token": "test-refresh-token"
}"#;

#[test]
fn pkce_challenge_matches_the_rfc_7636_test_vector() {
    assert_eq!(generate_challenge(RFC_VERIFIER), RFC_CHALLENGE);
}

#[test]
fn verifier_shape_follows_rfc_7636() {
    assert!(is_valid_verifier(RFC_VERIFIER));
    // Too short: 42 characters.
    assert!(!is_valid_verifier(&"a".repeat(42)));
    // Longest allowed, and one past it.
    assert!(is_valid_verifier(&"a".repeat(128)));
    assert!(!is_valid_verifier(&"a".repeat(129)));
    // The full unreserved set is allowed.
    assert!(is_valid_verifier(&format!("{}-._~", "a".repeat(39))));
    // Characters outside the set are not.
    assert!(!is_valid_verifier(&format!("{}+", "a".repeat(42))));
    assert!(!is_valid_verifier(&format!("{} ", "a".repeat(42))));
}

#[test]
fn authorize_url_has_the_family_shape_and_no_scope() {
    let url = build_authorize_url(
        INSTANCE,
        "client-123",
        "alphaaide://oauth",
        &generate_challenge(RFC_VERIFIER),
    );
    assert_eq!(
        url,
        format!(
            "https://codeberg.org/login/oauth/authorize?client_id=client-123&redirect_uri=alphaaide%3A%2F%2Foauth&response_type=code&code_challenge={RFC_CHALLENGE}&code_challenge_method=S256"
        )
    );
    assert!(!url.contains("scope"), "{url}");
}

#[test]
fn authorize_url_trims_a_trailing_slash_on_the_instance() {
    let url = build_authorize_url("https://git.example.org/", "c", "alphaaide://oauth", "ch");
    assert!(
        url.starts_with("https://git.example.org/login/oauth/authorize?"),
        "{url}"
    );
}

#[test]
fn token_url_points_at_the_instance() {
    assert_eq!(
        token_url(INSTANCE),
        "https://codeberg.org/login/oauth/access_token"
    );
    assert_eq!(
        token_url("https://git.example.org/"),
        "https://git.example.org/login/oauth/access_token"
    );
}

#[test]
fn token_exchange_fields_carry_the_code_and_verifier() {
    let fields =
        build_token_exchange_request("client-123", "the-code", "alphaaide://oauth", RFC_VERIFIER);
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            ("grant_type".to_string(), "authorization_code".to_string()),
            ("code".to_string(), "the-code".to_string()),
            ("redirect_uri".to_string(), "alphaaide://oauth".to_string()),
            ("code_verifier".to_string(), RFC_VERIFIER.to_string()),
        ]
    );
}

#[test]
fn refresh_fields_carry_the_refresh_grant() {
    let fields = build_refresh_request("client-123", "test-refresh-token");
    assert_eq!(
        fields,
        vec![
            ("client_id".to_string(), "client-123".to_string()),
            ("grant_type".to_string(), "refresh_token".to_string()),
            (
                "refresh_token".to_string(),
                "test-refresh-token".to_string()
            ),
        ]
    );
}

#[test]
fn token_response_parses_with_refresh() {
    let grant = parse_token_response(TOKEN_BODY).expect("grant parses");
    assert_eq!(grant.access_token, "test-access-token");
    assert_eq!(grant.refresh_token.as_deref(), Some("test-refresh-token"));
    assert_eq!(grant.expires_in, Some(3600));
    assert_eq!(grant.token_type.as_deref(), Some("bearer"));
}

#[test]
fn token_response_parses_without_refresh() {
    let body = r#"{"access_token": "test-access-token", "token_type": "bearer"}"#;
    let grant = parse_token_response(body).expect("grant parses");
    assert_eq!(grant.access_token, "test-access-token");
    assert_eq!(grant.refresh_token, None);
    assert_eq!(grant.expires_in, None);
}

#[test]
fn token_response_rejects_garbage_and_errors() {
    let err = parse_token_response("not json").expect_err("garbage fails");
    assert!(err.contains("could not be read"), "{err}");

    let err = parse_token_response(r#"{"error": "invalid_grant"}"#).expect_err("error fails");
    assert!(err.contains("Start the sign-in again"), "{err}");

    let err = parse_token_response(r#"{"token_type": "bearer"}"#).expect_err("no token fails");
    assert!(err.contains("access token"), "{err}");
}

#[test]
fn exchange_code_posts_the_form_to_the_token_endpoint() {
    let http = FakeHttp::with_body(TOKEN_BODY);
    let grant = exchange_code(
        &http,
        INSTANCE,
        "client-123",
        "the-code",
        "alphaaide://oauth",
        RFC_VERIFIER,
    )
    .expect("exchange works");
    assert_eq!(grant.access_token, "test-access-token");
    assert_eq!(
        http.post_url(),
        "https://codeberg.org/login/oauth/access_token"
    );
    assert_eq!(
        http.fields(),
        build_token_exchange_request("client-123", "the-code", "alphaaide://oauth", RFC_VERIFIER)
    );
}

#[test]
fn refresh_posts_the_refresh_grant() {
    let http = FakeHttp::with_body(TOKEN_BODY);
    let grant =
        refresh_tokens(&http, INSTANCE, "client-123", "old-refresh").expect("refresh works");
    assert_eq!(grant.refresh_token.as_deref(), Some("test-refresh-token"));
    assert_eq!(
        http.fields(),
        build_refresh_request("client-123", "old-refresh")
    );
}
