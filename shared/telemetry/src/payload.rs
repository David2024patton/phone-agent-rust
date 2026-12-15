//! Building one pulse payload as JSON.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use pa_config::Settings;
use pa_diagnostics::{read_text_capped, tail_text, DIAG_LOG_FILE, STEP_FILE};
use serde_json::{Map, Value};

use crate::telemetry::STEP_CAP_CHARS;

/// Build one pulse payload as a JSON string with exactly the
/// Java's keys and no others: `id` (install id), `ts` (millis
/// since the epoch), `event`, `app` (app version), `device`,
/// `android`, `step` (step marker capped at
/// [`STEP_CAP_CHARS`]), and `diag` (diag log tail per the
/// settings tail limits). Never any chat content.
pub(crate) fn build_payload(
    files_dir: &Path,
    settings: &Settings,
    install_id: &str,
    event: &str,
    app_version: &str,
    device: &str,
    android: &str,
) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut obj = Map::new();
    obj.insert("id".to_string(), Value::String(install_id.to_string()));
    obj.insert("ts".to_string(), Value::Number(ts.into()));
    obj.insert("event".to_string(), Value::String(event.to_string()));
    obj.insert("app".to_string(), Value::String(app_version.to_string()));
    obj.insert("device".to_string(), Value::String(device.to_string()));
    obj.insert("android".to_string(), Value::String(android.to_string()));
    obj.insert(
        "step".to_string(),
        Value::String(read_text_capped(&files_dir.join(STEP_FILE), STEP_CAP_CHARS)),
    );
    obj.insert(
        "diag".to_string(),
        Value::String(tail_text(
            &files_dir.join(DIAG_LOG_FILE),
            settings.diag_tail_lines as usize,
            settings.diag_tail_chars as usize,
        )),
    );
    Value::Object(obj).to_string()
}
