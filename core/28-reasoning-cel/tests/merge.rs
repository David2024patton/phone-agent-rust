//! The merge: recursive object merge, wholesale
//! replacement for everything else, and explicit null
//! deleting a field. The original's semantics, from
//! `ReasoningMapping.merge`.

use pa_reasoning_cel::merge;
use serde_json::{json, Map, Value};

fn as_map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn null_deletes_a_field() {
    let body = as_map(json!({"reasoning": {"effort": "high", "summary": "auto"}, "model": "m"}));
    let patch = as_map(json!({"reasoning": {"effort": null}}));
    let out = merge(&body, &patch);
    assert_eq!(
        Value::Object(out),
        json!({"reasoning": {"summary": "auto"}, "model": "m"})
    );
}

#[test]
fn nested_objects_merge_key_by_key() {
    let body = as_map(json!({"reasoning": {"effort": "high"}}));
    let patch = as_map(json!({"reasoning": {"max_tokens": 4096}}));
    let out = merge(&body, &patch);
    assert_eq!(
        Value::Object(out),
        json!({"reasoning": {"effort": "high", "max_tokens": 4096}})
    );
}

#[test]
fn scalars_and_arrays_replace_wholesale() {
    let body = as_map(json!({"reasoning": {"effort": "high"}, "include": [1]}));
    let patch = as_map(json!({"reasoning": "off", "include": [2, 3]}));
    let out = merge(&body, &patch);
    assert_eq!(
        Value::Object(out),
        json!({"reasoning": "off", "include": [2, 3]})
    );
}

#[test]
fn an_object_patch_over_a_scalar_starts_from_empty() {
    let body = as_map(json!({"a": 1}));
    let patch = as_map(json!({"a": {"b": 2}}));
    let out = merge(&body, &patch);
    assert_eq!(Value::Object(out), json!({"a": {"b": 2}}));
}

#[test]
fn null_for_an_absent_key_is_a_no_op() {
    let body = as_map(json!({}));
    let patch = as_map(json!({"x": null}));
    let out = merge(&body, &patch);
    assert_eq!(Value::Object(out), json!({}));
}

#[test]
fn inputs_are_not_modified() {
    let body = as_map(json!({"reasoning": {"effort": "high"}}));
    let patch = as_map(json!({"reasoning": {"effort": null, "max_tokens": 1}}));
    let body_before = body.clone();
    let patch_before = patch.clone();
    let _ = merge(&body, &patch);
    assert_eq!(body, body_before);
    assert_eq!(patch, patch_before);
}
