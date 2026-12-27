//! The multimodal `LlamaBridge` JNI exports for the mtmd
//! engine lane: loading a model plus mmproj pair into the same
//! session slot `bridge_jni` uses, generating with image or
//! audio inputs, and reporting what the loaded projector
//! supports.
//!
//! Streaming mirrors `bridge_jni::nativeGenerate` call for
//! call: one `ThinkFilter` for the whole call, visible chunks
//! to Java as raw UTF-8 bytes through the same emit path
//! pattern, the filter tail flushed at the end, and whether
//! the model thought recorded the same way.

use jni::objects::{JByteArray, JObject, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_inference::{MediaInput, MediaKind, Session, ThinkFilter};

use crate::bridge_jni::emit_token_bytes;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Parse the media JSON array the Java shell sends:
/// `[{"kind":"image","path":"..."},{"kind":"audio","path":"..."}]`.
/// An unparseable document or an unknown kind gives `None`, so
/// the caller refuses the turn instead of guessing.
fn parse_media_json(text: &str) -> Option<Vec<MediaInput>> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let items = value.as_array()?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let kind = match item.get("kind")?.as_str()? {
            "image" => MediaKind::Image,
            "audio" => MediaKind::Audio,
            _ => return None,
        };
        let path = item.get("path")?.as_str()?.to_string();
        out.push(MediaInput { kind, path });
    }
    Some(out)
}

/// `nativeLoadMultimodal(String modelPath, String mmprojPath,
/// int nCtx, int nThreads)`: load the model plus mmproj
/// through pa-inference and keep the session in the global
/// slot. Positive arguments override the settings values,
/// exactly as `nativeLoad` does.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeLoadMultimodal(
    mut env: JNIEnv,
    _obj: JObject,
    model_path: JString,
    mmproj_path: JString,
    n_ctx: jint,
    n_threads: jint,
) -> jboolean {
    let model_text = jstring_to_string(&mut env, &model_path);
    let mmproj_text = jstring_to_string(&mut env, &mmproj_path);
    let mut settings = state::settings_or_default();
    if n_ctx > 0 {
        settings.n_ctx = n_ctx as u32;
    }
    if n_threads > 0 {
        settings.n_threads = n_threads as u32;
    }
    let step = |text: &str| state::set_step(text);
    match Session::load_multimodal(&model_text, &mmproj_text, &settings, &step) {
        Ok(session) => {
            state::GENERATE_CANCEL.set(Some(session.cancel_token()));
            *state::SESSION.lock() = Some(session);
            JNI_TRUE
        }
        Err(_) => JNI_FALSE,
    }
}

/// `nativeGenerateMedia(byte[] userUtf8, int maxTokens,
/// String mediaJson)`: run one chat turn with media inputs.
/// An empty media array behaves like `nativeGenerate`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeGenerateMedia(
    mut env: JNIEnv,
    obj: JObject,
    user_utf8: JByteArray,
    max_tokens: jint,
    media_json: JString,
) -> jboolean {
    let Ok(user_bytes) = env.convert_byte_array(&user_utf8) else {
        return JNI_FALSE;
    };
    let media_text = jstring_to_string(&mut env, &media_json);
    let media = match parse_media_json(&media_text) {
        Some(media) => media,
        None => return JNI_FALSE,
    };
    let mut settings = state::settings_or_default();
    let prompt_override = state::SYSTEM_PROMPT.get();
    if !prompt_override.is_empty() {
        settings.system_prompt = prompt_override;
    }
    let mut slot = state::SESSION.lock();
    let Some(session) = slot.as_mut() else {
        return JNI_FALSE;
    };
    let env_ptr = env.get_native_interface();
    let obj_raw = obj.as_raw();
    let step = |text: &str| state::set_step(text);
    let mut filter = ThinkFilter::new();
    let mut on_piece = |piece: &[u8]| {
        let visible = filter.feed(piece);
        // SAFETY: `env_ptr` and `obj_raw` are this call's own
        // env and object, used only on this thread.
        unsafe { emit_token_bytes(env_ptr, obj_raw, &visible) };
    };
    let ok = session.generate_media_thinking(
        &user_bytes,
        &media,
        max_tokens.max(0) as u32,
        &settings,
        state::LOCAL_THINKING.get(),
        &step,
        &mut on_piece,
    );
    let tail = filter.flush();
    // SAFETY: same handles, same thread, still inside the call.
    unsafe { emit_token_bytes(env_ptr, obj_raw, &tail) };
    state::set_last_thought(filter.ever_thought() || session.last_prefill_thought());
    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeMediaSupportJson()`: the loaded session's projector
/// support as `{"vision":bool,"audio":bool,"audioSampleRate":int}`.
/// All false and 0 when no session or no mmproj is loaded.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeMediaSupportJson<'a>(
    mut env: JNIEnv<'a>,
    _obj: JObject<'a>,
) -> JString<'a> {
    let slot = state::SESSION.lock();
    let support = slot.as_ref().map(|s| s.media_support());
    let (vision, audio, rate) = match support {
        Some(s) => (s.vision, s.audio, s.audio_sample_rate),
        None => (false, false, 0),
    };
    let text = format!("{{\"vision\":{vision},\"audio\":{audio},\"audioSampleRate\":{rate}}}");
    string_to_jstring(&mut env, &text)
}

/// `nativeLastMediaTokens()`: media token count of the last
/// `nativeGenerateMedia` call, 0 when none ran.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeLastMediaTokens(
    _env: JNIEnv,
    _obj: JObject,
) -> jint {
    let slot = state::SESSION.lock();
    match slot.as_ref() {
        Some(s) => s.last_media_tokens() as jint,
        None => 0,
    }
}
