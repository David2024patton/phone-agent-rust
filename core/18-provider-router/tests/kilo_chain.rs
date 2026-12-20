//! Chain test: the real captured Kilo quota body, read by
//! the real Phase 1 classifier in pa-cloud-brain, fed to
//! the router as an outcome, must switch doors at once.
//! This is the seam Lane B's shell will exercise live:
//! HTTP failure -> classify -> outcome JSON -> decision.

use pa_cloud_brain::classify;
use pa_config::Settings;
use pa_provider_router::{BackoffMap, RouterSession};

#[test]
fn kilo_promotion_limit_body_switches_through_the_classifier() {
    // The captured Kilo free-plan body, verbatim shape from
    // the Phase 1 classifier tests.
    let body =
        r#"{"error":{"code":"PROMOTION_MODEL_LIMIT_REACHED","message":"free plan used up"}}"#;
    let classified = classify(429, body);
    assert_eq!(classified.code, "quota");

    let outcome = serde_json::json!({
        "ok": false,
        "code": classified.code,
        "message": classified.message,
        "gotFirstToken": false,
        "firstTokenMs": 0,
    })
    .to_string();

    let candidates = serde_json::json!([
        {
            "key": "k1",
            "providerId": "p-kilo",
            "presetId": "kilo",
            "providerName": "Kilo (free)",
            "modelId": "kilo-auto/free",
            "windowTokens": 256_000,
        },
        {
            "key": "k2",
            "providerId": "p-poll",
            "presetId": "pollinations",
            "providerName": "Pollinations (free)",
            "modelId": "openai-fast",
            "windowTokens": 0,
        },
    ])
    .to_string();

    let (mut session, first) = RouterSession::begin(
        &candidates,
        1000,
        4096,
        "",
        BackoffMap::new(),
        1_000_000,
        &Settings::default(),
    );
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["action"], "attempt");
    assert_eq!(first["providerId"], "p-kilo");

    let next: serde_json::Value =
        serde_json::from_str(&session.report(&outcome, 1_000_000)).unwrap();
    assert_eq!(next["action"], "attempt");
    assert_eq!(next["providerId"], "p-poll");
    assert_eq!(next["modelId"], "openai-fast");
    assert_eq!(next["pulses"], serde_json::json!(["router_switch_quota"]));
}
