//! The `ci_workflow` primitive (spec section 3): audits
//! over CI workflow YAML. The scanner is line based, in
//! the same spirit as html_dom's small deterministic
//! tokenizer: workflow files are shallow, key-led YAML and
//! the four checks are all line-shaped. One check per
//! rule:
//!
//! - `unpinned_action`: a `uses:` ref that is not a full
//!   40-char lowercase hex commit SHA. Local actions
//!   (`./...`) are exempt; `docker://` images pin only
//!   with a `@sha256:` digest.
//! - `unsafe_pr_target`: the workflow triggers on
//!   `pull_request_target` and a checkout step names the
//!   PR head (`github.event.pull_request.head` or
//!   `github.head_ref`) in its `ref:`, which runs PR code
//!   with the base repo's token.
//! - `expr_injection`: a `${{ github.event.* }}`
//!   expression inside a `run:` command, inline or in a
//!   block scalar, where event text reaches the shell
//!   unescaped.
//! - `write_all_perms`: a `permissions: write-all` line.
//!
//! Sources are the snapshot's manifest sources narrowed
//! to workflow paths (`.github/workflows/*.yml|yaml`,
//! `.gitlab-ci.yml`), further narrowed by the rule's
//! file_globs when it carries any.

use serde::Deserialize;

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, finding};

#[derive(Debug, Deserialize)]
struct CiWorkflowSpec {
    check: String,
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    #[serde(default)]
    message: String,
}

const CHECKS: &[&str] = &[
    "expr_injection",
    "unpinned_action",
    "unsafe_pr_target",
    "write_all_perms",
];

fn is_workflow_path(path: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    base == ".gitlab-ci.yml"
        || (path.contains(".github/workflows/")
            && (base.ends_with(".yml") || base.ends_with(".yaml")))
}

fn quote_of(raw: &str) -> String {
    raw.trim().chars().take(300).collect()
}

fn is_commit_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// The action ref of a `uses:` line, if the line is one.
/// Handles both `uses: x` and `- uses: x` step forms.
fn uses_value(line: &str) -> Option<String> {
    let t = line.trim_start();
    let t = t.strip_prefix("- ").unwrap_or(t);
    let rest = t.strip_prefix("uses:")?;
    Some(
        rest.trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string(),
    )
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: CiWorkflowSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid ci_workflow spec: {e}"),
            });
            return;
        }
    };
    if !CHECKS.contains(&spec.check.as_str()) {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: format!("unknown ci_workflow check {}", spec.check),
        });
        return;
    }

    let (per_file_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;
    for (path, content) in snap.manifest_sources() {
        if total >= total_cap {
            break;
        }
        if !is_workflow_path(&path) {
            continue;
        }
        if !spec.file_globs.is_empty()
            && !file_selected(&spec.file_globs, &spec.exclude_globs, &path)
        {
            continue;
        }
        let mut in_file = 0usize;
        let mut emit = |line: usize, quote: String, findings: &mut Vec<EngineFinding>| {
            if in_file < per_file_cap && total < total_cap {
                findings.push(finding(rule, &path, line, quote, &spec.message));
                in_file += 1;
                total += 1;
            }
        };
        match spec.check.as_str() {
            "unpinned_action" => {
                for (i, raw) in content.lines().enumerate() {
                    let value = match uses_value(raw) {
                        Some(v) => v,
                        None => continue,
                    };
                    if value.starts_with("./") || value.starts_with("../") {
                        continue;
                    }
                    let pinned = if let Some(img) = value.strip_prefix("docker://") {
                        img.contains("@sha256:")
                    } else {
                        match value.rsplit_once('@') {
                            Some((_, git_ref)) => is_commit_sha(git_ref),
                            None => false,
                        }
                    };
                    if !pinned {
                        emit(i + 1, quote_of(raw), findings);
                    }
                }
            }
            "write_all_perms" => {
                for (i, raw) in content.lines().enumerate() {
                    let t = raw.trim();
                    if let Some(rest) = t.strip_prefix("permissions:") {
                        let v = rest.trim().trim_matches('"').trim_matches('\'');
                        if v == "write-all" {
                            emit(i + 1, quote_of(raw), findings);
                        }
                    }
                }
            }
            "unsafe_pr_target" => {
                if content.contains("pull_request_target") {
                    for (i, raw) in content.lines().enumerate() {
                        let t = raw.trim();
                        if t.starts_with("ref:")
                            && (t.contains("github.event.pull_request.head")
                                || t.contains("github.head_ref"))
                        {
                            emit(i + 1, quote_of(raw), findings);
                        }
                    }
                }
            }
            "expr_injection" => {
                // Track run: blocks by indentation. A run
                // key's own line can carry the command; a
                // block scalar (|, >, and their chomping
                // variants) or a bare run: puts the command
                // on the following, deeper-indented lines.
                let mut run_indent: Option<usize> = None;
                for (i, raw) in content.lines().enumerate() {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    let indent = raw.len() - raw.trim_start().len();
                    if let Some(base) = run_indent {
                        if indent > base {
                            if has_event_expr(trimmed) {
                                emit(i + 1, quote_of(raw), findings);
                            }
                            continue;
                        }
                        run_indent = None;
                    }
                    let key = trimmed.strip_prefix("- ").unwrap_or(trimmed);
                    if let Some(rest) = key.strip_prefix("run:") {
                        let rest = rest.trim();
                        if has_event_expr(rest) {
                            emit(i + 1, quote_of(raw), findings);
                        }
                        if rest.is_empty()
                            || matches!(rest, "|" | ">" | "|-" | ">-" | "|+" | ">+")
                        {
                            run_indent = Some(indent);
                        }
                    }
                }
            }
            _ => unreachable!("check validated above"),
        }
    }
}

fn has_event_expr(text: &str) -> bool {
    text.contains("${{") && text.contains("github.event")
}
