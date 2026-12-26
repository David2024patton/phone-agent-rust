//! Resolution: find the workspace document, parse it,
//! check its trust fingerprint, and layer it over the
//! app settings when trusted.
//!
//! Layering order, matching the original loader: the
//! app settings are the base layer; the workspace
//! document merges over them. An untrusted or changed
//! document is parsed for a redacted preview only and
//! changes nothing. Diagnostics ride the `log` callback
//! with event names and counts only, never values.

use std::path::Path;

use pa_config::Settings;
use serde_json::Value;

use crate::document::{self, DocumentCaps};
use crate::fingerprint;
use crate::merge;
use crate::redact;
use crate::report::{ConfigRow, TrustState, WorkspaceConfigReport};
use crate::trust::TrustStore;

/// A short redacted display form of one value: compact
/// JSON, capped, and passed through the redactor with
/// the document's sensitive values.
fn display(value: &Value, marker: &str, sensitive: &std::collections::BTreeSet<String>) -> String {
    let text = match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let capped: String = text.chars().take(80).collect();
    redact::redact_with(&capped, marker, sensitive)
}

/// Resolve the workspace at `workspace_dir` against the
/// app `settings`. `files_dir` holds the trust store.
/// `log` receives diag lines (event names and counts).
pub fn resolve(
    workspace_dir: &Path,
    files_dir: &Path,
    settings: &Settings,
    log: &mut dyn FnMut(&str),
) -> WorkspaceConfigReport {
    let marker = settings.workspace_config_redaction_marker.clone();
    let base = WorkspaceConfigReport {
        state: TrustState::Absent,
        file_name: String::new(),
        fingerprint: String::new(),
        fingerprint_short: String::new(),
        approved_fingerprint: String::new(),
        rows: Vec::new(),
        warnings: Vec::new(),
        refusal: String::new(),
        sensitive_count: 0,
        extra: serde_json::Map::new(),
        effective: settings.clone(),
    };
    if !settings.workspace_config_enabled {
        return WorkspaceConfigReport {
            state: TrustState::Disabled,
            ..base
        };
    }
    let mut warnings = Vec::new();
    let mut found: Option<(String, std::path::PathBuf)> = None;
    for name in &settings.workspace_config_file_names {
        let candidate = workspace_dir.join(name);
        if candidate.is_file() {
            if found.is_some() {
                warnings.push(format!(
                    "{}: {} takes precedence over {}.",
                    settings.workspace_config_workspace_layer_label,
                    found.as_ref().map(|(n, _)| n.clone()).unwrap_or_default(),
                    name
                ));
            } else {
                found = Some((name.clone(), candidate));
            }
        }
    }
    let Some((file_name, path)) = found else {
        return WorkspaceConfigReport { warnings, ..base };
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        log(&format!(
            "{}: document unreadable",
            crate::EVENT_DOCUMENT_REFUSED
        ));
        return WorkspaceConfigReport {
            state: TrustState::Refused,
            file_name,
            warnings,
            refusal: "The document could not be read.".to_owned(),
            ..base
        };
    };
    let fp = fingerprint::fingerprint(&text);
    let jsonc = file_name.ends_with(".jsonc");
    let parsed = match document::parse(
        &text,
        &file_name,
        jsonc,
        DocumentCaps::from_settings(settings),
    ) {
        Ok(value) => value,
        Err(error) => {
            log(&format!(
                "{}: parse refused at line {} column {}",
                crate::EVENT_DOCUMENT_REFUSED,
                error.line,
                error.column
            ));
            return WorkspaceConfigReport {
                state: TrustState::Refused,
                file_name,
                fingerprint: fp.clone(),
                fingerprint_short: fingerprint::short(&fp),
                warnings,
                refusal: error.to_string(),
                ..base
            };
        }
    };
    let sensitive = redact::sensitive_values(&parsed);
    let workspace_key = workspace_dir.to_string_lossy().into_owned();
    let store = TrustStore::load(&files_dir.join(&settings.workspace_config_trust_file_name));
    let approved = store.approved(&workspace_key).map(str::to_owned);
    let state = match approved.as_deref() {
        Some(a) if a == fp => TrustState::Trusted,
        Some(_) => TrustState::Changed,
        None => TrustState::Untrusted,
    };
    let trusted = state == TrustState::Trusted;
    log(&format!(
        "{}: keys={} sensitive={} trusted={}",
        crate::EVENT_DOCUMENT_FOUND,
        parsed.as_object().map(|o| o.len()).unwrap_or(0),
        sensitive.len(),
        trusted
    ));
    if !trusted {
        log(&format!("{}: state={:?}", crate::EVENT_TRUST_PROMPT, state));
    }

    let app_json = serde_json::to_value(settings).unwrap_or(Value::Null);
    let mut rows = Vec::new();
    let mut extra = serde_json::Map::new();
    if let (Value::Object(doc), Value::Object(app)) = (&parsed, &app_json) {
        for (key, doc_value) in doc {
            let in_app = app.contains_key(key);
            if !in_app {
                if trusted {
                    extra.insert(key.clone(), doc_value.clone());
                }
                rows.push(ConfigRow {
                    key: key.clone(),
                    app_value: String::new(),
                    workspace_value: display(doc_value, &marker, &sensitive),
                    effective_source: if trusted {
                        settings.workspace_config_workspace_layer_label.clone()
                    } else {
                        settings.workspace_config_app_layer_label.clone()
                    },
                });
                continue;
            }
            let effective_here = if trusted {
                settings.workspace_config_workspace_layer_label.clone()
            } else {
                settings.workspace_config_app_layer_label.clone()
            };
            rows.push(ConfigRow {
                key: key.clone(),
                app_value: display(&app[key], &marker, &sensitive),
                workspace_value: display(doc_value, &marker, &sensitive),
                effective_source: effective_here,
            });
        }
    }

    let effective = if trusted {
        let merged = merge::merge(Some(app_json), parsed.clone());
        log(&format!(
            "{}: keys={}",
            crate::EVENT_DOCUMENT_APPLIED,
            parsed.as_object().map(|o| o.len()).unwrap_or(0)
        ));
        serde_json::from_value::<Settings>(merged).unwrap_or_else(|_| settings.clone())
    } else {
        settings.clone()
    };

    WorkspaceConfigReport {
        state,
        file_name,
        fingerprint_short: fingerprint::short(&fp),
        fingerprint: fp,
        approved_fingerprint: approved.unwrap_or_default(),
        rows,
        warnings,
        refusal: String::new(),
        sensitive_count: sensitive.len(),
        extra,
        effective,
    }
}

/// Approve the workspace document's current fingerprint:
/// parse it, store its fingerprint, and resolve again.
/// Returns the fresh report, or the refused report when
/// the document does not parse (a broken document cannot
/// be approved into effect).
pub fn approve(
    workspace_dir: &Path,
    files_dir: &Path,
    settings: &Settings,
    log: &mut dyn FnMut(&str),
) -> WorkspaceConfigReport {
    let report = resolve(workspace_dir, files_dir, settings, log);
    if report.state == TrustState::Untrusted || report.state == TrustState::Changed {
        let workspace_key = workspace_dir.to_string_lossy().into_owned();
        let mut store =
            TrustStore::load(&files_dir.join(&settings.workspace_config_trust_file_name));
        if store.approve(&workspace_key, &report.fingerprint).is_ok() {
            log(&format!(
                "{}: fingerprint={}",
                crate::EVENT_TRUST_APPROVED,
                report.fingerprint_short
            ));
            return resolve(workspace_dir, files_dir, settings, log);
        }
    }
    report
}
