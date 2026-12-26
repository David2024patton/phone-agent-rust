//! The Hugging Face hub search `Core` JNI exports (NG12,
//! 0.36.28): thin wires over pa-model-store's hub module.
//!
//! The shell owns the HTTP call, riding its own stack the
//! way the local download code does; everything that
//! decides what the request says and what the answer means
//! (URL building, response parsing, the fit estimate, the
//! error wording) lives in pa-model-store. Each export
//! records its work through the app diagnostic log, which
//! rides the telemetry heartbeat to our own collector
//! (Beacon); no query text is logged, only counts and
//! shapes, so nothing private leaves the phone.

use jni::objects::{JClass, JString};
use jni::sys::{jint, jlong};
use jni::JNIEnv;
use pa_model_store::{HubFormat, HubSort};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// `nativeHubConfigJson()`: the hub search settings as one
/// JSON object: the switch, the endpoint, the timeouts, the
/// debounce, the page size, and the response cap.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHubConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let json = serde_json::json!({
        "enabled": s.hub_search_enabled,
        "baseUrl": s.hub_search_base_url,
        "connectTimeoutMs": s.hub_search_connect_timeout_ms,
        "readTimeoutMs": s.hub_search_read_timeout_ms,
        "callTimeoutMs": s.hub_search_call_timeout_ms,
        "debounceMs": s.hub_search_debounce_ms,
        "pageSize": s.hub_search_page_size,
        "responseMaxBytes": s.hub_search_response_max_bytes,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeHubSearchUrl(String query, String format,
/// String sort, int limit)`: the full search URL for those
/// choices, built by pa-model-store. An unknown format or
/// sort word yields an empty string.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHubSearchUrl<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    query: JString<'local>,
    format: JString<'local>,
    sort: JString<'local>,
    limit: jint,
) -> JString<'local> {
    let query_text = jstring_to_string(&mut env, &query);
    let format_word = jstring_to_string(&mut env, &format);
    let sort_word = jstring_to_string(&mut env, &sort);
    let settings = state::settings_or_default();
    let url = match (
        HubFormat::from_wire(&format_word),
        HubSort::from_wire(&sort_word),
    ) {
        (Some(format), Some(sort)) => {
            let limit_u = u32::try_from(limit).unwrap_or(settings.hub_search_page_size);
            pa_model_store::build_url(&query_text, format, sort, limit_u, &settings)
        }
        _ => {
            state::diag_log(&format!(
                "hub search: refused unknown format or sort ({format_word}, {sort_word})"
            ));
            String::new()
        }
    };
    string_to_jstring(&mut env, &url)
}

/// `nativeHubParse(String body, String format, long
/// totalRamBytes, String abi)`: parse a hub response body
/// into the result rows the panel renders, as
/// `{"ok":true,"count":n,"models":[..]}` where each row
/// carries the repository, author, name, url, the compact
/// and raw counts, the parameter and download facts, the
/// fit verdict, and whether a Q4 estimate exists. A refused
/// body yields `{"ok":false,"error":".."}` in the
/// original's wording.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHubParse<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JString<'local>,
    format: JString<'local>,
    total_ram_bytes: jlong,
    abi: JString<'local>,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let format_word = jstring_to_string(&mut env, &format);
    let abi_text = jstring_to_string(&mut env, &abi);
    let settings = state::settings_or_default();
    let ram = u64::try_from(total_ram_bytes).unwrap_or(0);
    let json = match HubFormat::from_wire(&format_word) {
        Some(format) => match pa_model_store::parse_response(&body_text, format, &settings) {
            Ok(models) => {
                let supported = pa_model_store::device_supported(&abi_text);
                let rows: Vec<serde_json::Value> = models
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "repository": m.repository,
                            "author": m.author(),
                            "name": m.name(),
                            "url": m.url(),
                            "downloads": m.downloads,
                            "likes": m.likes,
                            "downloadsText": pa_model_store::compact_count(m.downloads),
                            "likesText": pa_model_store::compact_count(m.likes),
                            "parameters": m.parameters,
                            "parametersText": m.parameters.map(pa_model_store::compact_count),
                            "downloadBytes": m.download_bytes,
                            "downloadSizeText": m.download_bytes.map(pa_model_store::size_text),
                            "updated": m.updated,
                            "format": m.format.wire(),
                            "hasEstimate": m.parameters.is_some(),
                            "fits": m.likely_fits(supported, ram, &settings),
                        })
                    })
                    .collect();
                state::diag_log(&format!(
                    "hub search: parsed {} results for format {}",
                    rows.len(),
                    format.wire()
                ));
                serde_json::json!({ "ok": true, "count": rows.len(), "models": rows }).to_string()
            }
            Err(message) => {
                state::diag_log(&format!("hub search: response refused: {message}"));
                serde_json::json!({ "ok": false, "error": message }).to_string()
            }
        },
        None => {
            state::diag_log(&format!(
                "hub search: parse refused unknown format {format_word}"
            ));
            serde_json::json!({ "ok": false, "error": "unknown format" }).to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeHubErrorForStatus(int status)`: the plain-words
/// refusal for a non-success hub status, in the original's
/// exact wording.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHubErrorForStatus<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    status: jint,
) -> JString<'local> {
    let message = pa_model_store::error_for_status(u32::try_from(status).unwrap_or(0));
    string_to_jstring(&mut env, &message)
}
