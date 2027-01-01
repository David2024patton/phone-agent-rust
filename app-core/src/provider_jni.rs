//! The cloud provider `Core` JNI exports: the native
//! provider methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::threads_jni`: gather the arguments, call
//! pa-cloud-brain (module 16-cloud-brain, which owns the
//! behavior), and hand the result back as JSON or plain
//! text. No provider logic lives here.
//!
//! Stream sessions are the one stateful piece: a session is
//! created with `nativeProviderStreamNew`, fed raw reply
//! bytes as they arrive, and freed with
//! `nativeProviderStreamFree`. Sessions live in a static map
//! keyed by an opaque `jlong` handle the shell holds. An
//! unknown handle is a plain empty answer ("" or false),
//! never a panic, exactly like a missing setup elsewhere in
//! this crate.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_cloud_brain::StreamSession;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Live stream sessions by handle.
static STREAMS: OnceLock<Mutex<HashMap<jlong, StreamSession>>> = OnceLock::new();

/// Next stream handle to hand out. Handles start at 1 so 0
/// can mean "no session" on the Java side.
static NEXT_STREAM_ID: AtomicI64 = AtomicI64::new(1);

/// Lock the stream map, building it on first use. A poisoned
/// lock still yields its contents; one bad stream call must
/// not wedge the rest.
fn streams() -> std::sync::MutexGuard<'static, HashMap<jlong, StreamSession>> {
    STREAMS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// `nativeProviderPresetsJson()`: the shipped preset
/// catalog as `{"presets":[{id,name,baseUrl,altBaseUrl,
/// keyPolicy,wire,defaultModel,rateLine,freeShelf,
/// defaultModelWindow}]}`. The `wire` word is the pin
/// name of the wire the preset's door speaks (NG10 R3).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderPresetsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let mut presets: Vec<serde_json::Value> = pa_cloud_brain::presets()
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "baseUrl": p.base_url,
                "altBaseUrl": p.alt_base_url,
                "keyPolicy": p.key_policy.as_str(),
                "wire": p.wire,
                "defaultModel": p.default_model,
                "rateLine": p.rate_line,
                "freeShelf": p.free_shelf,
                "defaultModelWindow": p.default_model_window,
            })
        })
        .collect();
    // Phase 14 step 1: the server provider (the user's home
    // computer as an API door) is shaped from the named
    // server_provider_* settings and appended to the same
    // catalog, so the shell's one preset habit lists it.
    // Shaping diag lines go to the diag log (counts and door
    // slots only, never an address).
    let settings = state::settings_or_default();
    let shaped = pa_cloud_brain::shape_server_provider(
        &pa_cloud_brain::ServerConfig::from_settings(&settings),
    );
    for line in &shaped.diag_lines {
        state::diag_log(line);
    }
    if let Some(p) = &shaped.preset {
        presets.push(serde_json::json!({
            "id": p.id,
            "name": p.name,
            "baseUrl": p.base_url,
            "altBaseUrl": p.alt_base_url,
            "keyPolicy": p.key_policy.as_str(),
            "wire": p.wire,
            "defaultModel": p.default_model,
            "rateLine": p.rate_line,
            "freeShelf": p.free_shelf,
            "defaultModelWindow": p.default_model_window,
        }));
    }
    let json = serde_json::json!({ "presets": presets }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderConfigJson()`: the provider timeouts and
/// limits from Settings as `{"connectTimeoutMs":..,
/// "readTimeoutMs":..,"probeTimeoutMs":..,
/// "probeMaxTokens":..}`, plus the harness pool's
/// settings under the `harness*` keys, plus the stream
/// stall guard's windows under the `streamStall*` keys
/// (KG18). The guard is an activity watchdog, not a clock
/// on the run: it fires only when no bytes have arrived
/// for the whole window, never on a slow but living
/// stream, which is the original's own behavior for a
/// dead stream.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let json = serde_json::json!({
        "connectTimeoutMs": s.provider_connect_timeout_ms,
        "readTimeoutMs": s.provider_read_timeout_ms,
        "probeTimeoutMs": s.provider_probe_timeout_ms,
        "probeMaxTokens": s.provider_probe_max_tokens,
        "keyPoolMaxKeys": s.provider_key_pool_max_keys,
        "keyPoolMaxIdChars": s.provider_key_pool_max_id_chars,
        "keyPoolMaxLabelChars": s.provider_key_pool_max_label_chars,
        "keyPoolMaxValueChars": s.provider_key_pool_max_value_chars,
        "harnessEnabled": s.harness_enabled,
        "harnessProbeEnabled": s.harness_probe_enabled,
        "harnessZenBaseUrl": s.harness_zen_base_url,
        "harnessKiloBaseUrl": s.harness_kilo_base_url,
        "harnessPollinationsBaseUrl": s.harness_pollinations_base_url,
        "harnessDefaultModel": s.harness_default_model,
        "harnessCatalogSourceTag": s.harness_catalog_source_tag,
        "harnessProbeConnectTimeoutMs": s.harness_probe_connect_timeout_ms,
        "harnessProbeWriteTimeoutMs": s.harness_probe_write_timeout_ms,
        "harnessProbeReadTimeoutMs": s.harness_probe_read_timeout_ms,
        "harnessProbeMaxTokens": s.harness_probe_max_tokens,
        "harnessAnonymousReferer": s.harness_anonymous_referer,
        "providerHeadersMax": s.provider_headers_max,
        "providerHeaderNameMaxChars": s.provider_header_name_max_chars,
        "providerHeaderValueMaxChars": s.provider_header_value_max_chars,
        "providerProxyHostMaxChars": s.provider_proxy_host_max_chars,
        "providerProxyDefaultPort": s.provider_proxy_default_port,
        "providerProxyUsernameMaxChars": s.provider_proxy_username_max_chars,
        "providerProxyPasswordMaxChars": s.provider_proxy_password_max_chars,
        "streamStallEnabled": s.provider_stream_stall_enabled,
        "streamStallTimeoutSeconds": s.provider_stream_stall_timeout_seconds,
        "streamStallLocalTimeoutSeconds": s.provider_stream_stall_local_timeout_seconds,
        "streamStallFirstOutputSeconds": s.provider_stream_stall_first_output_seconds,
        "streamStallSelfHostedFirstOutputSeconds": s.provider_stream_stall_self_hosted_first_output_seconds,
        "streamStallCheckIntervalMs": s.provider_stream_stall_check_interval_ms,
        "thinkingDefaultLevel": s.thinking_default_level,
        "thinkingCustomLevelsMax": s.thinking_custom_levels_max,
        "thinkingCustomLevelNameMaxChars": s.thinking_custom_level_name_max_chars,
        "thinkingMappingMaxChars": s.thinking_mapping_max_chars,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderOrderConfigJson()`: the Providers list
/// order caps from Settings as `{"maxEntries":..,
/// "maxIdChars":..}` (U4).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderOrderConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    string_to_jstring(&mut env, &pa_cloud_brain::provider_order_config_json(&s))
}

/// `nativeProviderOrderApplyJson(idsJson, orderJson)`: the
/// provider ids in display order under the persisted order
/// (U4), as a JSON list of strings. A malformed stored order
/// reads as empty and the incoming order stands; the decode
/// outcome is written to the diag channel as counts only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderOrderApplyJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    ids_json: JString<'local>,
    order_json: JString<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let ids = parse_id_list(&jstring_to_string(&mut env, &ids_json));
    let order_raw = jstring_to_string(&mut env, &order_json);
    let raw = if order_raw.is_empty() {
        None
    } else {
        Some(order_raw.as_str())
    };
    let (order, diag) = pa_cloud_brain::decode_order(raw, &s);
    if diag.malformed || diag.dropped_overlong > 0 || diag.dropped_over_cap > 0 {
        state::diag_log(&format!(
            "provider order: stored order decoded with drops (malformed {}, overlong {}, over cap {})",
            diag.malformed, diag.dropped_overlong, diag.dropped_over_cap
        ));
    }
    let ordered = pa_cloud_brain::apply_order(&ids, &order);
    string_to_jstring(
        &mut env,
        &serde_json::to_string(&ordered).unwrap_or_else(|_| "[]".to_owned()),
    )
}

/// `nativeProviderOrderMoveJson(orderJson, availableJson,
/// visibleJson, id, direction)`: one reorder step (U4). The
/// answer is the new complete order as a JSON list of
/// strings, ready to persist; a step that cannot move
/// returns the complete order unchanged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderOrderMoveJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    order_json: JString<'local>,
    available_json: JString<'local>,
    visible_json: JString<'local>,
    id: JString<'local>,
    direction: jint,
) -> JString<'local> {
    let s = state::settings_or_default();
    let order_raw = jstring_to_string(&mut env, &order_json);
    let raw = if order_raw.is_empty() {
        None
    } else {
        Some(order_raw.as_str())
    };
    let (order, _diag) = pa_cloud_brain::decode_order(raw, &s);
    let available = parse_id_list(&jstring_to_string(&mut env, &available_json));
    let visible = parse_id_list(&jstring_to_string(&mut env, &visible_json));
    let id = jstring_to_string(&mut env, &id);
    let moved = pa_cloud_brain::move_order(&order, &available, &visible, &id, direction, &s);
    state::diag_log(&format!(
        "provider order: move step done (entries {})",
        moved.len()
    ));
    string_to_jstring(&mut env, &pa_cloud_brain::encode_order(&moved, &s))
}

/// The harness pool config built from the current
/// settings, the way every `nativeHarness*` export below
/// starts.
fn harness_cfg() -> pa_cloud_brain::HarnessConfig {
    pa_cloud_brain::HarnessConfig::from_settings(&state::settings_or_default())
}

/// Parse a JSON array of id strings (the stored pool ids,
/// or the user's custom model ids). Bad input, or entries
/// that are not strings, yield what parses; a wholly bad
/// string yields an empty list, never a panic.
fn parse_id_list(text: &str) -> Vec<String> {
    serde_json::from_str::<Vec<serde_json::Value>>(text)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// `nativeProviderBuildRequestJson(String messagesJson,
/// String model, int maxTokens, String thinkingPatchJson,
/// String mappingPatchJson)`: the chat completions
/// request body for those messages, with the NG10 thinking
/// patch merged in and then the R5 custom mapping patch
/// (the evaluated CEL object, or "" on the native path)
/// merged over it, or "" when the messages JSON does not
/// parse (with a diag line saying so).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderBuildRequestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    messages_json: JString<'local>,
    model: JString<'local>,
    max_tokens: jint,
    thinking_patch_json: JString<'local>,
    mapping_patch_json: JString<'local>,
) -> JString<'local> {
    let messages_text = jstring_to_string(&mut env, &messages_json);
    let model_text = jstring_to_string(&mut env, &model);
    let patch_text = jstring_to_string(&mut env, &thinking_patch_json);
    let mapping_text = jstring_to_string(&mut env, &mapping_patch_json);
    let cap = max_tokens.max(0) as u32;
    let body = pa_cloud_brain::build_body_from_json(&messages_text, &model_text, cap)
        .map(|body| pa_cloud_brain::merge_patch(body, &patch_text))
        .map(|body| pa_cloud_brain::merge_mapping_patch(body, &mapping_text));
    match body {
        Some(body) => string_to_jstring(&mut env, &body),
        None => {
            state::diag_log(
                "provider: request not built, the messages JSON did not parse as [{role, content}]",
            );
            string_to_jstring(&mut env, "")
        }
    }
}

/// `nativeProviderBuildWireRequestJson(String messagesJson,
/// String model, int maxTokens, String toolsJson,
/// String wireToken, String thinkingPatchJson,
/// String mappingPatchJson)`: the request body for those
/// messages in the shape of the wire the token names, with
/// the NG10 thinking patch merged in and then the R5
/// custom mapping patch merged over it, or "" when the
/// messages JSON (or a non-empty tools JSON) does not
/// parse (with a diag line saying so).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderBuildWireRequestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    messages_json: JString<'local>,
    model: JString<'local>,
    max_tokens: jint,
    tools_json: JString<'local>,
    wire_token: JString<'local>,
    thinking_patch_json: JString<'local>,
    mapping_patch_json: JString<'local>,
) -> JString<'local> {
    let messages_text = jstring_to_string(&mut env, &messages_json);
    let model_text = jstring_to_string(&mut env, &model);
    let tools_text = jstring_to_string(&mut env, &tools_json);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let patch_text = jstring_to_string(&mut env, &thinking_patch_json);
    let mapping_text = jstring_to_string(&mut env, &mapping_patch_json);
    let cap = max_tokens.max(0) as u32;
    let wire = pa_cloud_brain::Wire::from_token(&token_text);
    let body = pa_cloud_brain::build_wire_body_from_json(
        &messages_text,
        &model_text,
        cap,
        &tools_text,
        wire,
        &patch_text,
    )
    .map(|body| pa_cloud_brain::merge_mapping_patch(body, &mapping_text));
    match body {
        Some(body) => string_to_jstring(&mut env, &body),
        None => {
            state::diag_log(
                "provider: wire request not built, the messages JSON did not parse as [{role, content}]",
            );
            string_to_jstring(&mut env, "")
        }
    }
}

/// `nativeHarnessFallbackPoolJson()`: the fallback harness
/// pool (the configured default model on Kilo, plus the
/// Pollinations model) as a pool JSON array string.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessFallbackPoolJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let cfg = harness_cfg();
    let json = pa_cloud_brain::pool_to_json(&pa_cloud_brain::fallback_pool(&cfg));
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessPoolJson(String storedTag,
/// String storedIdsJson)`: the harness pool in force for a
/// stored source tag and a stored id list (a JSON array of
/// id strings), as a pool JSON array string. A stale tag or
/// a bad or empty id list yields the fallback pool.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessPoolJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    stored_tag: JString<'local>,
    stored_ids_json: JString<'local>,
) -> JString<'local> {
    let tag_text = jstring_to_string(&mut env, &stored_tag);
    let ids_text = jstring_to_string(&mut env, &stored_ids_json);
    let cfg = harness_cfg();
    let stored_ids = parse_id_list(&ids_text);
    let pool = pa_cloud_brain::effective_pool(&cfg, &tag_text, &stored_ids);
    let json = pa_cloud_brain::pool_to_json(&pool);
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessKiloFilterJson(String body)`: filter one
/// Kilo `/models` body to the free tool-capable model ids,
/// as `{"models":[...]}`; on a body that cannot be read or
/// leaves no survivors, `{"error":"..."}` with the plain
/// words from pa-cloud-brain.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessKiloFilterJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JString<'local>,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let json = match pa_cloud_brain::filter_kilo_free_models(&body_text) {
        Ok(models) => serde_json::json!({ "models": models }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessRouteJson(String poolJson,
/// String modelId)`: the route a model rides in the pool,
/// as `{"route":"kilo"}` or `{"route":"pollinations"}`;
/// `{}` when the model is not pooled.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessRouteJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pool_json: JString<'local>,
    model_id: JString<'local>,
) -> JString<'local> {
    let pool_text = jstring_to_string(&mut env, &pool_json);
    let model_text = jstring_to_string(&mut env, &model_id);
    let pool = pa_cloud_brain::pool_from_json(&pool_text);
    let json = match pa_cloud_brain::route_for(&pool, &model_text) {
        Some(route) => serde_json::json!({ "route": route.as_str() }).to_string(),
        None => "{}".to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessSanitize(String poolJson,
/// String customIdsJson, String savedModel)`: the model a
/// saved choice should become under this pool and the
/// user's custom ids, as a plain string.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessSanitize<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pool_json: JString<'local>,
    custom_ids_json: JString<'local>,
    saved_model: JString<'local>,
) -> JString<'local> {
    let pool_text = jstring_to_string(&mut env, &pool_json);
    let custom_text = jstring_to_string(&mut env, &custom_ids_json);
    let saved_text = jstring_to_string(&mut env, &saved_model);
    let cfg = harness_cfg();
    let pool = pa_cloud_brain::pool_from_json(&pool_text);
    let custom_ids = parse_id_list(&custom_text);
    let model = pa_cloud_brain::sanitize_model(&cfg, &pool, &custom_ids, &saved_text);
    string_to_jstring(&mut env, &model)
}

/// `nativeHarnessZenGateJson(String poolJson,
/// String customIdsJson, String modelId)`: the Zen gate
/// verdict as `{"ok":true}`, or `{"error":"..."}` with the
/// plain refusal wording when the model may not be sent.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessZenGateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pool_json: JString<'local>,
    custom_ids_json: JString<'local>,
    model_id: JString<'local>,
) -> JString<'local> {
    let pool_text = jstring_to_string(&mut env, &pool_json);
    let custom_text = jstring_to_string(&mut env, &custom_ids_json);
    let model_text = jstring_to_string(&mut env, &model_id);
    let pool = pa_cloud_brain::pool_from_json(&pool_text);
    let custom_ids = parse_id_list(&custom_text);
    let json = match pa_cloud_brain::zen_gate(&pool, &custom_ids, &model_text) {
        Ok(()) => serde_json::json!({ "ok": true }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessCardJson(String poolJson, boolean cardEnabled,
/// boolean isActive)`: the built-in provider card decision
/// (U7) as one JSON object: name, presetId, builtIn,
/// totalModels, enabledModels, serving, active, and the
/// exact statusLine, all computed by the core from the
/// real pool the serving provider would use. A pool that
/// parses to nothing is an empty pool, and the card then
/// reports not serving, with a diag line saying so.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessCardJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pool_json: JString<'local>,
    card_enabled: jboolean,
    is_active: jboolean,
) -> JString<'local> {
    let pool_text = jstring_to_string(&mut env, &pool_json);
    let pool = pa_cloud_brain::pool_from_json(&pool_text);
    let cfg = harness_cfg();
    let card =
        pa_cloud_brain::card_status(&cfg, &pool, card_enabled == JNI_TRUE, is_active == JNI_TRUE);
    if !card.serving && pool.is_empty() {
        state::diag_log("harness card: pool is empty, the card reports not serving");
    }
    string_to_jstring(&mut env, &card.to_json().to_string())
}

/// `nativeHarnessProbePlanJson(String modelId)`: the wire
/// probe plan for one model, as a JSON array of
/// `{"wire":..,"url":..,"body":..}` objects (the body as a
/// string). "[]" when probing is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessProbePlanJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    model_id: JString<'local>,
) -> JString<'local> {
    let model_text = jstring_to_string(&mut env, &model_id);
    let cfg = harness_cfg();
    let steps: Vec<serde_json::Value> = pa_cloud_brain::probe_plan(&cfg, &model_text)
        .iter()
        .map(|step| {
            serde_json::json!({
                "wire": step.wire.token(),
                "url": step.url,
                "body": step.body,
            })
        })
        .collect();
    let json = serde_json::to_string(&steps).unwrap_or_else(|_| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessProbeAccepts(int status, String body)`:
/// true when a probe reply counts as the model answering
/// on that wire (a 2xx that is not an Anthropic-shaped
/// error body).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessProbeAccepts<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    status: jint,
    body: JString<'local>,
) -> jboolean {
    let body_text = jstring_to_string(&mut env, &body);
    let status_u16 = u16::try_from(status).unwrap_or(0);
    if pa_cloud_brain::probe_accepts(status_u16, &body_text) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeHarnessWireToken(String pinName)`: the short
/// wire token ("chat", "anthropic", or "responses") for a
/// stored pin name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessWireToken<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pin_name: JString<'local>,
) -> JString<'local> {
    let pin_text = jstring_to_string(&mut env, &pin_name);
    let token = pa_cloud_brain::Wire::from_pin_name(&pin_text).token();
    string_to_jstring(&mut env, token)
}

/// `nativeHarnessPinName(String wireToken)`: the stored
/// pin name for a short wire token.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessPinName<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    wire_token: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &wire_token);
    let pin = pa_cloud_brain::Wire::from_token(&token_text).pin_name();
    string_to_jstring(&mut env, pin)
}

/// `nativeHarnessZenUrlJson(String wireToken)`: the Zen
/// door for one wire as `{"base":..,"path":..}`: the base
/// the wire posts to (the Anthropic base has its `/v1`
/// segment stripped) and the path under it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessZenUrlJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    wire_token: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &wire_token);
    let cfg = harness_cfg();
    let wire = pa_cloud_brain::Wire::from_token(&token_text);
    let json = serde_json::json!({
        "base": pa_cloud_brain::zen_base_for_wire(&cfg.zen_base_url, wire),
        "path": pa_cloud_brain::wire_path(wire),
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeHarnessBranded(String presetId, String baseUrl,
/// String name)`: true when the door is the OpenCode Zen
/// door by preset id, base URL, or display name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHarnessBranded<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    preset_id: JString<'local>,
    base_url: JString<'local>,
    name: JString<'local>,
) -> jboolean {
    let preset_text = jstring_to_string(&mut env, &preset_id);
    let url_text = jstring_to_string(&mut env, &base_url);
    let name_text = jstring_to_string(&mut env, &name);
    if pa_cloud_brain::is_opencode_branded(&preset_text, &url_text, &name_text) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeProviderStreamNew()`: a fresh stream session;
/// returns its handle.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamNew(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    let id = NEXT_STREAM_ID.fetch_add(1, Ordering::Relaxed);
    streams().insert(id, StreamSession::new());
    id
}

/// `nativeProviderStreamNewWire(String wireToken)`: a
/// fresh stream session speaking the wire the token names
/// ("chat", "anthropic", or "responses"; an unknown token
/// is the chat wire, the fallthrough rule in pa-cloud-brain);
/// returns its handle. Feed, thought, usage, tool calls,
/// finish, and free are the same exports as a chat session.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamNewWire<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    wire_token: JString<'local>,
) -> jlong {
    let token_text = jstring_to_string(&mut env, &wire_token);
    let wire = pa_cloud_brain::Wire::from_token(&token_text);
    let id = NEXT_STREAM_ID.fetch_add(1, Ordering::Relaxed);
    streams().insert(id, StreamSession::with_wire(wire));
    id
}

/// `nativeProviderStreamFeed(long handle, byte[] bytes)`:
/// feed raw reply bytes; returns the answer text that
/// became visible, or "" for an unknown handle.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamFeed<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    bytes: JByteArray<'local>,
) -> JString<'local> {
    let Ok(raw) = env.convert_byte_array(&bytes) else {
        return string_to_jstring(&mut env, "");
    };
    let visible = streams()
        .get_mut(&handle)
        .map(|session| session.feed(&raw))
        .unwrap_or_default();
    string_to_jstring(&mut env, &visible)
}

/// `nativeStreamStallArm(long handle, String baseUrl,
/// boolean thinking, String who, long nowMs)`: arm the
/// KG18 stall guard on a stream session, with the windows
/// resolved from the named settings for that door. An
/// unknown handle is a no-op.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeStreamStallArm<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    base_url: JString<'local>,
    thinking: jboolean,
    who: JString<'local>,
    now_ms: jlong,
) {
    let base_text = jstring_to_string(&mut env, &base_url);
    let who_text = jstring_to_string(&mut env, &who);
    let settings = state::settings_or_default();
    let windows =
        pa_cloud_brain::StallWindows::from_settings(&settings, &base_text, thinking == JNI_TRUE);
    if let Some(session) = streams().get_mut(&handle) {
        session.set_stall_guard(windows, &who_text, now_ms.max(0) as u64);
    }
}

/// `nativeProviderStreamFeedAt(long handle, byte[] bytes,
/// long nowMs)`: feed raw reply bytes read at `nowMs` on
/// the shell's monotonic clock; the stall guard sees the
/// proof of life. Returns the visible text, or "" for an
/// unknown handle.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamFeedAt<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    bytes: JByteArray<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let Ok(raw) = env.convert_byte_array(&bytes) else {
        return string_to_jstring(&mut env, "");
    };
    let visible = streams()
        .get_mut(&handle)
        .map(|session| session.feed_at(&raw, now_ms.max(0) as u64))
        .unwrap_or_default();
    string_to_jstring(&mut env, &visible)
}

/// `nativeStreamStallCheckJson(long handle, long nowMs)`:
/// the watchdog's question for one session, as
/// `{"fired":true,"message":..,"plain":..}` when the
/// guard fired, or "" while the stream is alive or no
/// guard is armed. Event names only on the pulse: the
/// stall text itself goes to the thread and the diag
/// channel, never to telemetry.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeStreamStallCheckJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    now_ms: jlong,
) -> JString<'local> {
    let fired = streams()
        .get_mut(&handle)
        .and_then(|session| session.check_stall(now_ms.max(0) as u64));
    let json = match fired {
        Some(stall) => serde_json::json!({
            "fired": true,
            "message": stall.message,
            "plain": stall.plain,
        })
        .to_string(),
        None => String::new(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderStreamThought(long handle)`: true when
/// the reply thought before answering.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamThought(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jboolean {
    match streams().get(&handle) {
        Some(session) if session.thought() => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeProviderStreamUsageJson(long handle)`: token
/// counts as `{"promptTokens":..,"completionTokens":..,
/// "totalTokens":..}`, or "" when the door has not
/// reported any yet. The splits the door reported ride
/// along under `cachedTokens`, `cacheWriteTokens`, and
/// `reasoningTokens`, each present only when the door
/// reported it (absent is not zero), and `reasoningBytes`
/// carries the byte count of reasoning text the stream
/// produced (counted at the wire, never the text), so a
/// door with no reasoning split still leaves an honest
/// basis for an estimate.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamUsageJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let json = streams()
        .get(&handle)
        .and_then(|session| {
            session.usage_full().map(|usage| {
                let mut obj = serde_json::json!({
                    "promptTokens": usage.prompt_tokens,
                    "completionTokens": usage.completion_tokens,
                    "totalTokens": usage.total_tokens,
                    "reasoningBytes": session.reasoning_bytes(),
                });
                if let Some(cached) = usage.cached_tokens {
                    obj["cachedTokens"] = serde_json::json!(cached);
                }
                if let Some(write) = usage.cache_write_tokens {
                    obj["cacheWriteTokens"] = serde_json::json!(write);
                }
                if let Some(reasoning) = usage.reasoning_tokens {
                    obj["reasoningTokens"] = serde_json::json!(reasoning);
                }
                obj.to_string()
            })
        })
        .unwrap_or_default();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderStreamToolCallsJson(long handle)`: the
/// tool calls assembled so far, as a JSON array of
/// `{"id":..,"name":..,"arguments":..}` objects. "[]" for
/// an unknown handle.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamToolCallsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let calls: Vec<serde_json::Value> = streams()
        .get(&handle)
        .map(|session| session.tool_calls())
        .unwrap_or_default()
        .iter()
        .map(|call| {
            serde_json::json!({
                "id": call.id,
                "name": call.name,
                "arguments": call.arguments,
            })
        })
        .collect();
    let json = serde_json::to_string(&calls).unwrap_or_else(|_| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderStreamFinish(long handle)`: end of the
/// stream; returns any remaining visible text. The session
/// stays in the map so thought and usage can still be read;
/// free it with `nativeProviderStreamFree`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamFinish<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let visible = streams()
        .get_mut(&handle)
        .map(|session| session.finish())
        .unwrap_or_default();
    string_to_jstring(&mut env, &visible)
}

/// `nativeProviderStreamFree(long handle)`: drop the
/// session. Freeing an unknown handle is a no-op.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamFree(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    streams().remove(&handle);
}

/// `nativeProviderModelsJson(String body)`: the model ids
/// in a `/models` response body, as a JSON array of
/// strings. "[]" when the body does not parse.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderModelsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JString<'local>,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let models = pa_cloud_brain::parse_models(&body_text);
    let json = serde_json::to_string(&models).unwrap_or_else(|_| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderClassifyJson(int status, String body)`:
/// one HTTP failure classified as `{"class":..,"code":..,
/// "message":..}` with a plain-words message.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderClassifyJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    status: jint,
    body: JString<'local>,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let status_u16 = u16::try_from(status).unwrap_or(0);
    let c = pa_cloud_brain::classify(status_u16, &body_text);
    let json = serde_json::json!({
        "class": c.class.as_str(),
        "code": c.code,
        "message": c.message,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderRetryJson(int status, String body,
/// String retryAfterHeader, long nowMs)`: the NG14 retry
/// facts for one HTTP failure, as `{"status":..,
/// "retry_after_seconds":.., "retryable":..,
/// "free_code":.., "free_message":..}`. The Retry-After
/// comes from the header first (seconds or an RFC 1123
/// date, against `nowMs`), then the body's own keys. The
/// free-limit normalization runs over the classified code
/// and message: a quota result rewrites the code to
/// `harness_free_quota_exhausted` with retryable false, a
/// temporary free limit to `harness_free_rate_limited`.
/// Absent facts are JSON null, never invented.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderRetryJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    status: jint,
    body: JString<'local>,
    retry_after_header: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let header_text = jstring_to_string(&mut env, &retry_after_header);
    let status_u16 = u16::try_from(status).unwrap_or(0);
    let c = pa_cloud_brain::classify(status_u16, &body_text);
    let retry_after = pa_cloud_brain::header_retry_after_seconds(&header_text, now_ms)
        .or_else(|| pa_cloud_brain::body_retry_after_seconds(&body_text));
    let free = pa_cloud_brain::normalize_free_limit(
        Some(u32::from(status_u16)),
        c.code,
        &c.message,
        retry_after,
        None,
    );
    let (free_code, free_message, retryable) = match &free {
        Some(f) => (
            serde_json::json!(f.code),
            serde_json::json!(f.message),
            match f.retryable {
                Some(b) => serde_json::json!(b),
                None => serde_json::Value::Null,
            },
        ),
        None => (
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
        ),
    };
    let json = serde_json::json!({
        "status": status_u16,
        "retry_after_seconds": retry_after,
        "retryable": retryable,
        "free_code": free_code,
        "free_message": free_message,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeRedact(String text, String secret)`: the text
/// with the secret value, any Bearer token, and any `sk-`
/// style token masked out.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRedact<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    secret: JString<'local>,
) -> JString<'local> {
    let text_value = jstring_to_string(&mut env, &text);
    let secret_value = jstring_to_string(&mut env, &secret);
    let out = pa_cloud_brain::redact(&text_value, &secret_value);
    string_to_jstring(&mut env, &out)
}

/// `nativeProviderUrlCheckJson(String baseUrl)`: the base
/// URL rule verdict as `{"ok":bool,"plaintextWarning":bool,
/// "reason":"..."}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderUrlCheckJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_url: JString<'local>,
) -> JString<'local> {
    let url_text = jstring_to_string(&mut env, &base_url);
    let verdict = pa_cloud_brain::check(&url_text);
    let json = serde_json::json!({
        "ok": verdict.ok,
        "plaintextWarning": verdict.plaintext_warning,
        "reason": verdict.reason,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderReportedModelsJson(String body,
/// boolean gemini)`: the reported reasoning facts of one
/// `/models` answer, as a JSON array of `{"id":..,
/// "reasoning":bool|null,"efforts":[..]|null,
/// "defaultEffort":".."|null}`. "[]" when the body does
/// not parse. The NG10 companion to
/// `nativeProviderModelsJson`: the picker and the request
/// path feed these facts back into
/// `nativeProviderThinkingJson` as the live entry.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderReportedModelsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JString<'local>,
    gemini: jboolean,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &body);
    let models = pa_cloud_brain::parse_reported_models(&body_text, gemini == JNI_TRUE);
    let rows: Vec<serde_json::Value> = models
        .iter()
        .map(|m| {
            serde_json::json!({
                "id": m.id,
                "reasoning": m.reasoning,
                "efforts": m.reasoning_efforts,
                "defaultEffort": m.default_reasoning_effort,
            })
        })
        .collect();
    let json = serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// The models.dev entry for one door and model, as the
/// thinking resolver reads it: the catalog lookup keyed by
/// the provider key the base URL maps to. The window and
/// price facts keep the lookup's any-provider fallback;
/// the reasoning facts are keyed-only since 0.36.23 (see
/// `Catalog::reasoning_facts`: capability facts never
/// borrow across providers). `None` when neither lookup
/// carries the model.
fn thinking_dev_entry(base_url: &str, model: &str) -> Option<pa_cloud_brain::DevEntry> {
    let key = pa_cloud_brain::provider_key_for_url(base_url).unwrap_or_default();
    state::with_catalog(|catalog| {
        let facts = catalog.lookup(&key, model);
        let reasoning_facts = catalog.reasoning_facts(&key, model);
        if facts.is_none() && reasoning_facts.is_none() {
            return None;
        }
        let rf = reasoning_facts.unwrap_or_default();
        Some(pa_cloud_brain::DevEntry {
            reasoning: rf.reasoning,
            effort_values: rf.efforts,
            budget_tokens: rf.budget_tokens,
            budget_min: rf.budget_min,
            budget_max: rf.budget_max,
            toggle: rf.toggle,
            output_tokens: facts.and_then(|f| {
                if f.max_output > 0 {
                    Some(f.max_output)
                } else {
                    None
                }
            }),
        })
    })
}

/// The live entry the shell passes as JSON:
/// `{"reasoning":bool|null,"efforts":[..]|null,
/// "defaultEffort":".."|null}`. An empty string, or a body
/// whose fields are all absent, means no live entry.
fn thinking_live_entry(text: &str) -> Option<pa_cloud_brain::LiveEntry> {
    if text.trim().is_empty() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let reasoning = value.get("reasoning").and_then(|r| r.as_bool());
    let efforts: Option<Vec<String>> = value.get("efforts").and_then(|e| {
        e.as_array().map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
    });
    let default = value
        .get("defaultEffort")
        .and_then(|d| d.as_str())
        .map(str::to_owned);
    if reasoning.is_none() && efforts.is_none() && default.is_none() {
        return None;
    }
    Some(pa_cloud_brain::LiveEntry {
        reasoning,
        reasoning_efforts: efforts,
        default_reasoning_effort: default,
    })
}

/// The provider kind a wire token names, the mapping the
/// thinking natives share.
fn thinking_kind(wire_token: &str) -> pa_cloud_brain::ProviderKind {
    match pa_cloud_brain::Wire::from_token(wire_token) {
        pa_cloud_brain::Wire::AnthropicMessages => pa_cloud_brain::ProviderKind::Anthropic,
        pa_cloud_brain::Wire::OpenAiResponses => pa_cloud_brain::ProviderKind::Responses,
        pa_cloud_brain::Wire::Gemini => pa_cloud_brain::ProviderKind::Gemini,
        pa_cloud_brain::Wire::ChatCompletions => pa_cloud_brain::ProviderKind::Compat,
    }
}

/// One thinking query for one door and model, built the
/// way the resolve seam builds it: catalog dev entry, the
/// shell's live entry, and the caller's output cap.
fn thinking_query(
    base_url: &str,
    model_id: &str,
    kind: pa_cloud_brain::ProviderKind,
    local: bool,
    live_text: &str,
    max_tokens: i32,
) -> pa_cloud_brain::ThinkingQuery {
    pa_cloud_brain::ThinkingQuery {
        base_url: base_url.to_owned(),
        model_id: model_id.to_owned(),
        kind,
        local,
        dev_entry: thinking_dev_entry(base_url, model_id),
        live_entry: thinking_live_entry(live_text),
        max_output_tokens: max_tokens.max(0) as u64,
    }
}

/// The global custom reasoning config store (NG10 R5),
/// rooted at `files_dir/reasoning_configs.json`. `None`
/// only before the app state exists, which the shell
/// never reaches: state is built at startup.
fn reasoning_store() -> Option<pa_cloud_brain::ReasoningConfigStore> {
    state::with_state(|s| {
        pa_cloud_brain::ReasoningConfigStore::new(s.files_dir.join("reasoning_configs.json"))
    })
}

/// The custom reasoning settings (the level caps and the
/// evaluator bounds) from the loaded app settings.
fn custom_settings() -> pa_cloud_brain::CustomSettings {
    pa_cloud_brain::CustomSettings::from_settings(&state::settings_or_default())
}

/// The per-key chosen custom level names the shell passes
/// as one JSON object (`{key: name}`), parsed leniently:
/// a bad body reads as no choices.
fn custom_level_choices(text: &str) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// `nativeProviderThinkingJson(String baseUrl, String
/// modelId, String wireToken, String storedLevel, String
/// liveJson, int maxTokens, boolean local, String
/// providerId, String customLevelsJson)`: one NG10
/// thinking resolution for one door and model, as
/// `{"style":..,"label":..,"detail":..,"active":bool,
/// "level":..,"requested":..,"levels":[..],
/// "levelLabels":[..],"patch":{..},"maxOutputTokens":..}`
/// plus the R5 custom fields: `"key"` (the routed
/// identity hash of this door and model), `"custom"`
/// (a custom config is in play), `"customLevels"`
/// (`[{"name":..,"label":..,"wire":..}]`, the config's
/// vocabulary), `"customLevel"` (the chosen level's wire
/// name), `"mappingPatch"` (the evaluated CEL mapping
/// object to merge over the body, or null on the native
/// path), and `"error"` (the request-time mapping refusal
/// text, "" when the send may proceed; the shell fails
/// the send with it). The one resolve seam: the picker
/// renders label, detail, and the offered levels from it,
/// and the request path merges `patch` into the body and
/// sends `maxOutputTokens` as the cap. An unparseable
/// stored level falls back to the `thinking_default_level`
/// setting; the stored pick itself is never rewritten.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderThinkingJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_url: JString<'local>,
    model_id: JString<'local>,
    wire_token: JString<'local>,
    stored_level: JString<'local>,
    live_json: JString<'local>,
    max_tokens: jint,
    local: jboolean,
    provider_id: JString<'local>,
    custom_levels_json: JString<'local>,
) -> JString<'local> {
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let stored_text = jstring_to_string(&mut env, &stored_level);
    let live_text = jstring_to_string(&mut env, &live_json);
    let provider_text = jstring_to_string(&mut env, &provider_id);
    let choices_text = jstring_to_string(&mut env, &custom_levels_json);
    let settings = state::settings_or_default();
    let ts = pa_cloud_brain::ThinkingSettings::from_settings(&settings);
    let requested = pa_cloud_brain::ThinkingLevel::from_stored(&stored_text)
        .or_else(|| pa_cloud_brain::ThinkingLevel::from_stored(&settings.thinking_default_level))
        .unwrap_or(pa_cloud_brain::ThinkingLevel::High);
    let kind = thinking_kind(&token_text);
    let query = thinking_query(
        &base_text,
        &model_text,
        kind,
        local == JNI_TRUE,
        &live_text,
        max_tokens,
    );
    let key = pa_cloud_brain::config_key(
        &provider_text,
        pa_cloud_brain::type_name(kind),
        &base_text,
        &model_text,
    );
    let choices = custom_level_choices(&choices_text);
    let selected = choices.get(&key).and_then(|v| v.as_str());
    let saved = reasoning_store().and_then(|store| store.get(&key));
    let resolved = pa_cloud_brain::resolve_custom(&query, requested, &ts, saved.as_ref(), selected);
    let patch = pa_cloud_brain::native_patch(&query, &resolved);
    let custom = pa_cloud_brain::CustomSettings::from_settings(&settings);
    let (mapping_patch, error) =
        match pa_cloud_brain::mapping_patch(&resolved, &query, &ts, &custom) {
            Ok(Some(map)) => (serde_json::Value::Object(map), String::new()),
            Ok(None) => (serde_json::Value::Null, String::new()),
            Err(text) => (serde_json::Value::Null, text),
        };
    let custom_levels: Vec<serde_json::Value> = resolved
        .custom_config
        .as_ref()
        .map(|config| {
            config
                .levels
                .iter()
                .map(|name| {
                    serde_json::json!({
                        "name": name,
                        "label": pa_cloud_brain::custom_label(name),
                        "wire": pa_cloud_brain::custom_wire(name),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let style = match resolved.spec.style {
        pa_cloud_brain::Style::None => "none",
        pa_cloud_brain::Style::Automatic => "automatic",
        pa_cloud_brain::Style::Toggle => "toggle",
        pa_cloud_brain::Style::Effort => "effort",
        pa_cloud_brain::Style::Budget => "budget",
        pa_cloud_brain::Style::Adaptive => "adaptive",
    };
    let json = serde_json::json!({
        "style": style,
        "label": resolved.label(),
        "detail": resolved.detail(),
        "active": resolved.active(),
        "level": resolved.level.name(),
        "requested": resolved.requested.name(),
        "levels": resolved
            .spec
            .levels
            .iter()
            .map(|l| l.name())
            .collect::<Vec<_>>(),
        "levelLabels": resolved
            .spec
            .levels
            .iter()
            .map(|l| resolved.option_label(*l))
            .collect::<Vec<_>>(),
        "patch": patch,
        "maxOutputTokens": resolved.max_output_tokens,
        "key": key,
        "custom": resolved.custom_config.is_some(),
        "customLevels": custom_levels,
        "customLevel": resolved
            .custom_level
            .as_deref()
            .map(pa_cloud_brain::custom_wire)
            .unwrap_or_default(),
        "mappingPatch": mapping_patch,
        "error": error,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Parse a JSON array of level name strings (the editor's
/// working list). Entries that are not strings drop; a
/// wholly bad body yields an empty list.
fn parse_level_names(text: &str) -> Vec<String> {
    serde_json::from_str::<Vec<serde_json::Value>>(text)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// `nativeReasoningConfigKey(String providerId, String
/// baseUrl, String modelId, String wireToken)`: the
/// routed-identity hash a custom config for this door and
/// model is stored under.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningConfigKey<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    base_url: JString<'local>,
    model_id: JString<'local>,
    wire_token: JString<'local>,
) -> JString<'local> {
    let provider_text = jstring_to_string(&mut env, &provider_id);
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let key = pa_cloud_brain::config_key(
        &provider_text,
        pa_cloud_brain::type_name(thinking_kind(&token_text)),
        &base_text,
        &model_text,
    );
    string_to_jstring(&mut env, &key)
}

/// `nativeReasoningEditorJson(String providerId, String
/// baseUrl, String modelId, String wireToken, String
/// liveJson, boolean local)`: everything the custom
/// reasoning editor opens with, as `{"key":..,
/// "saved":{"levels":[..],"mapping":..}|null,
/// "seedLevels":[..],"inheritedMapping":..|null,
/// "local":bool,"help":..}`. The seed levels are the
/// vocabulary a fresh config starts from; the inherited
/// mapping is the expression a blank mapping falls back
/// to (null when the family has none, and always null
/// for a local model).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningEditorJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    base_url: JString<'local>,
    model_id: JString<'local>,
    wire_token: JString<'local>,
    live_json: JString<'local>,
    local: jboolean,
) -> JString<'local> {
    let provider_text = jstring_to_string(&mut env, &provider_id);
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let live_text = jstring_to_string(&mut env, &live_json);
    let kind = thinking_kind(&token_text);
    let query = thinking_query(
        &base_text,
        &model_text,
        kind,
        local == JNI_TRUE,
        &live_text,
        0,
    );
    let ts = pa_cloud_brain::ThinkingSettings::from_settings(&state::settings_or_default());
    let spec = pa_cloud_brain::for_provider(&query, &ts);
    let key = pa_cloud_brain::config_key(
        &provider_text,
        pa_cloud_brain::type_name(kind),
        &base_text,
        &model_text,
    );
    let saved = reasoning_store().and_then(|store| store.get(&key));
    let saved_json = match &saved {
        Some(config) => serde_json::json!({
            "levels": config.levels,
            "mapping": config.mapping,
        }),
        None => serde_json::Value::Null,
    };
    let json = serde_json::json!({
        "key": key,
        "saved": saved_json,
        "seedLevels": pa_cloud_brain::default_levels(&spec),
        "inheritedMapping": pa_cloud_brain::inherited_expression(&query, &spec),
        "local": local == JNI_TRUE,
        "help": pa_cloud_brain::LEVEL_HELP,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeReasoningPreviewJson(String baseUrl, String
/// modelId, String wireToken, String liveJson, boolean
/// local, String levelsJson, String mapping, String
/// levelName)`: the request fields one editor level
/// produces, as `{"patch":{..}|null}` (null when no
/// mapping is in play for this model), or `{"error":..}`
/// with the evaluator's refusal text. The editor runs it
/// per level as the mapping is typed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningPreviewJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_url: JString<'local>,
    model_id: JString<'local>,
    wire_token: JString<'local>,
    live_json: JString<'local>,
    local: jboolean,
    levels_json: JString<'local>,
    mapping: JString<'local>,
    level_name: JString<'local>,
) -> JString<'local> {
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let live_text = jstring_to_string(&mut env, &live_json);
    let levels_text = jstring_to_string(&mut env, &levels_json);
    let mapping_text = jstring_to_string(&mut env, &mapping);
    let level_text = jstring_to_string(&mut env, &level_name);
    let kind = thinking_kind(&token_text);
    let query = thinking_query(
        &base_text,
        &model_text,
        kind,
        local == JNI_TRUE,
        &live_text,
        0,
    );
    let ts = pa_cloud_brain::ThinkingSettings::from_settings(&state::settings_or_default());
    let spec = pa_cloud_brain::for_provider(&query, &ts);
    let config = pa_cloud_brain::CustomReasoningConfig {
        levels: parse_level_names(&levels_text),
        mapping: mapping_text,
    };
    let custom = custom_settings();
    let json = match pa_cloud_brain::effective_expression(&config, &query, &spec) {
        None => serde_json::json!({ "patch": serde_json::Value::Null }),
        Some(expression) => {
            match pa_reasoning_cel::evaluate_with_bounds(
                &expression,
                &level_text,
                &custom.mapping_bounds,
            ) {
                Ok(map) => serde_json::json!({ "patch": map }),
                Err(e) => serde_json::json!({ "error": e.to_string() }),
            }
        }
    };
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeReasoningValidateJson(String baseUrl, String
/// modelId, String wireToken, String liveJson, boolean
/// local, String levelsJson, String mapping)`: the full
/// save validation for one editor config, as
/// `{"ok":true,"levels":[..],"mapping":..}` carrying the
/// NORMALIZED config to store, or `{"error":..}` with
/// the exact refusal text the editor shows.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningValidateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_url: JString<'local>,
    model_id: JString<'local>,
    wire_token: JString<'local>,
    live_json: JString<'local>,
    local: jboolean,
    levels_json: JString<'local>,
    mapping: JString<'local>,
) -> JString<'local> {
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let live_text = jstring_to_string(&mut env, &live_json);
    let levels_text = jstring_to_string(&mut env, &levels_json);
    let mapping_text = jstring_to_string(&mut env, &mapping);
    let kind = thinking_kind(&token_text);
    let query = thinking_query(
        &base_text,
        &model_text,
        kind,
        local == JNI_TRUE,
        &live_text,
        0,
    );
    let ts = pa_cloud_brain::ThinkingSettings::from_settings(&state::settings_or_default());
    let spec = pa_cloud_brain::for_provider(&query, &ts);
    let config = pa_cloud_brain::CustomReasoningConfig {
        levels: parse_level_names(&levels_text),
        mapping: mapping_text,
    };
    let custom = custom_settings();
    let json = match pa_cloud_brain::validate_config(&config, &query, &spec, &custom) {
        Ok(normalized) => serde_json::json!({
            "ok": true,
            "levels": normalized.levels,
            "mapping": normalized.mapping,
        }),
        Err(text) => serde_json::json!({ "error": text }),
    };
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeReasoningConfigPut(String key, String
/// levelsJson, String mapping)`: store one config under
/// its key. The editor validates first and passes the
/// normalized config; this native stores what it is
/// given. False when the store is unavailable or the
/// save failed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningConfigPut<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JString<'local>,
    levels_json: JString<'local>,
    mapping: JString<'local>,
) -> jboolean {
    let key_text = jstring_to_string(&mut env, &key);
    let levels_text = jstring_to_string(&mut env, &levels_json);
    let mapping_text = jstring_to_string(&mut env, &mapping);
    let config = pa_cloud_brain::CustomReasoningConfig {
        levels: parse_level_names(&levels_text),
        mapping: mapping_text,
    };
    match reasoning_store() {
        Some(store) if store.put(&key_text, &config) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeReasoningConfigDelete(String key)`: delete the
/// config under its key (the editor's Use defaults).
/// False when the key was absent or the save failed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReasoningConfigDelete<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JString<'local>,
) -> jboolean {
    let key_text = jstring_to_string(&mut env, &key);
    match reasoning_store() {
        Some(store) if store.delete(&key_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeProviderHeadersValidate(String headersJson)`:
/// the first problem with this custom header list (KG9),
/// in the core's words, or "" when the list is clean. The
/// JSON is the KeyVault storage shape; the values in it
/// are secrets and are never logged here.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderHeadersValidate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    headers_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &headers_json);
    let s = state::settings_or_default();
    let headers = pa_cloud_brain::headers_from_json(&text);
    // A body that is not a JSON array at all is a bad list,
    // not an empty one: say so instead of passing it.
    let err = if !text.trim_start().starts_with('[') && !text.trim().is_empty() {
        "Enter a valid header name.".to_string()
    } else {
        pa_cloud_brain::headers_error(&headers, &s).unwrap_or_default()
    };
    string_to_jstring(&mut env, &err)
}

/// `nativeProviderHeadersNormalizedJson(String headersJson)`:
/// the list with names trimmed, in the KeyVault storage
/// shape, or "" when the list is invalid. Secret-bearing:
/// the result goes only to the vault.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderHeadersNormalizedJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    headers_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &headers_json);
    let s = state::settings_or_default();
    let headers = pa_cloud_brain::headers_from_json(&text);
    let out = match pa_cloud_brain::headers_normalized(&headers, &s) {
        Ok(clean) => pa_cloud_brain::headers_to_json(&clean),
        Err(_) => String::new(),
    };
    string_to_jstring(&mut env, &out)
}

/// `nativeProviderHeadersEditable(String presetId, String
/// baseUrl)`: whether custom headers may be edited for and
/// applied to this provider (KG9): not the built-in pooled
/// provider, and not a local provider.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderHeadersEditable<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    preset_id: JString<'local>,
    base_url: JString<'local>,
) -> jboolean {
    let preset = jstring_to_string(&mut env, &preset_id);
    let base = jstring_to_string(&mut env, &base_url);
    if pa_cloud_brain::headers_editable(&preset, &base) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeProviderProxyValidate(String proxyJson)`: the
/// first problem with this proxy record (KG9), in the
/// core's words, or "" when the record is clean. The JSON
/// can carry the proxy password; it is never logged here.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderProxyValidate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    proxy_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &proxy_json);
    let s = state::settings_or_default();
    let err = match pa_cloud_brain::proxy_from_json(&text) {
        Some(proxy) => proxy.error(&s).unwrap_or_default(),
        None => "Enter a proxy host without a URL, path or credentials.".to_string(),
    };
    string_to_jstring(&mut env, &err)
}

/// `nativeProviderProxyResolveJson(String perJson, String
/// globalJson)`: the proxy in force for one provider
/// (KG9): the provider's record, or the global record when
/// the provider inherits, checked. Returns
/// `{"ok":true,"proxy":{...}}` with the resolved record, or
/// `{"ok":false,"error":"..."}` when a saved proxy is
/// invalid: an invalid proxy is a hard failure, never a
/// silent direct connection. Secret-bearing on the ok
/// branch: the result goes only to the network layer.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderProxyResolveJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    per_json: JString<'local>,
    global_json: JString<'local>,
) -> JString<'local> {
    let per_text = jstring_to_string(&mut env, &per_json);
    let global_text = jstring_to_string(&mut env, &global_json);
    let s = state::settings_or_default();
    let per = pa_cloud_brain::proxy_from_json(&per_text)
        .unwrap_or_else(|| pa_cloud_brain::ProviderProxy::seeded(&s));
    let global = pa_cloud_brain::proxy_from_json(&global_text)
        .unwrap_or_else(|| pa_cloud_brain::ProviderProxy::seeded(&s));
    let out = match pa_cloud_brain::proxy_selected_checked(&per, &global, &s) {
        Ok(picked) => serde_json::json!({
            "ok": true,
            "proxy": serde_json::from_str::<serde_json::Value>(
                &pa_cloud_brain::proxy_to_json(&picked),
            )
            .unwrap_or(serde_json::Value::Null),
        }),
        Err(e) => serde_json::json!({ "ok": false, "error": e }),
    };
    string_to_jstring(&mut env, &out.to_string())
}
