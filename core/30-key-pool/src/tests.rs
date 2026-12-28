//! Tests for the key pool: validation in the original's
//! shape, the cursor walk, and the rotation decision. Every
//! key value here is a fixture string, never a real key.

use super::*;
use pa_config::Settings;

fn key(id: &str, value: &str) -> PoolKey {
    PoolKey {
        id: id.to_owned(),
        label: String::new(),
        value: value.to_owned(),
        enabled: true,
    }
}

fn pool(values: &[&str]) -> KeyPool {
    KeyPool {
        keys: values
            .iter()
            .enumerate()
            .map(|(i, v)| key(&format!("k{i}"), v))
            .collect(),
        rotate: true,
    }
}

#[test]
fn empty_pool_is_valid_and_summarizes_counts_only() {
    let s = Settings::default();
    let p = KeyPool::default();
    assert_eq!(p.error(&s), None);
    assert_eq!(p.summary(), "key pool: 0 keys, 0 enabled, rotate on");
}

#[test]
fn twenty_keys_pass_and_twenty_one_fail() {
    let s = Settings::default();
    let values: Vec<String> = (0..20).map(|i| format!("fixture-key-{i}")).collect();
    let refs: Vec<&str> = values.iter().map(|v| v.as_str()).collect();
    assert_eq!(pool(&refs).error(&s), None);
    let values: Vec<String> = (0..21).map(|i| format!("fixture-key-{i}")).collect();
    let refs: Vec<&str> = values.iter().map(|v| v.as_str()).collect();
    assert_eq!(
        pool(&refs).error(&s),
        Some("Use at most 20 API keys.".to_owned())
    );
}

#[test]
fn blank_id_and_long_label_fail_as_short_name() {
    let s = Settings::default();
    let mut p = pool(&["fixture-a"]);
    p.keys[0].id = String::new();
    assert_eq!(
        p.error(&s),
        Some("Use a short name for each key.".to_owned())
    );
    let mut p = pool(&["fixture-a"]);
    p.keys[0].label = "x".repeat(81);
    assert_eq!(
        p.error(&s),
        Some("Use a short name for each key.".to_owned())
    );
}

#[test]
fn duplicate_ids_and_duplicate_values_fail() {
    let s = Settings::default();
    let mut p = pool(&["fixture-a", "fixture-b"]);
    p.keys[1].id = p.keys[0].id.clone();
    assert_eq!(
        p.error(&s),
        Some("Each key must have a unique ID.".to_owned())
    );
    let p = pool(&["fixture-a", "fixture-a"]);
    assert_eq!(
        p.error(&s),
        Some("Each API key must be different.".to_owned())
    );
}

#[test]
fn values_with_spaces_or_line_breaks_fail() {
    let s = Settings::default();
    for bad in ["has space", "line\nbreak", "", "tab\there"] {
        let p = pool(&[bad]);
        assert_eq!(
            p.error(&s),
            Some("Enter a valid API key without spaces or line breaks.".to_owned()),
            "value shape {bad:?} must fail"
        );
    }
}

#[test]
fn enabled_filters_disabled_keys() {
    let mut p = pool(&["fixture-a", "fixture-b", "fixture-c"]);
    p.keys[1].enabled = false;
    let enabled = p.enabled();
    assert_eq!(enabled.len(), 2);
    assert_eq!(enabled[0].value, "fixture-a");
    assert_eq!(enabled[1].value, "fixture-c");
    assert_eq!(p.summary(), "key pool: 3 keys, 2 enabled, rotate on");
}

#[test]
fn cursor_advances_per_request_and_wraps() {
    let c = RotationCursors::new();
    assert_eq!(c.start_index("prov", 3, true), 0);
    assert_eq!(c.start_index("prov", 3, true), 1);
    assert_eq!(c.start_index("prov", 3, true), 2);
    assert_eq!(c.start_index("prov", 3, true), 0);
    // A different provider has its own cursor.
    assert_eq!(c.start_index("other", 3, true), 0);
}

#[test]
fn rotate_off_always_starts_at_zero_and_keeps_cursor() {
    let c = RotationCursors::new();
    assert_eq!(c.start_index("prov", 3, false), 0);
    assert_eq!(c.start_index("prov", 3, false), 0);
    assert_eq!(c.start_index("prov", 3, true), 0);
    assert_eq!(c.start_index("prov", 0, true), 0);
}

#[test]
fn attempt_order_walks_forward_from_start() {
    assert_eq!(RotationCursors::attempt_order(3, 1), vec![1, 2, 0]);
    assert_eq!(RotationCursors::attempt_order(3, 0), vec![0, 1, 2]);
    assert_eq!(RotationCursors::attempt_order(1, 0), vec![0]);
    assert!(RotationCursors::attempt_order(0, 0).is_empty());
}

#[test]
fn rotation_statuses_match_the_original_set() {
    for status in [401u16, 402, 403, 429] {
        assert!(can_rotate(status, ""), "status {status} must rotate");
    }
    for status in [400u16, 404, 500, 502] {
        assert!(!can_rotate(status, ""), "status {status} must not rotate");
    }
}

#[test]
fn rotation_error_codes_match_the_original_set() {
    for code in [
        "rate_limit_exceeded",
        "rate_limit_error",
        "insufficient_quota",
        "quota_exceeded",
        "resource_exhausted",
        "credit_balance_too_low",
        "INSUFFICIENT_QUOTA",
        "quota",
    ] {
        assert!(can_rotate(400, code), "code {code} must rotate");
    }
    for code in ["bad_request", "content_filter", "server_error", ""] {
        assert!(!can_rotate(400, code), "code {code} must not rotate");
    }
}

#[test]
fn replace_default_changes_first_enabled_and_keeps_the_rest() {
    let p = pool(&["fixture-a", "fixture-b"]);
    let p2 = p.replace_default("fixture-c");
    assert_eq!(p2.keys.len(), 2);
    assert_eq!(p2.keys[0].value, "fixture-c");
    assert_eq!(p2.keys[1].value, "fixture-b");
    // A blank value removes the first enabled key only.
    let p3 = p.replace_default("");
    assert_eq!(p3.keys.len(), 1);
    assert_eq!(p3.keys[0].value, "fixture-b");
    // A value already pooled enables it and drops the old default.
    let p4 = p.replace_default("fixture-b");
    assert_eq!(p4.keys.len(), 1);
    assert_eq!(p4.keys[0].value, "fixture-b");
    // An empty pool gains the value as its first key.
    let p5 = KeyPool::default().replace_default("fixture-a");
    assert_eq!(p5.keys.len(), 1);
    assert_eq!(p5.keys[0].value, "fixture-a");
}

#[test]
fn pool_json_round_trips() {
    let p = pool(&["fixture-a", "fixture-b"]);
    let json = serde_json::to_string(&p).unwrap();
    let back: KeyPool = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    // A pool stored before labels existed still parses.
    let legacy = "{\"keys\":[{\"id\":\"k0\",\"value\":\"fixture-a\"}],\"rotate\":true}";
    let back: KeyPool = serde_json::from_str(legacy).unwrap();
    assert_eq!(back.keys[0].label, "");
    assert!(back.keys[0].enabled);
}
