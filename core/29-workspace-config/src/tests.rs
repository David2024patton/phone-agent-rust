//! Gates for NG33: parser shape, layering order, the
//! trust fingerprint flow, and redaction.

use std::path::PathBuf;

use pa_config::Settings;
use serde_json::json;

use crate::document::{parse, DocumentCaps};
use crate::layer;
use crate::redact;
use crate::report::TrustState;

fn caps() -> DocumentCaps {
    DocumentCaps {
        max_bytes: 256 * 1024,
        max_depth: 32,
        max_array_entries: 1024,
    }
}

fn scratch(tag: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("pa-ws-config-{}-{}", tag, std::process::id()));
    let workspace = root.join("workspace");
    let files = root.join("files");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::create_dir_all(&files).unwrap();
    (workspace, files)
}

#[test]
fn jsonc_comments_and_trailing_commas_parse() {
    let text = "{\n  // a note\n  \"max_tokens\": 4096,\n  /* block */ \"n_ctx\": 8192,\n}\n";
    let value = parse(text, "harness.jsonc", true, caps()).unwrap();
    assert_eq!(value["max_tokens"], json!(4096));
    assert_eq!(value["n_ctx"], json!(8192));
}

#[test]
fn plain_json_refuses_comments_and_trailing_commas() {
    assert!(parse("{ \"a\": 1, }", "harness.json", false, caps()).is_err());
    assert!(parse("{ // note\n \"a\": 1 }", "harness.json", false, caps()).is_err());
}

#[test]
fn comment_markers_inside_strings_stay_intact() {
    let value = parse(
        "{ \"system_prompt\": \"see https://example.com/a\" }",
        "harness.jsonc",
        true,
        caps(),
    )
    .unwrap();
    assert_eq!(value["system_prompt"], json!("see https://example.com/a"));
}

#[test]
fn duplicate_keys_and_deep_nesting_are_refused() {
    assert!(parse("{ \"a\": 1, \"a\": 2 }", "harness.json", false, caps()).is_err());
    let deep = format!("{{\"a\": {}1{}}}", "{\"b\":".repeat(40), "}".repeat(40));
    assert!(parse(&deep, "harness.json", false, caps()).is_err());
}

#[test]
fn oversize_document_is_refused() {
    let big = format!("{{\"a\": \"{}\"}}", "x".repeat(300 * 1024));
    assert!(parse(&big, "harness.json", false, caps()).is_err());
}

#[test]
fn merge_layers_objects_and_arrays_like_the_original() {
    let base = json!({ "a": 1, "obj": { "x": 1, "y": 2 }, "list": [1] });
    let over = json!({ "obj": { "y": 3 }, "list": [2], "b": true });
    let merged = crate::merge::merge(Some(base), over);
    assert_eq!(merged["a"], json!(1));
    assert_eq!(merged["obj"], json!({ "x": 1, "y": 3 }));
    assert_eq!(merged["list"], json!([1, 2]));
    assert_eq!(merged["b"], json!(true));
}

#[test]
fn trust_flow_asks_first_applies_after_approval_and_asks_again_on_change() {
    let (workspace, files) = scratch("trust");
    let settings = Settings::default();
    std::fs::write(
        workspace.join("harness.jsonc"),
        "{\n  // workspace layer\n  \"max_tokens\": 4096,\n}\n",
    )
    .unwrap();
    let mut lines = Vec::new();
    let report = layer::resolve(&workspace, &files, &settings, &mut |l| {
        lines.push(l.to_owned())
    });
    assert_eq!(report.state, TrustState::Untrusted);
    // Not in effect before approval: the app value stands.
    assert_eq!(report.effective.max_tokens, settings.max_tokens);
    let row = report.rows.iter().find(|r| r.key == "max_tokens").unwrap();
    assert_eq!(
        row.effective_source,
        settings.workspace_config_app_layer_label
    );

    let report = layer::approve(&workspace, &files, &settings, &mut |_| {});
    assert_eq!(report.state, TrustState::Trusted);
    assert_eq!(report.effective.max_tokens, 4096);
    let row = report.rows.iter().find(|r| r.key == "max_tokens").unwrap();
    assert_eq!(
        row.effective_source,
        settings.workspace_config_workspace_layer_label
    );

    // One character changes the fingerprint and asks again.
    std::fs::write(
        workspace.join("harness.jsonc"),
        "{\n  // workspace layer\n  \"max_tokens\": 8192,\n}\n",
    )
    .unwrap();
    let report = layer::resolve(&workspace, &files, &settings, &mut |_| {});
    assert_eq!(report.state, TrustState::Changed);
    assert_eq!(report.effective.max_tokens, settings.max_tokens);
    std::fs::remove_dir_all(workspace.parent().unwrap()).ok();
}

#[test]
fn harness_json_takes_precedence_over_jsonc() {
    let (workspace, files) = scratch("precedence");
    let settings = Settings::default();
    std::fs::write(workspace.join("harness.json"), "{ \"max_tokens\": 1111 }").unwrap();
    std::fs::write(workspace.join("harness.jsonc"), "{ \"max_tokens\": 2222 }").unwrap();
    let report = layer::resolve(&workspace, &files, &settings, &mut |_| {});
    assert_eq!(report.file_name, "harness.json");
    assert_eq!(report.warnings.len(), 1);
    std::fs::remove_dir_all(workspace.parent().unwrap()).ok();
}

#[test]
fn secret_shaped_values_never_render_raw() {
    let (workspace, files) = scratch("redact");
    let settings = Settings::default();
    std::fs::write(
        workspace.join("harness.json"),
        "{ \"max_tokens\": 4096, \"api_key\": \"sk-abcdefghij1234567890\" }",
    )
    .unwrap();
    let report = layer::resolve(&workspace, &files, &settings, &mut |_| {});
    let rendered = serde_json::to_string(&report).unwrap();
    assert!(!rendered.contains("sk-abcdefghij1234567890"));
    assert!(rendered.contains("[redacted]"));
    assert_eq!(report.sensitive_count, 1);
    // Untrusted: the document only key stays out of extra.
    assert!(report.extra.is_empty());
    std::fs::remove_dir_all(workspace.parent().unwrap()).ok();
}

#[test]
fn redactor_covers_prefixes_assignments_and_passwords() {
    let marker = "[redacted]";
    assert_eq!(
        redact::redact("token is ghp_abcdefghij1234567890 ok", marker),
        "token is [redacted] ok"
    );
    assert_eq!(
        redact::redact("MY_API_KEY=abcdefghij1234567890", marker),
        "MY_API_KEY=[redacted]"
    );
    assert_eq!(
        redact::redact("db_password: hunter2", marker),
        "db_password: [redacted]"
    );
    // Not secrets: a commit sha and a plain word survive.
    assert_eq!(
        redact::redact("monkey keyboard tokenizer", marker),
        "monkey keyboard tokenizer"
    );
}

#[test]
fn broken_document_is_refused_and_app_settings_stand() {
    let (workspace, files) = scratch("broken");
    let settings = Settings::default();
    std::fs::write(workspace.join("harness.json"), "{ not json").unwrap();
    let report = layer::resolve(&workspace, &files, &settings, &mut |_| {});
    assert_eq!(report.state, TrustState::Refused);
    assert_eq!(report.effective.max_tokens, settings.max_tokens);
    std::fs::remove_dir_all(workspace.parent().unwrap()).ok();
}

#[test]
fn switch_off_reads_nothing() {
    let (workspace, files) = scratch("off");
    let settings = Settings {
        workspace_config_enabled: false,
        ..Settings::default()
    };
    std::fs::write(workspace.join("harness.json"), "{ \"max_tokens\": 1 }").unwrap();
    let report = layer::resolve(&workspace, &files, &settings, &mut |_| {});
    assert_eq!(report.state, TrustState::Disabled);
    std::fs::remove_dir_all(workspace.parent().unwrap()).ok();
}
