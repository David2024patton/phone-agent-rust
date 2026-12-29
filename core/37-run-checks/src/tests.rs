//! Crate level tests: pack loading, seed consistency,
//! the engine end to end, and the app facing check run.

use std::cell::RefCell;

use crate::check::{check_files, check_files_plain};
use crate::config::CheckConfig;
use crate::packs;
use crate::types::{EvalRequest, Rule, RuleLimits, SnapFile, Snapshot, SCHEMA_VERSION};
use crate::{eval_rules_json, evaluate};

fn snap_file(path: &str, content: &str) -> SnapFile {
    SnapFile {
        path: path.to_string(),
        language: String::new(),
        size_bytes: content.len(),
        content: content.to_string(),
    }
}

fn pattern_rule(id: &str, severity: &str, pattern: &str) -> Rule {
    Rule {
        schema_version: SCHEMA_VERSION.to_string(),
        id: id.to_string(),
        title: "Hand built test rule".to_string(),
        lens: "code".to_string(),
        severity: severity.to_string(),
        checklist_id: String::new(),
        primitive: "pattern".to_string(),
        origin: "test".to_string(),
        status: "active".to_string(),
        limits: RuleLimits::default(),
        spec: serde_json::json!({
            "file_globs": ["**/*.rs"],
            "pattern": pattern,
            "message": "test hit",
        }),
    }
}

fn request(files: Vec<SnapFile>, rules: Vec<Rule>) -> EvalRequest {
    EvalRequest {
        schema_version: SCHEMA_VERSION.to_string(),
        snapshot: Snapshot {
            schema_version: SCHEMA_VERSION.to_string(),
            run_id: String::new(),
            target_kind: String::new(),
            files,
            http: None,
            manifests: None,
        },
        rules,
        config: None,
    }
}

#[test]
fn all_nine_packs_parse_and_match_metadata() {
    let metas = packs::all_packs();
    let ids: Vec<&str> = metas.iter().map(|m| m.id).collect();
    assert_eq!(
        ids,
        vec![
            "hygiene",
            "rust",
            "go",
            "python",
            "javascript",
            "typescript",
            "web",
            "ci",
            "headers",
        ]
    );
    for meta in &metas {
        let (id, name, blurb) = packs::pack_file_header(meta.id)
            .unwrap_or_else(|| panic!("pack {} file header parses", meta.id));
        assert_eq!(id, meta.id);
        assert_eq!(name, meta.name);
        assert_eq!(blurb, meta.blurb);
        // The rule list parses (stub packs carry none yet;
        // the packs lane fills them in step 5).
        let _ = packs::pack_rules(meta.id);
    }
    assert!(packs::pack_rules("no-such-pack").is_empty());
    assert!(packs::pack_meta("no-such-pack").is_none());
}

#[test]
fn headers_defaults_off_and_disabled_list_is_honored() {
    for meta in packs::all_packs() {
        assert_eq!(
            meta.default_enabled,
            meta.id != "headers",
            "pack {}",
            meta.id
        );
    }
    // Enablement is the disabled list alone: with an
    // empty list every pack runs, headers included (the
    // settings default disabled list is what keeps
    // headers off on a fresh install).
    let enabled = packs::enabled_pack_ids(&[]);
    assert_eq!(
        enabled,
        vec![
            "hygiene",
            "rust",
            "go",
            "python",
            "javascript",
            "typescript",
            "web",
            "ci",
            "headers",
        ]
    );
    let enabled = packs::enabled_pack_ids(&["headers".to_string()]);
    assert_eq!(enabled.len(), 8);
    assert!(!enabled.iter().any(|id| id == "headers"));
    let enabled = packs::enabled_pack_ids(&["rust".to_string(), "go".to_string()]);
    assert_eq!(enabled.len(), 7);
    assert!(!enabled.iter().any(|id| id == "rust" || id == "go"));
    // Unknown ids in the disabled list change nothing.
    let enabled = packs::enabled_pack_ids(&["nope".to_string()]);
    assert_eq!(enabled.len(), 9);
}

#[test]
fn seed_rules_are_26_and_every_id_parses() {
    let rules = crate::seeds::seed_rules();
    assert_eq!(rules.len(), 26);
    for rule in &rules {
        assert!(!rule.id.is_empty(), "seed rule with empty id");
        assert!(
            !rule.primitive.is_empty(),
            "seed rule {} primitive",
            rule.id
        );
        // Each record round trips through JSON by id.
        let text = serde_json::to_string(rule).expect("seed rule serializes");
        let back: Rule = serde_json::from_str(&text).expect("seed rule parses back");
        assert_eq!(back.id, rule.id);
    }
    let parsed: Vec<Rule> =
        serde_json::from_str(&crate::seeds::seed_rules_json()).expect("seed json parses");
    assert_eq!(parsed.len(), 26);
    let mut ids: Vec<&str> = parsed.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    let mut want: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    want.sort_unstable();
    assert_eq!(ids, want);
}

#[test]
fn evaluate_fires_a_hand_built_pattern_rule() {
    let req = request(
        vec![snap_file(
            "src/main.rs",
            "fn main() {}\nlet k = \"hardcoded_secret_value\";\n",
        )],
        vec![pattern_rule("TEST-SECRET", "critical", "hardcoded_secret")],
    );
    let result = evaluate(&req);
    assert!(result.error.is_none());
    assert_eq!(result.stats.rules_evaluated, 1);
    assert_eq!(result.findings.len(), 1);
    let f = &result.findings[0];
    assert_eq!(f.rule_id, "TEST-SECRET");
    assert_eq!(f.severity, "critical");
    assert_eq!(f.path, "src/main.rs");
    assert_eq!(f.line, 2);
}

#[test]
fn evaluate_fires_the_seed_llmjacking_rule_on_an_exposed_key() {
    // The real Pack B seed rule, driven through the
    // engine: an AI provider key shape in a Python file
    // is a critical finding. The key below is a fixture
    // built to match the rule's shape, not a credential.
    let rule = crate::seeds::seed_rules()
        .into_iter()
        .find(|r| r.id == "ENG-AI-LLMJACKING-EXPOSED-KEY")
        .expect("seed pack carries the exposed key rule");
    let key = format!("sk-proj-{}", "A".repeat(24));
    let req = request(
        vec![snap_file("tools/run.py", &format!("KEY = \"{key}\"\n"))],
        vec![rule],
    );
    let result = evaluate(&req);
    assert_eq!(result.findings.len(), 1);
    assert_eq!(result.findings[0].rule_id, "ENG-AI-LLMJACKING-EXPOSED-KEY");
    assert_eq!(result.findings[0].severity, "critical");
}

#[test]
fn eval_rules_json_reports_malformed_input_as_error() {
    let out = eval_rules_json(b"not json");
    let value: serde_json::Value = serde_json::from_slice(&out).expect("result is json");
    assert!(value.get("error").and_then(|e| e.as_str()).is_some());
    assert_eq!(value["findings"].as_array().map(|a| a.len()), Some(0));
}

#[test]
fn check_files_runs_the_hygiene_pack_over_a_clean_file() {
    let files = vec![snap_file("src/main.rs", "fn main() {}\n")];
    let report = check_files_plain(
        files,
        &["hygiene".to_string()],
        "high",
        &CheckConfig::default(),
    );
    assert!(report.ran);
    assert!(!report.failed);
    assert_eq!(report.stats.files_scanned, 1);
    assert!(report.stats.rules_evaluated > 0);
    assert_eq!(report.counts.total(), 0);
    assert_eq!(report.verification_line, "Checks passed");
}

#[test]
fn check_files_fails_on_an_exposed_key_in_the_hygiene_pack() {
    // The hygiene pack carries Pack B's exposed key rule:
    // an AI provider key shape in a Python file fails the
    // run at the default high threshold, because the rule
    // is critical. The key is a fixture built to match
    // the rule's shape, not a credential.
    let key = format!("sk-proj-{}", "B".repeat(24));
    let files = vec![snap_file("tools/run.py", &format!("KEY = \"{key}\"\n"))];
    let report = check_files_plain(
        files,
        &["hygiene".to_string()],
        "high",
        &CheckConfig::default(),
    );
    assert!(report.ran);
    assert!(report.failed);
    assert_eq!(report.counts.critical, 1);
    assert_eq!(report.counts.total(), 1);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule_id, "ENG-AI-LLMJACKING-EXPOSED-KEY");
    assert_eq!(report.verification_line, "Checks failed · 1 critical");
}

#[test]
fn check_files_logs_a_summary_line() {
    let lines: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let log = |line: &str| lines.borrow_mut().push(line.to_string());
    let report = check_files(
        vec![snap_file("src/main.rs", "fn main() {}\n")],
        &["hygiene".to_string()],
        "high",
        &CheckConfig::default(),
        &log,
    );
    assert!(!report.failed);
    let lines = lines.borrow();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0],
        format!(
            "run checks: Checks passed (0 findings, {} rules evaluated, 0 refusals)",
            report.stats.rules_evaluated
        )
    );
}

#[test]
fn check_files_with_no_packs_did_not_run() {
    let report = check_files_plain(
        vec![snap_file("src/main.rs", "fn main() {}\n")],
        &[],
        "high",
        &CheckConfig::default(),
    );
    assert!(!report.ran);
    assert!(!report.failed);
    assert_eq!(report.verification_line, "Checks passed");
}
