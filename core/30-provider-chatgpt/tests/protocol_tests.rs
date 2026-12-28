//! Protocol shape tests: authorize URL, callback
//! validation, trusted URLs, and error mapping, all
//! against the original's rules.

use pa_provider_chatgpt::*;

fn config() -> Config {
    Config {
        issuer: "https://auth.openai.com".to_owned(),
        resource: "https://api.openai.com/v1".to_owned(),
        scopes: "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct"
            .to_owned(),
        plan_scope: PLAN_SCOPE.to_owned(),
        usage_url: "https://chatgpt.com/settings/usage".to_owned(),
        agent_name_hint: "Alpha83".to_owned(),
        tool_namespace: "harness".to_owned(),
        tool_namespace_description: "Alpha83 tools.".to_owned(),
        model_note: "Using ChatGPT plan".to_owned(),
        verified_model_note: "Verified with ChatGPT plan".to_owned(),
        refresh_skew_secs: 60,
        token_lifetime_max_secs: 86_400,
        id_token_nbf_leeway_secs: 30,
    }
}

#[test]
fn authorize_url_new_account_uses_dynamic_registration() {
    let url = authorize_url(
        &config(),
        "http://127.0.0.1:5555/auth/callback",
        "state1",
        "nonce1",
        "verifier1",
        "urn:uuid:host",
        None,
        None,
        None,
    );
    assert!(url.starts_with("https://auth.openai.com/api/accounts/authorize?"));
    assert!(url.contains("client_id=dynamic_agent_client"));
    assert!(url.contains("agent_name_hint=Alpha83"));
    assert!(url.contains("response_type=code"));
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains(&format!("code_challenge={}", challenge("verifier1"))));
    assert!(url.contains("resource=https%3A%2F%2Fapi.openai.com%2Fv1"));
    assert!(!url.contains("id_token_hint"));
}

#[test]
fn authorize_url_reconnect_carries_hints() {
    let account = Registration::new("client-abc");
    let url = authorize_url(
        &config(),
        "http://127.0.0.1:5555/auth/callback",
        "s",
        "n",
        "v",
        "host",
        Some(&account),
        Some("hint-token"),
        Some("a@b.c"),
    );
    assert!(url.contains("client_id=client-abc"));
    assert!(url.contains("id_token_hint=hint-token"));
    assert!(url.contains("login_hint=a%40b.c"));
    assert!(!url.contains("agent_name_hint"));
}

#[test]
fn callback_accepts_the_matching_shape() {
    let (code, client) = callback(
        "http://127.0.0.1:1/auth/callback?state=abc&code=code1&client_id=client-abc",
        "abc",
        None,
    )
    .unwrap();
    assert_eq!(code, "code1");
    assert_eq!(client, "client-abc");
}

#[test]
fn callback_rejects_wrong_state_and_duplicates() {
    assert!(callback("http://x/?state=no&code=c&client_id=k", "abc", None).is_err());
    assert!(callback(
        "http://x/?state=abc&state=abc&code=c&client_id=k",
        "abc",
        None
    )
    .is_err());
    assert!(callback("http://x/?state=abc&code=c&code=d&client_id=k", "abc", None).is_err());
    assert!(callback(
        "http://x/?state=abc&code=c&client_id=dynamic_agent_client",
        "abc",
        None
    )
    .is_err());
    assert!(callback(
        "http://x/?state=abc&code=c&client_id=other",
        "abc",
        Some("mine")
    )
    .is_err());
}

#[test]
fn callback_error_wording() {
    let err = callback("http://x/?state=abc&error=access_denied", "abc", None).unwrap_err();
    assert_eq!(
        err,
        "ChatGPT sign-in was cancelled or plan access was declined."
    );
    let err = callback("http://x/?state=abc&error=server_error", "abc", None).unwrap_err();
    assert_eq!(err, "ChatGPT sign-in failed. Please try again.");
}

#[test]
fn callback_reconnect_without_client_id_uses_registration() {
    let (_, client) = callback("http://x/?state=abc&code=c", "abc", Some("mine")).unwrap();
    assert_eq!(client, "mine");
}

#[test]
fn trusted_auth_url_rules() {
    let c = config();
    assert!(trusted_auth_url(&c, "https://auth.openai.com/oauth/revoke").is_ok());
    assert!(trusted_auth_url(&c, "http://auth.openai.com/oauth/revoke").is_err());
    assert!(trusted_auth_url(&c, "https://auth.openai.com:8443/x").is_err());
    assert!(trusted_auth_url(&c, "https://evil.example/x").is_err());
    assert!(trusted_auth_url(&c, "https://user@auth.openai.com/x").is_err());
}

#[test]
fn error_mapping_matches_original() {
    let c = config();
    assert!(request_error(&c, Some(USAGE_LIMIT_CODE), None).contains("usage limit reached"));
    assert_eq!(
        request_error(&c, None, Some(429)),
        "ChatGPT is receiving too many requests. Please try again shortly."
    );
    assert_eq!(
        request_error(&c, None, Some(401)),
        "ChatGPT sign-in expired. Reconnect in Settings > Connected accounts."
    );
    assert_eq!(error_status(Some(USAGE_LIMIT_CODE)), Some(429));
    assert_eq!(
        error_status(Some("chatpass_v2_scope_not_authorized")),
        Some(403)
    );
    assert_eq!(error_status(Some("something_else")), None);
}

#[test]
fn provider_id_shape() {
    assert!(is_provider("chatgpt:client-abc"));
    assert!(!is_provider("openai-main"));
    assert_eq!(provider_id("client-abc"), "chatgpt:client-abc");
}

#[test]
fn pkce_challenge_is_sha256_base64url() {
    // RFC 7636 appendix B vector.
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}
