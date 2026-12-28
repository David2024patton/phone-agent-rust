//! The safetensors conversion `Core` JNI exports (KG14,
//! 0.36.74): thin wires over pa-model-store's safetensors
//! module. The shell copies the picked model folder into
//! the app folder and calls these; everything that decides
//! whether the folder converts and what the GGUF says
//! lives in pa-model-store. Diagnostics record counts and
//! shapes only, never tensor or tokenizer content.

use std::path::Path;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_model_store::safetensors;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// `nativeSafetensorsConfigJson()`: the safetensors
/// settings as one JSON object: the switch and the
/// supported architecture words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSafetensorsConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let json = serde_json::json!({
        "enabled": s.safetensors_enabled,
        "architectures": s.safetensors_supported_architectures,
        "storageMultiple": s.safetensors_storage_multiple,
        "perfSampleIntervalMs": s.perf_sample_interval_ms,
        "perfHistorySamples": s.perf_history_samples,
        "perfHistoryGapResetMs": s.perf_history_gap_reset_ms,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSafetensorsPlanJson(String dir)`: validate a
/// copied model folder and report the conversion plan as
/// `{"ok":true,...}` with the architecture, name, tensor
/// and parameter counts, and the byte facts; a refusal is
/// `{"ok":false,"error":".."}` in the converter's plain
/// wording.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSafetensorsPlanJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    dir: JString<'local>,
) -> JString<'local> {
    let dir_text = jstring_to_string(&mut env, &dir);
    let settings = state::settings_or_default();
    let json = if !settings.safetensors_enabled {
        serde_json::json!({ "ok": false, "error": "Safetensors models are turned off in settings." })
            .to_string()
    } else {
        match safetensors::inspect_folder(Path::new(&dir_text), &settings) {
            Ok(plan) => {
                state::diag_log(&format!(
                    "safetensors plan: arch {}, {} tensors, {} parameters",
                    plan.config.architecture,
                    plan.tensors.len(),
                    plan.total_parameters
                ));
                serde_json::json!({
                    "ok": true,
                    "architecture": plan.config.architecture,
                    "name": plan.config.name,
                    "tensorCount": plan.tensors.len(),
                    "parameters": plan.total_parameters,
                    "sourceBytes": plan.source_bytes,
                    "outputEstimateBytes": plan.output_estimate_bytes,
                    "storageNeededBytes": plan.storage_needed_bytes,
                })
                .to_string()
            }
            Err(message) => {
                state::diag_log(&format!("safetensors plan refused: {message}"));
                serde_json::json!({ "ok": false, "error": message }).to_string()
            }
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSafetensorsConvertJson(String dir, String out)`:
/// convert the folder to a GGUF at `out`, returning
/// `{"ok":true,"outputBytes":n,...}` or the refusal JSON.
/// Runs on the shell's worker thread; the conversion of a
/// real model takes minutes.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSafetensorsConvertJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    dir: JString<'local>,
    out: JString<'local>,
) -> JString<'local> {
    let dir_text = jstring_to_string(&mut env, &dir);
    let out_text = jstring_to_string(&mut env, &out);
    let settings = state::settings_or_default();
    let json = if !settings.safetensors_enabled {
        serde_json::json!({ "ok": false, "error": "Safetensors models are turned off in settings." })
            .to_string()
    } else {
        match safetensors::convert_folder(Path::new(&dir_text), Path::new(&out_text), &settings) {
            Ok(report) => {
                state::diag_log(&format!(
                    "safetensors convert: arch {}, {} tensors, {} output bytes",
                    report.architecture, report.tensor_count, report.output_bytes
                ));
                serde_json::json!({
                    "ok": true,
                    "architecture": report.architecture,
                    "name": report.name,
                    "tensorCount": report.tensor_count,
                    "parameters": report.total_parameters,
                    "outputBytes": report.output_bytes,
                })
                .to_string()
            }
            Err(message) => {
                state::diag_log(&format!("safetensors convert refused: {message}"));
                serde_json::json!({ "ok": false, "error": message }).to_string()
            }
        }
    };
    string_to_jstring(&mut env, &json)
}
