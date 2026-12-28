//! Live Mode and the floating panel `Core` JNI
//! exports (parity KG29, with U17): the native
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`
//! for reading and saving the Live Mode settings,
//! for the system prompt and the start_task schema,
//! for formatting and parsing the saved transcript,
//! for stepping the session phase machine, for the
//! floating panel's availability check, and for the
//! per-turn voice route.
//!
//! The wire is thin, like `crate::brief_jni`: the
//! decisions live in pa-live-mode (core/34-live-mode);
//! this file only maps the named settings in
//! core/01-config onto the crate's config, carries
//! JSON across, and writes diag lines. The session
//! machine itself is stateless here: the shell
//! passes the session's wire state in with each step
//! and stores what comes back, so a process death
//! mid-session loses nothing the transcript did not
//! already save.
//!
//! The wire fails closed and quiet: bad input
//! answers a refusal document with a plain words
//! reason, and every problem lands on the diag
//! channel. Speech, reply text, and transcripts
//! never ride a telemetry pulse; the shell pulses
//! the event names in pa_live_mode::diag only.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_live_mode::{
    availability, report, route_for_turn, system_prompt, use_cloud_whisper, AssistantFacts,
    LiveAccess, LiveConfig, LiveExchange, LivePhase, LiveSession, PanelState, VoiceSettings,
};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Live Mode slice of the live settings.
fn live_config() -> LiveConfig {
    let settings = state::settings_or_default();
    LiveConfig {
        enabled: settings.live_mode_enabled,
        access: LiveAccess::parse(&settings.live_mode_access),
        speak_replies: settings.live_mode_speak_replies,
        silence_ms: settings.live_mode_silence_ms,
        provider_id: settings.live_mode_provider_id.clone(),
        model: settings.live_mode_model.clone(),
        max_transcript_chars: settings.live_mode_max_transcript_chars as usize,
        max_output_tokens: settings.live_mode_max_output_tokens,
        speech_start_timeout_ms: settings.live_mode_speech_start_timeout_ms,
    }
    .clamped()
}

/// One string field of the input document, or empty.
fn field_str(doc: &Value, name: &str) -> String {
    doc.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// One bool field of the input document.
fn field_bool(doc: &Value, name: &str) -> Option<bool> {
    doc.get(name).and_then(Value::as_bool)
}

/// One integer field of the input document, or 0.
fn field_i64(doc: &Value, name: &str) -> i64 {
    doc.get(name).and_then(Value::as_i64).unwrap_or(0)
}

/// Parse an input document, logging and answering
/// None on failure.
fn parse_doc(input: &str, what: &str) -> Option<Value> {
    match serde_json::from_str(input) {
        Ok(doc) => Some(doc),
        Err(e) => {
            state::diag_log(&format!(
                "live mode: the {what} document did not parse ({e})"
            ));
            None
        }
    }
}

fn config_json(config: &LiveConfig, panel_enabled: bool) -> String {
    json!({
        "enabled": config.enabled,
        "access": config.access.as_str(),
        "speakReplies": config.speak_replies,
        "silenceMs": config.silence_ms,
        "providerId": config.provider_id,
        "model": config.model,
        "maxTranscriptChars": config.max_transcript_chars,
        "maxOutputTokens": config.max_output_tokens,
        "speechStartTimeoutMs": config.speech_start_timeout_ms,
        "panelEnabled": panel_enabled,
    })
    .to_string()
}

/// `nativeLiveSettingsJson()`: the Live Mode settings
/// as one document, for the Live surface.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLiveSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let panel = state::settings_or_default().assistant_panel_enabled;
    string_to_jstring(&mut env, &config_json(&live_config(), panel))
}

/// Apply the Live Mode settings from one document:
/// {enabled, access, speakReplies, silenceMs,
/// providerId, model, panelEnabled}. An access value
/// outside the three levels is refused whole.
fn save_live_settings(doc: &Value) -> bool {
    if let Some(access) = doc.get("access").and_then(Value::as_str) {
        if !matches!(access, "talk" | "read" | "start_tasks") {
            state::diag_log("live mode: settings save refused, the access level is unknown");
            return false;
        }
    }
    let saved = state::with_state(|state| {
        if let Some(v) = field_bool(doc, "enabled") {
            state.settings.live_mode_enabled = v;
        }
        if let Some(v) = doc.get("access").and_then(Value::as_str) {
            state.settings.live_mode_access = v.to_owned();
        }
        if let Some(v) = field_bool(doc, "speakReplies") {
            state.settings.live_mode_speak_replies = v;
        }
        if let Some(v) = doc.get("silenceMs").and_then(Value::as_i64) {
            state.settings.live_mode_silence_ms = v;
        }
        if let Some(v) = doc.get("providerId").and_then(Value::as_str) {
            state.settings.live_mode_provider_id = v.to_owned();
        }
        if let Some(v) = doc.get("model").and_then(Value::as_str) {
            state.settings.live_mode_model = v.to_owned();
        }
        if let Some(v) = field_bool(doc, "panelEnabled") {
            state.settings.assistant_panel_enabled = v;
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
            state::diag_log("live mode: settings saved");
            true
        }
        _ => {
            state::diag_log("live mode: settings save failed, the settings could not be written");
            false
        }
    }
}

/// `nativeLiveSaveSettingsJson(String json)`: save
/// the Live Mode settings from one document.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLiveSaveSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &doc_json);
    let Some(doc) = parse_doc(&text, "settings") else {
        return JNI_FALSE;
    };
    if save_live_settings(&doc) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeLivePromptJson(String access)`: the system
/// prompt and the start_task schema for one access
/// level, plus whether a Live session may start at
/// all under the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLivePromptJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    access_json: JString<'local>,
) -> JString<'local> {
    let access = LiveAccess::parse(&jstring_to_string(&mut env, &access_json));
    let config = live_config();
    let out = json!({
        "mayStart": config.enabled,
        "access": access.as_str(),
        "systemPrompt": system_prompt(access),
        "startTaskTool": pa_live_mode::start_task_schema(),
        "turnPrefix": pa_live_mode::TURN_PREFIX,
        "maxOutputTokens": config.max_output_tokens,
    });
    string_to_jstring(&mut env, &out.to_string())
}

/// Exchanges out of a document's `exchanges` array.
fn exchanges_from(doc: &Value) -> Vec<LiveExchange> {
    doc.get("exchanges")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| LiveExchange {
                    user: field_str(row, "user"),
                    reply: field_str(row, "reply"),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn exchanges_json(exchanges: &[LiveExchange]) -> Value {
    json!(exchanges
        .iter()
        .map(|e| json!({"user": e.user, "reply": e.reply}))
        .collect::<Vec<_>>())
}

/// `nativeLiveTranscriptJson(String json)`: format
/// {exchanges} into the one saved transcript message
/// body, or parse {text} back into exchanges. The
/// answer carries both the text and the exchanges.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLiveTranscriptJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    let text_in = jstring_to_string(&mut env, &doc_json);
    let Some(doc) = parse_doc(&text_in, "transcript") else {
        return string_to_jstring(&mut env, "{\"text\":\"\",\"exchanges\":[]}");
    };
    let config = live_config();
    let (text, exchanges) = if doc.get("text").and_then(Value::as_str).is_some() {
        let raw = field_str(&doc, "text");
        let parsed = pa_live_mode::parse(&raw);
        (raw, parsed)
    } else {
        let exchanges = exchanges_from(&doc);
        let text = pa_live_mode::format(&exchanges, config.max_transcript_chars);
        (text, exchanges)
    };
    let out = json!({
        "text": text,
        "exchanges": exchanges_json(&exchanges),
        "titleSource": pa_live_mode::title_source(&text),
    });
    string_to_jstring(&mut env, &out.to_string())
}

/// The wire state of one session, out and back.
fn session_from(doc: &Value) -> LiveSession {
    let state_doc = doc.get("session").cloned().unwrap_or(Value::Null);
    let phase = LivePhase::parse(&field_str(&state_doc, "phase"));
    let conversation = state_doc
        .get("conversation")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| (field_str(row, "role"), field_str(row, "text")))
                .collect()
        })
        .unwrap_or_default();
    LiveSession::restore(
        phase,
        exchanges_from(&state_doc),
        conversation,
        field_bool(&state_doc, "closed").unwrap_or(false),
    )
}

fn session_json(session: &LiveSession) -> Value {
    json!({
        "phase": session.phase.label().to_lowercase(),
        "exchanges": exchanges_json(&session.exchanges),
        "conversation": session.conversation.iter()
            .map(|(role, text)| json!({"role": role, "text": text}))
            .collect::<Vec<_>>(),
        "asking": session.asking,
        "tool": session.tool,
        "error": session.error,
        "closed": session.is_closed(),
    })
}

/// `nativeLiveSessionJson(String json)`: one step of
/// the session machine. Input: {session, action,
/// text, reply, failure, speak} where action is one
/// of ready, fail_start, utterance, tool_started,
/// tool_finished, reply_done, reply_stopped,
/// speech_done, pause, resume, interrupt, close.
/// A start step (action ready) is refused while the
/// master switch is off. The answer is the new wire
/// state plus the diag note for the step, counts
/// only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLiveSessionJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    let text_in = jstring_to_string(&mut env, &doc_json);
    let Some(doc) = parse_doc(&text_in, "session step") else {
        return string_to_jstring(&mut env, "{\"ok\":false,\"reason\":\"bad document\"}");
    };
    let config = live_config();
    let action = field_str(&doc, "action");
    if action == "ready" && !config.enabled {
        state::diag_log(&pa_live_mode::diag::refused_note("live mode is off"));
        let out = json!({"ok": false, "reason": "live mode is off"});
        return string_to_jstring(&mut env, &out.to_string());
    }
    let mut session = session_from(&doc);
    let text = field_str(&doc, "text");
    let reply = field_str(&doc, "reply");
    let failure = doc
        .get("failure")
        .and_then(Value::as_str)
        .filter(|f| !f.is_empty());
    match action.as_str() {
        "ready" => session.ready(),
        "fail_start" => session.fail_start(&text),
        "utterance" => session.utterance(&text),
        "tool_started" => session.tool_started(&text),
        "tool_finished" => session.tool_finished(&text),
        "reply_done" => session.reply_done(
            &reply,
            failure,
            config.speak_replies && field_bool(&doc, "speak").unwrap_or(true),
        ),
        "reply_stopped" => session.reply_stopped(&reply),
        "speech_done" => session.speech_done(),
        "pause" => session.pause(),
        "resume" => session.resume(),
        "interrupt" => session.interrupt(),
        "close" => session.close(),
        _ => {
            state::diag_log(&format!("live mode: unknown session action {action}"));
            let out = json!({"ok": false, "reason": "unknown action"});
            return string_to_jstring(&mut env, &out.to_string());
        }
    }
    let note = if action == "reply_done" {
        let last = session.exchanges.last();
        pa_live_mode::diag::turn_note(
            last.map(|e| e.user.chars().count()).unwrap_or(0),
            last.map(|e| e.reply.chars().count()).unwrap_or(0),
        )
    } else if action == "close" {
        pa_live_mode::diag::ended_note(session.exchanges.len())
    } else {
        format!("live mode: step {action}, phase {}", session.phase.label())
    };
    state::diag_log(&note);
    let out = json!({"ok": true, "session": session_json(&session), "note": note});
    string_to_jstring(&mut env, &out.to_string())
}

/// Facts out of a panel document.
fn facts_from(doc: &Value) -> AssistantFacts {
    AssistantFacts {
        active: field_bool(doc, "active").unwrap_or(false),
        voice_feature: field_bool(doc, "voiceFeature").unwrap_or(false),
        role_available: doc.get("roleAvailable").and_then(Value::as_bool),
        main_profile: field_bool(doc, "mainProfile").unwrap_or(true),
        low_ram: field_bool(doc, "lowRam").unwrap_or(false),
        manufacturer: field_str(doc, "manufacturer"),
        brand: field_str(doc, "brand"),
        model: field_str(doc, "model"),
        release: field_str(doc, "release"),
        sdk: field_i64(doc, "sdk"),
    }
}

/// `nativeLivePanelJson(String json)`: the floating
/// panel's availability verdict and plain report
/// from the device facts the shell read, plus one
/// panel state step. Input: {facts, appVersion,
/// panel, action, text, spoken, withScreen} where
/// action is one of show, hide, draft, listening,
/// screen, send. A send answers the PanelSend
/// decision or null.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLivePanelJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    let text_in = jstring_to_string(&mut env, &doc_json);
    let Some(doc) = parse_doc(&text_in, "panel") else {
        return string_to_jstring(&mut env, "{\"ok\":false,\"reason\":\"bad document\"}");
    };
    let facts = facts_from(&doc);
    let verdict = availability(&facts);
    let panel_doc = doc.get("panel").cloned().unwrap_or(Value::Null);
    let mut panel = PanelState {
        visible: field_bool(&panel_doc, "visible").unwrap_or(false),
        draft: field_str(&panel_doc, "draft"),
        listening: field_bool(&panel_doc, "listening").unwrap_or(false),
        with_screen: field_bool(&panel_doc, "withScreen").unwrap_or(false),
        last_sent: panel_doc
            .get("lastSent")
            .and_then(Value::as_str)
            .map(str::to_owned),
        sent_count: panel_doc
            .get("sentCount")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
    };
    let action = field_str(&doc, "action");
    let mut send: Option<pa_live_mode::PanelSend> = None;
    match action.as_str() {
        "show" => panel.show(),
        "hide" => panel.hide(),
        "draft" => panel.set_draft(&field_str(&doc, "text")),
        "listening" => panel.set_listening(field_bool(&doc, "listening").unwrap_or(false)),
        "screen" => panel.set_with_screen(field_bool(&doc, "withScreen").unwrap_or(false)),
        "send" => send = panel.send(field_bool(&doc, "spoken").unwrap_or(false)),
        "" => {}
        _ => {
            state::diag_log(&format!("live mode: unknown panel action {action}"));
            let out = json!({"ok": false, "reason": "unknown action"});
            return string_to_jstring(&mut env, &out.to_string());
        }
    }
    if send.is_some() {
        state::diag_log(&format!(
            "live mode: panel sent a line, {} this showing",
            panel.sent_count
        ));
    }
    let out = json!({
        "ok": true,
        "availability": verdict.as_str(),
        "report": report(&facts, &field_str(&doc, "appVersion")),
        "panel": {
            "visible": panel.visible,
            "draft": panel.draft,
            "listening": panel.listening,
            "withScreen": panel.with_screen,
            "lastSent": panel.last_sent,
            "sentCount": panel.sent_count,
        },
        "send": send.map(|s| json!({"text": s.text, "spoken": s.spoken, "withScreen": s.with_screen})),
    });
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeLiveVoiceRouteJson(String json)`: the
/// voice route for one turn (parity U17). Input:
/// {turn, ttsEngine, voiceName, voiceEngine,
/// whisperModel}. The route is the saved engine and
/// the saved or default voice for every turn; the
/// answer proves it by carrying the turn back with
/// the route that turn takes.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLiveVoiceRouteJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    let text_in = jstring_to_string(&mut env, &doc_json);
    let Some(doc) = parse_doc(&text_in, "voice route") else {
        return string_to_jstring(&mut env, "{\"ok\":false,\"reason\":\"bad document\"}");
    };
    let settings = VoiceSettings {
        tts_engine: field_str(&doc, "ttsEngine"),
        voice_name: field_str(&doc, "voiceName"),
        voice_engine: field_str(&doc, "voiceEngine"),
        whisper_model: field_str(&doc, "whisperModel"),
    };
    let turn = field_i64(&doc, "turn").max(0) as u32;
    let route = route_for_turn(&settings, turn);
    let out = json!({
        "ok": true,
        "turn": turn,
        "ttsEngine": route.tts_engine,
        "voiceName": route.voice_name,
        "voiceIsSaved": route.voice_is_saved,
        "useCloudWhisper": use_cloud_whisper(&settings),
        "whisperModel": pa_live_mode::whisper_model(&settings),
    });
    string_to_jstring(&mut env, &out.to_string())
}
