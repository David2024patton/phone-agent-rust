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
    let presets: Vec<serde_json::Value> = pa_cloud_brain::presets()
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
    let json = serde_json::json!({ "presets": presets }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderConfigJson()`: the provider timeouts and
/// limits from Settings as `{"connectTimeoutMs":..,
/// "readTimeoutMs":..,"probeTimeoutMs":..,
/// "probeMaxTokens":..}`, plus the harness pool's
/// settings under the `harness*` keys. There is no stream
/// idle timeout: a silent stream is never killed by a
/// clock (David's ruling, 2026-12-22), so the old
/// `provider_stream_idle_timeout_ms` setting is gone and
/// a stored value under that name is not read any more.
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
        "thinkingDefaultLevel": s.thinking_default_level,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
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
/// String model, int maxTokens, String thinkingPatchJson)`:
/// the chat completions request body for those messages,
/// with the NG10 thinking patch merged in, or "" when the
/// messages JSON does not parse (with a diag line saying
/// so).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderBuildRequestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    messages_json: JString<'local>,
    model: JString<'local>,
    max_tokens: jint,
    thinking_patch_json: JString<'local>,
) -> JString<'local> {
    let messages_text = jstring_to_string(&mut env, &messages_json);
    let model_text = jstring_to_string(&mut env, &model);
    let patch_text = jstring_to_string(&mut env, &thinking_patch_json);
    let cap = max_tokens.max(0) as u32;
    let body = pa_cloud_brain::build_body_from_json(&messages_text, &model_text, cap)
        .map(|body| pa_cloud_brain::merge_patch(body, &patch_text));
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
/// String wireToken, String thinkingPatchJson)`: the
/// request body for those messages in the shape of the
/// wire the token names, with the NG10 thinking patch
/// merged in, or "" when the messages JSON (or a non-empty
/// tools JSON) does not parse (with a diag line saying so).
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
) -> JString<'local> {
    let messages_text = jstring_to_string(&mut env, &messages_json);
    let model_text = jstring_to_string(&mut env, &model);
    let tools_text = jstring_to_string(&mut env, &tools_json);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let patch_text = jstring_to_string(&mut env, &thinking_patch_json);
    let cap = max_tokens.max(0) as u32;
    let wire = pa_cloud_brain::Wire::from_token(&token_text);
    let body = pa_cloud_brain::build_wire_body_from_json(
        &messages_text,
        &model_text,
        cap,
        &tools_text,
        wire,
        &patch_text,
    );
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
/// reported any yet.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderStreamUsageJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let json = streams()
        .get(&handle)
        .and_then(|session| session.usage())
        .map(|(prompt, completion, total)| {
            serde_json::json!({
                "promptTokens": prompt,
                "completionTokens": completion,
                "totalTokens": total,
            })
            .to_string()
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

/// `nativeProviderThinkingJson(String baseUrl, String
/// modelId, String wireToken, String storedLevel, String
/// liveJson, int maxTokens, boolean local)`: one NG10
/// thinking resolution for one door and model, as
/// `{"style":..,"label":..,"detail":..,"active":bool,
/// "level":..,"requested":..,"levels":[..],
/// "levelLabels":[..],"patch":{..},"maxOutputTokens":..}`.
/// The one resolve seam: the picker renders label, detail,
/// and the offered levels from it, and the request path
/// merges `patch` into the body and sends
/// `maxOutputTokens` as the cap. An unparseable stored
/// level falls back to the `thinking_default_level`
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
) -> JString<'local> {
    let base_text = jstring_to_string(&mut env, &base_url);
    let model_text = jstring_to_string(&mut env, &model_id);
    let token_text = jstring_to_string(&mut env, &wire_token);
    let stored_text = jstring_to_string(&mut env, &stored_level);
    let live_text = jstring_to_string(&mut env, &live_json);
    let settings = state::settings_or_default();
    let ts = pa_cloud_brain::ThinkingSettings::from_settings(&settings);
    let requested = pa_cloud_brain::ThinkingLevel::from_stored(&stored_text)
        .or_else(|| pa_cloud_brain::ThinkingLevel::from_stored(&settings.thinking_default_level))
        .unwrap_or(pa_cloud_brain::ThinkingLevel::High);
    let kind = match pa_cloud_brain::Wire::from_token(&token_text) {
        pa_cloud_brain::Wire::AnthropicMessages => pa_cloud_brain::ProviderKind::Anthropic,
        pa_cloud_brain::Wire::OpenAiResponses => pa_cloud_brain::ProviderKind::Responses,
        pa_cloud_brain::Wire::Gemini => pa_cloud_brain::ProviderKind::Gemini,
        pa_cloud_brain::Wire::ChatCompletions => pa_cloud_brain::ProviderKind::Compat,
    };
    let query = pa_cloud_brain::ThinkingQuery {
        base_url: base_text.clone(),
        model_id: model_text.clone(),
        kind,
        local: local == JNI_TRUE,
        dev_entry: thinking_dev_entry(&base_text, &model_text),
        live_entry: thinking_live_entry(&live_text),
        max_output_tokens: max_tokens.max(0) as u64,
    };
    let resolved = pa_cloud_brain::resolve(&query, requested, &ts);
    let patch = pa_cloud_brain::native_patch(&query, &resolved);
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
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}
