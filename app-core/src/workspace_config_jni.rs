//! The workspace config document `Core` JNI exports
//! (NG33, 0.36.49): thin wires over pa-workspace-config.
//!
//! The shell passes the workspace folder and the app
//! files folder; everything that decides what the
//! document means (the JSONC parser, the layering, the
//! trust fingerprint, the redaction) lives in
//! pa-workspace-config. The report JSON is redacted by
//! construction before it crosses this seam, and the
//! diag lines written here carry event names and counts
//! only, never config values, so nothing private rides
//! the telemetry heartbeat to our own collector (Beacon).

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_workspace_config::WorkspaceConfigReport;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

fn report_json(report: &WorkspaceConfigReport, settings: &pa_config::Settings) -> String {
    let state_word = match report.state {
        pa_workspace_config::TrustState::Disabled => "disabled",
        pa_workspace_config::TrustState::Absent => "absent",
        pa_workspace_config::TrustState::Trusted => "trusted",
        pa_workspace_config::TrustState::Untrusted => "untrusted",
        pa_workspace_config::TrustState::Changed => "changed",
        pa_workspace_config::TrustState::Refused => "refused",
    };
    let rows: Vec<serde_json::Value> = report
        .rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "key": row.key,
                "appValue": row.app_value,
                "workspaceValue": row.workspace_value,
                "effectiveSource": row.effective_source,
            })
        })
        .collect();
    // U13: the tool gate summary for the shell. The gate
    // is parsed from the same trusted extra map the run
    // path gates on; counts and the can edit flag only,
    // never the document values behind them.
    let settings_now = settings.clone();
    let known: Vec<String> = pa_pals::known_families()
        .iter()
        .map(|family| family.id.to_owned())
        .collect();
    let known_refs: Vec<&str> = known.iter().map(String::as_str).collect();
    let gate = pa_workspace_config::ToolGate::from_extra(&report.extra, &settings_now, &known_refs);
    let gating_allowed = gate.allowed_families(&known, &settings_now).len();
    serde_json::json!({
        "gatingActive": gate.active,
        "gatingCanEdit": gate.can_edit,
        "gatingAllowedFamilies": gating_allowed,
        "state": state_word,
        "fileName": report.file_name,
        "fingerprint": report.fingerprint,
        "fingerprintShort": report.fingerprint_short,
        "approvedFingerprintShort": pa_workspace_config::fingerprint::short(
            &report.approved_fingerprint
        ),
        "rows": rows,
        "warnings": report.warnings,
        "refusal": report.refusal,
        "sensitiveCount": report.sensitive_count,
        "effectiveMaxTokens": report.effective.max_tokens,
        "appMaxTokens": settings.max_tokens,
        "appLayerLabel": settings.workspace_config_app_layer_label,
        "workspaceLayerLabel": settings.workspace_config_workspace_layer_label,
        "dirName": settings.workspace_config_dir_name,
    })
    .to_string()
}

fn resolve(workspace_dir: &str, files_dir: &str, approve: bool) -> String {
    let settings = state::settings_or_default();
    let workspace = PathBuf::from(workspace_dir);
    let files = PathBuf::from(files_dir);
    let mut log = |line: &str| state::diag_log(line);
    let report = if approve {
        pa_workspace_config::approve(&workspace, &files, &settings, &mut log)
    } else {
        pa_workspace_config::resolve(&workspace, &files, &settings, &mut log)
    };
    report_json(&report, &settings)
}

/// `nativeWorkspaceConfigJson(String workspaceDir,
/// String filesDir)`: the resolution report as one JSON
/// object: trust state, fingerprints, redacted rows,
/// warnings, and the effective caps.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWorkspaceConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    workspace_dir: JString<'local>,
    files_dir: JString<'local>,
) -> JString<'local> {
    let workspace = jstring_to_string(&mut env, &workspace_dir);
    let files = jstring_to_string(&mut env, &files_dir);
    let json = resolve(&workspace, &files, false);
    string_to_jstring(&mut env, &json)
}

/// `nativeWorkspaceConfigApprove(String workspaceDir,
/// String filesDir)`: store the current fingerprint as
/// approved and return the fresh report, in which the
/// document is trusted and in effect.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWorkspaceConfigApprove<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    workspace_dir: JString<'local>,
    files_dir: JString<'local>,
) -> JString<'local> {
    let workspace = jstring_to_string(&mut env, &workspace_dir);
    let files = jstring_to_string(&mut env, &files_dir);
    let json = resolve(&workspace, &files, true);
    string_to_jstring(&mut env, &json)
}
