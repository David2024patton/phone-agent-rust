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
/// keyPolicy,defaultModel,rateLine}]}`.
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
                "defaultModel": p.default_model,
                "rateLine": p.rate_line,
            })
        })
        .collect();
    let json = serde_json::json!({ "presets": presets }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderConfigJson()`: the provider timeouts and
/// limits from Settings as `{"connectTimeoutMs":..,
/// "readTimeoutMs":..,"probeTimeoutMs":..,
/// "probeMaxTokens":..}`. There is no stream idle timeout:
/// a silent stream is never killed by a clock (David's
/// ruling, 2026-12-22), so the old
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
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeProviderBuildRequestJson(String messagesJson,
/// String model, int maxTokens)`: the chat completions
/// request body for those messages, or "" when the messages
/// JSON does not parse (with a diag line saying so).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeProviderBuildRequestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    messages_json: JString<'local>,
    model: JString<'local>,
    max_tokens: jint,
) -> JString<'local> {
    let messages_text = jstring_to_string(&mut env, &messages_json);
    let model_text = jstring_to_string(&mut env, &model);
    let cap = max_tokens.max(0) as u32;
    let body = pa_cloud_brain::build_body_from_json(&messages_text, &model_text, cap);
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
