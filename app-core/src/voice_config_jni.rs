//! The voice settings `Core` JNI exports (Phase 13 part
//! one): the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for the
//! voice config read, the voice setting saves, the device
//! gate the shell checks before recording, and the
//! dictation robustness switch save plus the block read
//! the plain chat seam consumes.
//!
//! Every export is a thin wire like the ones in
//! `crate::multimodal_config_jni`: gather the arguments,
//! call the crate that owns the behavior (pa-config settings
//! through `crate::voice_config`, pa-voice-in for the road
//! rule and the device gate), and hand the result back. No
//! voice logic lives here. The recording session, the
//! transcription door calls, and the speech text prep live
//! in `crate::voice_jni`.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jdouble, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::voice_config::voice_config_json;

/// Apply one voice setting change and persist the settings
/// through the same save path the multimodal settings use
/// (`files_dir/settings.json`). `apply` returns false to
/// refuse the value, in which case nothing is saved.
/// Returns true when the settings were written; any refusal
/// or failure returns false with a diag line and leaves the
/// persisted settings as they were.
fn save_voice_setting(
    what: &str,
    apply: impl FnOnce(&mut pa_config::Settings) -> bool,
) -> jboolean {
    let saved = state::with_state(|state| {
        if !apply(&mut state.settings) {
            return None;
        }
        Some(
            state
                .settings
                .save(&state.files_dir.join("settings.json"))
                .is_ok(),
        )
    });
    match saved {
        Some(Some(true)) => {
            state::diag_log(&format!("voice: {what} saved"));
            JNI_TRUE
        }
        Some(None) => {
            state::diag_log(&format!(
                "voice: {what} refused, the value is not one this setting accepts"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!(
                "voice: {what} save failed, the settings could not be written"
            ));
            JNI_FALSE
        }
    }
}

/// `nativeVoiceConfigJson()`: the voice settings from the
/// live settings as one JSON object (see
/// `crate::voice_config`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = voice_config_json(&settings);
    string_to_jstring(&mut env, &json)
}

/// `nativeVoiceGateJson(long freeRamMb)`: the device gate
/// verdict for the current settings as
/// `{"ok": bool, "reason": String}`. The gate itself lives
/// in pa-voice-in; this wire only feeds it the live
/// settings (the master switch, the road the setting names,
/// and the memory-fit floor) plus the free RAM the shell
/// measured.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceGateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    free_ram_mb: jlong,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let (road, _recognized) = pa_voice_in::road_from_setting(&settings.transcription_road);
    let verdict = pa_voice_in::device_gate(
        settings.voice_enabled,
        road,
        free_ram_mb.max(0) as u64,
        settings.voice_memory_fit_min_free_mb,
    );
    let json = json!({
        "ok": verdict.ok,
        "reason": verdict.reason,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSetVoiceEnabled(boolean enabled)`: set the voice
/// master switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetVoiceEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_voice_setting("voice_enabled", move |settings| {
        settings.voice_enabled = flag;
        true
    })
}

/// `nativeSetTranscriptionRoad(String road)`: set the
/// transcription road and persist the settings. A value
/// pa-voice-in's road rule does not recognize is refused
/// and nothing is saved.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetTranscriptionRoad(
    mut env: JNIEnv,
    _class: JClass,
    road: JString,
) -> jboolean {
    let road = jstring_to_string(&mut env, &road);
    save_voice_setting("transcription_road", move |settings| {
        let (_road, recognized) = pa_voice_in::road_from_setting(&road);
        if !recognized {
            return false;
        }
        settings.transcription_road = road;
        true
    })
}

/// `nativeSetTranscriptionUsePublic(boolean usePublic)`:
/// set which transcription door is active (the public door
/// when true, the server door when false) and persist the
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetTranscriptionUsePublic(
    _env: JNIEnv,
    _class: JClass,
    use_public: jboolean,
) -> jboolean {
    let flag = use_public == JNI_TRUE;
    save_voice_setting("transcription_use_public", move |settings| {
        settings.transcription_use_public = flag;
        true
    })
}

/// `nativeSetTranscriptionServerUrl(String url)`: set the
/// server transcription door URL and persist the settings.
/// An empty URL is refused and nothing is saved.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetTranscriptionServerUrl(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jboolean {
    let url = jstring_to_string(&mut env, &url);
    save_voice_setting("transcription_server_url", move |settings| {
        if url.is_empty() {
            return false;
        }
        settings.transcription_server_url = url;
        true
    })
}

/// `nativeSetTranscriptionPublicUrl(String url)`: set the
/// public transcription door URL and persist the settings.
/// An empty URL is refused and nothing is saved.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetTranscriptionPublicUrl(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jboolean {
    let url = jstring_to_string(&mut env, &url);
    save_voice_setting("transcription_public_url", move |settings| {
        if url.is_empty() {
            return false;
        }
        settings.transcription_public_url = url;
        true
    })
}

/// `nativeSetSpeechOutEnabled(boolean enabled)`: set the
/// speech-out switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetSpeechOutEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_voice_setting("speech_out_enabled", move |settings| {
        settings.speech_out_enabled = flag;
        true
    })
}

/// `nativeSetVoiceTtsRate(double rate)`: set the
/// text-to-speech rate and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetVoiceTtsRate(
    _env: JNIEnv,
    _class: JClass,
    rate: jdouble,
) -> jboolean {
    save_voice_setting("voice_tts_rate", move |settings| {
        settings.voice_tts_rate = rate;
        true
    })
}

/// `nativeSetVoiceTtsVoice(String voice)`: set the
/// text-to-speech voice name and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetVoiceTtsVoice(
    mut env: JNIEnv,
    _class: JClass,
    voice: JString,
) -> jboolean {
    let voice = jstring_to_string(&mut env, &voice);
    save_voice_setting("voice_tts_voice", move |settings| {
        settings.voice_tts_voice = voice;
        true
    })
}

/// `nativeSetDictationRobustnessEnabled(boolean enabled)`:
/// set the dictation robustness switch and persist the
/// settings, through the same save path as every other
/// voice setting.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetDictationRobustnessEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_voice_setting("dictation_robustness_enabled", move |settings| {
        settings.dictation_robustness_enabled = flag;
        true
    })
}

/// `nativeDictationBlock()`: the dictation robustness
/// block for one chat turn, following the plain chat seam
/// pattern of `nativeMemoryRecallBlock` in
/// `crate::memory_jni`. The return is the block text
/// itself, read from the live settings: the pinned
/// `dictation_robustness_block` wording when
/// `dictation_robustness_enabled` is on, and an empty
/// string when the switch is off, so the caller appends
/// nothing. The text lives only in pa-config; this wire
/// carries it across unchanged and never logs it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDictationBlock<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let block = if settings.dictation_robustness_enabled {
        settings.dictation_robustness_block.clone()
    } else {
        String::new()
    };
    string_to_jstring(&mut env, &block)
}
