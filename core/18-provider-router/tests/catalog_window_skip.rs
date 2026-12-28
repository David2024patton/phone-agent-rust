//! Phase 3 live proof, offline half: the router's window
//! skip driven by a window only the models.dev catalog
//! knows.
//!
//! In Phase 2 the shell could fill `windowTokens` only for
//! a preset's default model (kilo-auto/free at 256000).
//! Every other model arrived with window 0, and an unknown
//! window is never skipped. The bundled catalog snapshot
//! (real models.dev data, captured 2026-12-20) carries
//! `liquid/lfm-3-1.7b:free` on the Kilo door at a 262144
//! window. This test resolves that window through the
//! shipped catalog, hands it to the shipped router the way
//! the shell now does, and shows a 300000-token conversation
//! skipping the door; the same shelf with the Phase 2
//! window of 0 attempts it. GLM 5.3, whose catalog window
//! is 1048576, is not skipped at the same estimate.

use pa_cloud_brain::Catalog;
use pa_config::Settings;
use pa_provider_router::{BackoffMap, RouterSession};

const NOW: u64 = 1_000_000;
const ESTIMATE: u64 = 300_000;

fn cand(key: &str, provider: &str, model: &str, window: u64) -> serde_json::Value {
    serde_json::json!({
        "key": key,
        "providerId": provider,
        "presetId": "kilo",
        "providerName": "Kilo (free)",
        "modelId": model,
        "windowTokens": window,
    })
}

fn begin(candidates: &str, estimate: u64) -> serde_json::Value {
    let (_s, json) = RouterSession::begin(
        candidates,
        estimate,
        4096,
        "",
        BackoffMap::new(),
        NOW,
        &Settings::default(),
    );
    serde_json::from_str(&json).unwrap()
}

fn trail_text(v: &serde_json::Value) -> String {
    v["trail"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn catalog_window_makes_the_router_skip_a_small_door() {
    let catalog = Catalog::bundled_snapshot();

    // The windows Phase 2 could not have known: neither of
    // these models is a preset default, so the shipped
    // default table carried 0 for both.
    let lfm = catalog
        .lookup("kilo", "liquid/lfm-3-1.7b:free")
        .expect("the snapshot carries the LFM free entry");
    assert_eq!(lfm.window, 262_144);
    let glm = catalog
        .lookup("kilo", "z-ai/glm-5.3")
        .expect("the snapshot carries the GLM entry");
    assert_eq!(glm.window, 1_048_576);

    // The shelf as the Phase 3 shell builds it: catalog
    // windows filled in. The 300K conversation cannot hold
    // in the LFM window, so the router skips to GLM.
    let shelf = serde_json::json!([
        cand("k1", "p-kilo", "liquid/lfm-3-1.7b:free", lfm.window),
        cand("k2", "p-kilo", "z-ai/glm-5.3", glm.window),
    ])
    .to_string();
    let d = begin(&shelf, ESTIMATE);
    assert_eq!(d["action"], "attempt");
    assert_eq!(d["modelId"], "z-ai/glm-5.3");
    let trail = trail_text(&d);
    assert!(
        trail.contains("its window of 262144 tokens cannot hold"),
        "trail: {trail}"
    );

    // The same shelf as Phase 2 built it: window 0 for the
    // LFM door, so nothing is skipped and it is attempted.
    let shelf_p2 = serde_json::json!([
        cand("k1", "p-kilo", "liquid/lfm-3-1.7b:free", 0),
        cand("k2", "p-kilo", "z-ai/glm-5.3", 0),
    ])
    .to_string();
    let d2 = begin(&shelf_p2, ESTIMATE);
    assert_eq!(d2["action"], "attempt");
    assert_eq!(d2["modelId"], "liquid/lfm-3-1.7b:free");
    assert!(!trail_text(&d2).contains("cannot hold"));
}
