//! Store, credentials, refresh, catalog, thinking,
//! body, and terminal tests.

mod fixtures;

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

fn jwks() -> serde_json::Value {
    serde_json::json!({
        "keys": [{
            "kid": fixtures::TEST_KID,
            "kty": "RSA",
            "use": "sig",
            "alg": "RS256",
            "n": fixtures::TEST_N,
            "e": "AQAB"
        }]
    })
}

#[test]
fn id_token_validates_and_tamper_fails() {
    let c = config();
    let identity = validate_id_token_with_jwks(
        &c,
        fixtures::TEST_JWT,
        &jwks(),
        fixtures::TEST_CLIENT,
        Some(fixtures::TEST_NONCE),
        1_700_000_000,
    )
    .unwrap();
    assert_eq!(identity.subject, "user-123");
    assert_eq!(identity.email.as_deref(), Some("david@example.com"));
    // Wrong nonce refuses.
    assert!(validate_id_token_with_jwks(
        &c,
        fixtures::TEST_JWT,
        &jwks(),
        fixtures::TEST_CLIENT,
        Some("other"),
        1_700_000_000
    )
    .is_err());
    // Wrong client refuses.
    assert!(validate_id_token_with_jwks(
        &c,
        fixtures::TEST_JWT,
        &jwks(),
        "client-other",
        Some(fixtures::TEST_NONCE),
        1_700_000_000
    )
    .is_err());
    // After exp refuses.
    assert!(validate_id_token_with_jwks(
        &c,
        fixtures::TEST_JWT,
        &jwks(),
        fixtures::TEST_CLIENT,
        Some(fixtures::TEST_NONCE),
        2_000_000_001
    )
    .is_err());
    // A flipped signature character refuses.
    let mut tampered = fixtures::TEST_JWT.to_owned();
    let last = tampered.pop().unwrap();
    tampered.push(if last == 'A' { 'B' } else { 'A' });
    assert!(validate_id_token_with_jwks(
        &c,
        &tampered,
        &jwks(),
        fixtures::TEST_CLIENT,
        Some(fixtures::TEST_NONCE),
        1_700_000_000
    )
    .is_err());
}

#[test]
fn credentials_merge_and_inheritance() {
    let c = config();
    let previous = Registration::new(fixtures::TEST_CLIENT);
    let identity = Identity {
        issuer: c.issuer.clone(),
        subject: "user-123".to_owned(),
        email: Some("david@example.com".to_owned()),
    };
    let response = serde_json::json!({
        "token_type": "Bearer",
        "access_token": "access-1",
        "refresh_token": "refresh-1",
        "id_token": "id-1",
        "expires_in": 3600,
        "scope": "openid chatgpt.tokens.use.direct"
    });
    let merged = merge_credentials(&c, &previous, &response, &identity, true, 1000).unwrap();
    assert!(merged.connected(&c));
    assert_eq!(merged.expires_at, 4600);
    // A refresh response omitting refresh token and
    // scope inherits both.
    let refresh_response = serde_json::json!({
        "token_type": "Bearer",
        "access_token": "access-2",
        "expires_in": 3600
    });
    let merged2 =
        merge_credentials(&c, &merged, &refresh_response, &identity, false, 2000).unwrap();
    assert_eq!(merged2.refresh_token.as_deref(), Some("refresh-1"));
    assert_eq!(merged2.scopes, merged.scopes);
    // A different subject refuses.
    let other = Identity {
        subject: "user-999".to_owned(),
        ..identity.clone()
    };
    assert!(merge_credentials(&c, &merged, &refresh_response, &other, false, 2000).is_err());
    // A lifetime past the bound refuses.
    let bad = serde_json::json!({
        "token_type": "Bearer",
        "access_token": "access-3",
        "expires_in": 999999
    });
    assert!(merge_credentials(&c, &merged, &bad, &identity, false, 2000).is_err());
}

#[test]
fn refresh_decisions() {
    let c = config();
    let mut account = Registration::new("client-abc");
    assert_eq!(
        access_decision(&c, &account, false, 1000),
        AccessDecision::Refuse("Reconnect ChatGPT in Settings > Connected accounts.".to_owned())
    );
    account.access_token = Some("a".to_owned());
    account.refresh_token = Some("r".to_owned());
    account.scopes = vec![PLAN_SCOPE.to_owned()];
    account.expires_at = 5000;
    assert_eq!(
        access_decision(&c, &account, false, 1000),
        AccessDecision::UseCurrent
    );
    assert_eq!(
        access_decision(&c, &account, true, 1000),
        AccessDecision::Refresh
    );
    account.expires_at = 1030;
    assert_eq!(
        access_decision(&c, &account, false, 1000),
        AccessDecision::Refresh
    );
    // The earliest-refresh gate holds a still-valid token.
    account.earliest_refresh_at = 2000;
    account.expires_at = 1500;
    assert_eq!(
        access_decision(&c, &account, false, 1000),
        AccessDecision::UseCurrent
    );
    assert!(wipes_tokens(Some("invalid_grant")));
    assert!(wipes_tokens(Some("invalid_client")));
    assert!(!wipes_tokens(Some("temporarily_unavailable")));
}

#[test]
fn store_round_trip_and_redacted_debug() {
    let c = config();
    let mut store = Store::new("urn:uuid:host");
    let mut account = Registration::new("client-abc");
    account.access_token = Some("secret-access-value".to_owned());
    account.refresh_token = Some("secret-refresh-value".to_owned());
    account.scopes = vec![PLAN_SCOPE.to_owned()];
    account.email = Some("david@example.com".to_owned());
    store.replace(account);
    let text = serde_json::to_string(&store).unwrap();
    let back: Store = serde_json::from_str(&text).unwrap();
    assert_eq!(back, store);
    let debug = format!("{:?}", back.accounts[0]);
    assert!(debug.contains("client-abc"));
    assert!(debug.contains("connected=true"));
    assert!(!debug.contains("secret-access-value"));
    assert!(!debug.contains("secret-refresh-value"));
    let accounts = back.accounts(&c);
    assert_eq!(accounts[0].label, "david@example.com \u{00b7} 1");
    let wiped = back.accounts[0].clone();
    let _ = wiped;
    let reg = back
        .registration("chatgpt:client-abc")
        .unwrap()
        .clone()
        .without_tokens();
    assert!(!reg.connected(&c));
    assert!(reg.models.is_empty());
}

#[test]
fn account_config_shape() {
    let c = config();
    let mut store = Store::new("h");
    let mut account = Registration::new("client-abc");
    account.models = vec![ModelEntry {
        id: "gpt-5.5".to_owned(),
        ..ModelEntry::default()
    }];
    store.replace(account);
    let view = &store.accounts(&c)[0];
    let cfg = view.config(&c).unwrap();
    assert_eq!(cfg["id"], "chatgpt:client-abc");
    assert_eq!(cfg["type"], "OPENAI_RESPONSES");
    assert_eq!(cfg["base_url"], "https://api.openai.com/v1");
    assert_eq!(cfg["model"], "gpt-5.5");
    assert!(cfg["name"]
        .as_str()
        .unwrap()
        .starts_with("ChatGPT \u{00b7} "));
}

#[test]
fn catalog_parse_filters_and_reads_efforts() {
    let c = config();
    let body = serde_json::json!({
        "models": [
            {"slug": "gpt-5.5", "visibility": "list", "display_name": "GPT-5.5",
             "supported_reasoning_levels": [{"effort": "low"}, {"effort": "high"}],
             "default_reasoning_level": "low"},
            {"slug": "hidden-one", "visibility": "hide"},
            {"slug": "", "visibility": "list"},
            {"slug": "gpt-5.5", "visibility": "list"},
            {"slug": "plain", "visibility": "list", "supports_reasoning": false}
        ]
    })
    .to_string();
    let models = parse_models(&c, &body).unwrap();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "gpt-5.5");
    assert_eq!(models[0].note.as_deref(), Some("Using ChatGPT plan"));
    assert_eq!(
        models[0].reasoning_efforts.as_deref(),
        Some(&["low".to_owned(), "high".to_owned()][..])
    );
    assert_eq!(models[0].reasoning, Some(true));
    assert_eq!(models[1].reasoning, Some(false));
    assert!(parse_models(&c, "not json").is_err());
}

#[test]
fn thinking_levels_and_effort() {
    let mut model = ModelEntry {
        id: "gpt-5.5".to_owned(),
        ..ModelEntry::default()
    };
    assert_eq!(levels_for(&model), vec![0, 2, 3, 4, 5]);
    assert_eq!(effort_for(&model, 4).as_deref(), Some("high"));
    // Above the top offered level clamps down.
    assert_eq!(effort_for(&model, 7).as_deref(), Some("xhigh"));
    model.reasoning_efforts = Some(vec!["low".to_owned(), "medium".to_owned()]);
    assert_eq!(levels_for(&model), vec![2, 3]);
    model.reasoning = Some(false);
    assert!(levels_for(&model).is_empty());
    // Dated form resolves through the base id.
    let dated = ModelEntry {
        id: "gpt-5.5-2026-01-15".to_owned(),
        ..ModelEntry::default()
    };
    assert_eq!(levels_for(&dated), vec![0, 2, 3, 4, 5]);
}

#[test]
fn body_shaping_matches_original() {
    let c = config();
    let body = serde_json::json!({
        "model": "gpt-5.5",
        "max_output_tokens": 100,
        "user": "someone",
        "reasoning": {"effort": "low"},
        "input": [
            {"type": "function_call", "call_id": "call1", "name": "read_file", "arguments": "{}"},
            {"type": "message", "role": "user", "content": "hi"}
        ],
        "tools": [{"type": "function", "name": "read_file"}]
    });
    let inputs = BodyInputs {
        effort: Some("high".to_owned()),
        replay_reasoning: vec![(
            "call1".to_owned(),
            vec![serde_json::json!({"type": "reasoning", "encrypted_content": "enc"})],
        )],
        has_native_state: false,
    };
    let shaped = shape_body(&c, body, &inputs);
    assert!(shaped.get("max_output_tokens").is_none());
    assert!(shaped.get("user").is_none());
    assert_eq!(shaped["reasoning"]["effort"], "high");
    assert_eq!(shaped["reasoning"]["summary"], "auto");
    assert_eq!(shaped["include"][0], "reasoning.encrypted_content");
    let input = shaped["input"].as_array().unwrap();
    assert_eq!(input[0]["type"], "reasoning");
    assert_eq!(input[1]["namespace"], "harness");
    assert_eq!(shaped["tools"][0]["type"], "namespace");
    assert_eq!(shaped["tools"][0]["name"], "harness");
    assert_eq!(shaped["tools"][0]["tools"][0]["name"], "read_file");
}

#[test]
fn terminal_validation_is_strict() {
    let c = config();
    let tools = vec!["read_file".to_owned()];
    let output = vec![
        serde_json::json!({"type": "reasoning", "encrypted_content": "enc"}),
        serde_json::json!({"type": "function_call", "namespace": "harness",
            "call_id": "call1", "name": "read_file", "arguments": "{\"path\":\"a\"}"}),
    ];
    match validate_terminal(&c, Some("completed"), &output, &[], &tools) {
        TerminalCheck::Completed {
            calls,
            reasoning_items,
        } => {
            assert_eq!(calls.len(), 1);
            assert_eq!(reasoning_items.len(), 1);
        }
        other => panic!("expected completed, got {other:?}"),
    }
    // Unknown tool name fails the whole response.
    let bad = vec![serde_json::json!({"type": "function_call",
        "call_id": "c1", "name": "nope", "arguments": "{}"})];
    assert!(matches!(
        validate_terminal(&c, Some("completed"), &bad, &[], &tools),
        TerminalCheck::Failed(_)
    ));
    // Non-completed status fails.
    assert!(matches!(
        validate_terminal(&c, Some("in_progress"), &output, &[], &tools),
        TerminalCheck::Failed(_)
    ));
    // Empty terminal output falls back to finished items.
    match validate_terminal(&c, Some("completed"), &[], &output, &tools) {
        TerminalCheck::Completed { calls, .. } => assert_eq!(calls.len(), 1),
        other => panic!("expected completed, got {other:?}"),
    }
    // Wrong namespace mid-stream fails.
    assert!(mid_stream_namespace_ok(
        &c,
        &serde_json::json!({"type": "function_call", "namespace": "other"})
    )
    .is_err());
}

#[test]
fn discover_candidates_skip_catalog_models() {
    let c = config();
    let catalog = vec![ModelEntry {
        id: "gpt-6-sol".to_owned(),
        ..ModelEntry::default()
    }];
    let list = candidates(&catalog);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, "gpt-6.1-sol");
    let stamped = verified(&c, &list[0]);
    assert_eq!(stamped.note.as_deref(), Some("Verified with ChatGPT plan"));
    assert_eq!(result_text(1, 2), "Added 1 newer model.");
    assert_eq!(result_text(0, 0), "Your checked models are up to date.");
}
