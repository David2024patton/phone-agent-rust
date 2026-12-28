//! The `LlamaBridge` JNI exports, replacing the C++ bridge
//! (`app-android/jni/bridge.cpp`) call for call. One export is
//! newer than the C bridge: `nativeSetSystemPrompt`, the
//! per-thread system prompt override (Phase 4 Pals).
//!
//! Behavior matches the C bridge: the step markers land through
//! the same `set_step` path, generated pieces cross to Java as
//! raw UTF-8 byte arrays through `onTokenBytes([B)V`, and
//! everything runs on the calling thread. The model work itself
//! (load, sampler, context, step texts during generate) lives in
//! pa-inference; this file only wires it to JNI.

use std::path::PathBuf;

use jni::objects::{JByteArray, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jobject, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_inference::{Session, ThinkFilter};

use crate::json_help::jstring_to_string;
use crate::state;

/// Ship one visible chunk to Java's `onTokenBytes` as a raw
/// byte array, mirroring the C bridge's NewByteArray +
/// SetByteArrayRegion + CallVoidMethod + DeleteLocalRef block.
///
/// # Safety
///
/// `env_ptr` must be the native interface pointer of the JNI
/// environment on the calling thread, and `obj_raw` the
/// `LlamaBridge` instance the current native call was made on.
/// Both are only used on this thread, for the duration of the
/// call, exactly as the C bridge used its `env` and `self`.
pub(crate) unsafe fn emit_token_bytes(
    env_ptr: *mut jni::sys::JNIEnv,
    obj_raw: jobject,
    bytes: &[u8],
) {
    if bytes.is_empty() {
        return;
    }
    // SAFETY: see the function docs. The reconstructed env is a
    // second handle on the calling thread's own environment; it
    // creates only local references, which are deleted below.
    let Ok(mut env) = (unsafe { JNIEnv::from_raw(env_ptr) }) else {
        return;
    };
    let Ok(array) = env.new_byte_array(bytes.len() as jni::sys::jsize) else {
        return;
    };
    // SAFETY: a byte is a byte; jbyte is i8, the pieces are u8.
    // The reinterpreted slice has the same length and lifetime
    // as `bytes` and is only read by the region copy.
    let signed: &[i8] =
        unsafe { std::slice::from_raw_parts(bytes.as_ptr() as *const i8, bytes.len()) };
    if env.set_byte_array_region(&array, 0, signed).is_err() {
        return;
    }
    // SAFETY: `obj_raw` is the live LlamaBridge instance for
    // this call, and `array` is the byte array just built.
    let obj = unsafe { JObject::from_raw(obj_raw) };
    let arg = unsafe { JObject::from_raw(array.as_raw() as jobject) };
    let _ = env.call_method(&obj, "onTokenBytes", "([B)V", &[JValue::Object(&arg)]);
    // A Java-side exception must not leak into the next JNI
    // call; the C bridge never checked, so clear and move on.
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    let _ = env.delete_local_ref(array);
}

/// `nativeSetDiagPath(String path)`: point the step mirror at
/// the step file, make sure global init has happened, install
/// the crash handlers, and mark the bridge ready.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeSetDiagPath(
    mut env: JNIEnv,
    _obj: JObject,
    path: JString,
) {
    let path_text = jstring_to_string(&mut env, &path);
    let step_path = PathBuf::from(&path_text);
    if let Some(files_dir) = step_path.parent() {
        state::ensure_init(files_dir.to_path_buf());
    }
    state::install_crash_handlers();
    state::set_step_path(&path_text);
    state::set_step("bridge ready");
}

/// `nativeLoad(String modelPath, int nCtx, int nThreads)`:
/// load the model through pa-inference and keep the session in
/// the global slot. Positive arguments override the settings
/// values, as the Java shell passed its compiled-in numbers.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeLoad(
    mut env: JNIEnv,
    _obj: JObject,
    model_path: JString,
    n_ctx: jint,
    n_threads: jint,
) -> jboolean {
    let path_text = jstring_to_string(&mut env, &model_path);
    let mut settings = state::settings_or_default();
    if n_ctx > 0 {
        settings.n_ctx = n_ctx as u32;
    }
    if n_threads > 0 {
        settings.n_threads = n_threads as u32;
    }
    let step = |text: &str| state::set_step(text);
    match Session::load(&path_text, &settings, &step) {
        Ok(session) => {
            // Install the cancel token outside the session
            // slot (KG17): the cancel export must reach it
            // while a generate holds the session lock.
            state::GENERATE_CANCEL.set(Some(session.cancel_token()));
            *state::SESSION.lock() = Some(session);
            JNI_TRUE
        }
        Err(_) => JNI_FALSE,
    }
}

/// `nativeGenerate(byte[] userUtf8, int maxTokens)`: run one
/// chat turn. Streamed pieces pass through one `ThinkFilter`
/// for the whole call; each visible chunk goes to Java as raw
/// bytes, the filter tail is flushed at the end, and whether
/// the model thought is recorded for `nativeLastGenerateThought`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeGenerate(
    env: JNIEnv,
    obj: JObject,
    user_utf8: JByteArray,
    max_tokens: jint,
) -> jboolean {
    let Ok(user_bytes) = env.convert_byte_array(&user_utf8) else {
        return JNI_FALSE;
    };
    let mut settings = state::settings_or_default();
    // A per-thread system prompt (a Pal's prompt, Phase 4)
    // overrides the configured one for this call only; the
    // stored settings are never rewritten.
    let prompt_override = state::SYSTEM_PROMPT.get();
    if !prompt_override.is_empty() {
        settings.system_prompt = prompt_override;
    }
    let mut slot = state::SESSION.lock();
    let Some(session) = slot.as_mut() else {
        return JNI_FALSE;
    };
    // Raw handles for the token callback. The generate runs
    // entirely on this thread, so both stay valid throughout,
    // exactly as the C bridge's `env` and `self` did.
    let env_ptr = env.get_native_interface();
    let obj_raw = obj.as_raw();
    let step = |text: &str| state::set_step(text);
    let mut filter = ThinkFilter::new();
    let mut on_piece = |piece: &[u8]| {
        let visible = filter.feed(piece);
        // SAFETY: `env_ptr` and `obj_raw` are this call's own
        // env and object, used only on this thread (see above).
        unsafe { emit_token_bytes(env_ptr, obj_raw, &visible) };
    };
    let ok = session.generate_thinking(
        &user_bytes,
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

/// `nativeGenerateWithGrammar(byte[] userUtf8, int maxTokens,
/// String grammar)`: run one chat turn constrained by a GBNF
/// grammar, mirroring `nativeGenerate` call for call. An empty
/// grammar string means no constraint. Streamed pieces pass
/// through one `ThinkFilter` for the whole call; each visible
/// chunk goes to Java as raw bytes, the filter tail is flushed
/// at the end, and whether the model thought is recorded for
/// `nativeLastGenerateThought`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeGenerateWithGrammar(
    mut env: JNIEnv,
    obj: JObject,
    user_utf8: JByteArray,
    max_tokens: jint,
    grammar: JString,
) -> jboolean {
    let Ok(user_bytes) = env.convert_byte_array(&user_utf8) else {
        return JNI_FALSE;
    };
    let grammar_text = jstring_to_string(&mut env, &grammar);
    let grammar = if grammar_text.is_empty() {
        None
    } else {
        Some(grammar_text.as_str())
    };
    let mut settings = state::settings_or_default();
    // A per-thread system prompt (a Pal's prompt, Phase 4)
    // overrides the configured one for this call only; the
    // stored settings are never rewritten.
    let prompt_override = state::SYSTEM_PROMPT.get();
    if !prompt_override.is_empty() {
        settings.system_prompt = prompt_override;
    }
    let mut slot = state::SESSION.lock();
    let Some(session) = slot.as_mut() else {
        return JNI_FALSE;
    };
    // Raw handles for the token callback. The generate runs
    // entirely on this thread, so both stay valid throughout,
    // exactly as the C bridge's `env` and `self` did.
    let env_ptr = env.get_native_interface();
    let obj_raw = obj.as_raw();
    let step = |text: &str| state::set_step(text);
    let mut filter = ThinkFilter::new();
    let mut on_piece = |piece: &[u8]| {
        let visible = filter.feed(piece);
        // SAFETY: `env_ptr` and `obj_raw` are this call's own
        // env and object, used only on this thread (see above).
        unsafe { emit_token_bytes(env_ptr, obj_raw, &visible) };
    };
    let ok = session.generate_with_grammar_thinking(
        &user_bytes,
        max_tokens.max(0) as u32,
        &settings,
        grammar,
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

/// `nativeSetSystemPrompt(String prompt)`: store the open
/// thread's system prompt as the override the next
/// `nativeGenerate` call applies over the configured
/// `system_prompt`. An empty string clears the override. The
/// Java local provider sets it on every turn, so a prompt
/// from one thread can never leak into another thread's turn.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeSetSystemPrompt(
    mut env: JNIEnv,
    _obj: JObject,
    prompt: JString,
) {
    let text = jstring_to_string(&mut env, &prompt);
    state::SYSTEM_PROMPT.set(text);
}

/// `nativeSetLocalThinking(int mode)`: store the turn's
/// resolved local thinking instruction (NG10 R3b) the next
/// generate applies when it renders the prompt: 0 renders
/// with enable_thinking off, 1 with it on, and any other
/// value clears the instruction, which renders exactly as
/// builds before this release did. The Java local provider
/// sets it on every turn beside the system prompt, so an
/// instruction from one thread can never leak into another
/// thread's turn.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeSetLocalThinking(
    _env: JNIEnv,
    _obj: JObject,
    mode: jint,
) {
    state::LOCAL_THINKING.set(match mode {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    });
}

/// `nativeFree()`: drop the session, freeing the llama context
/// and model through pa-inference's `Drop`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeFree(
    _env: JNIEnv,
    _obj: JObject,
) {
    state::GENERATE_CANCEL.set(None);
    *state::SESSION.lock() = None;
}

/// `nativeCancelGenerate()`: cut the running local generate
/// mid step (KG17). Sets the loaded session's cancel token
/// through the slot that lives outside the session lock, so
/// the press lands while the generate is still running; the
/// generate loop sees it at its next token, ends as
/// cancelled, and its caller settles the run as stopped.
/// A press with no model loaded is a plain no-op, logged so
/// the stop path stays visible in the diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeCancelGenerate(
    _env: JNIEnv,
    _obj: JObject,
) {
    if state::GENERATE_CANCEL.cancel() {
        state::diag_log("generate cancel requested: the running local generate will stop mid step");
        state::set_step("generate cancel requested");
    } else {
        state::diag_log("generate cancel requested with no model loaded: nothing to cut");
    }
}

/// `nativeLastGenerateCancelled()`: whether the last local
/// generate ended on a cancel rather than finishing or
/// failing, so the shell can settle and label the step
/// honestly. Reads the session slot; call it after a
/// generate returns, never while one is running.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_LlamaBridge_nativeLastGenerateCancelled(
    _env: JNIEnv,
    _obj: JObject,
) -> jboolean {
    let slot = state::SESSION.lock();
    match slot.as_ref() {
        Some(session) if session.last_generate_cancelled() => JNI_TRUE,
        _ => JNI_FALSE,
    }
}
