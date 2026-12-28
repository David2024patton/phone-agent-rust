//! The voice session and speech `Core` JNI exports
//! (Phase 13 part one): the recording session lifecycle,
//! the transcription door calls, and the speech text prep
//! declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire: the segmentation, the WAV
//! encoding, the door client, and the gate live in
//! pa-voice-in, and the speech text prep lives in
//! pa-voice-out. This file only owns the one live session
//! (held on `AppState` beside the settings), the segment
//! files it writes under `files_dir/voice/`, and the JSON
//! shapes the shell reads. Diag lines name the door and the
//! outcome only, never transcript text or an auth value.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JByteArray, JClass, JString};
use jni::JNIEnv;
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state::{self, AppState};

/// One live recording session: the segmenter fed by the
/// shell's microphone frames, the directory its finished
/// segments land in, and the running tallies the push and
/// stop replies report. Held on `AppState.voice_session`;
/// `None` means no session is recording.
pub struct VoiceSession {
    /// The voice activity segmenter for this session.
    pub segmenter: pa_voice_in::Segmenter,
    /// The session directory under `files_dir/voice/`.
    pub dir: PathBuf,
    /// The sample rate the shell records at, from settings.
    pub sample_rate: u32,
    /// Speech milliseconds so far, from the last push.
    pub speech_ms: u64,
    /// Total milliseconds so far, from the last push.
    pub total_ms: u64,
    /// Every segment written so far, in order.
    pub written: Vec<WrittenSegment>,
}

/// One segment file written to the session directory.
pub struct WrittenSegment {
    index: u32,
    path: String,
    seconds: f64,
}

impl WrittenSegment {
    fn to_json(&self) -> serde_json::Value {
        json!({
            "index": self.index,
            "path": self.path,
            "seconds": self.seconds,
        })
    }
}

/// The plain refusal shape every voice export shares.
fn error_json(message: &str) -> String {
    json!({ "ok": false, "error": message }).to_string()
}

/// Write one finished segment as `seg-<index>.wav` in the
/// session directory and record it on the session. A write
/// failure is no record, and the failure comes back as a
/// diag message for the caller to log; the segment audio
/// is gone either way once the segmenter hands it over.
///
/// The message is returned, never logged here: this runs
/// inside the caller's `with_state` closure, and
/// `state::diag_log` takes the state lock itself, so
/// logging from inside the lock deadlocks the thread
/// against its own lock. Every diag line in this file is
/// emitted after `with_state` returns, for the same
/// reason.
fn write_segment(session: &mut VoiceSession, segment: &pa_voice_in::Segment) -> Option<String> {
    let path = session.dir.join(format!("seg-{}.wav", segment.index));
    let wav = pa_voice_in::encode_wav(&segment.pcm, session.sample_rate);
    match std::fs::write(&path, &wav) {
        Ok(()) => {
            let seconds = segment.end_ms.saturating_sub(segment.start_ms) as f64 / 1000.0;
            session.written.push(WrittenSegment {
                index: segment.index,
                path: path.to_string_lossy().into_owned(),
                seconds,
            });
            None
        }
        Err(e) => Some(format!(
            "voice: segment {} could not be written to {}: {e}",
            segment.index,
            path.display()
        )),
    }
}

/// Finish the session on the state: flush the segmenter's
/// trailing segment, take the session out of the state, and
/// hand back its written segments, its tallies, and any
/// diag messages the caller must log once the state lock
/// is released. `None` when no session is active.
fn finish_session(state: &mut AppState) -> Option<(Vec<WrittenSegment>, u64, u64, Vec<String>)> {
    let mut session = state.voice_session.take()?;
    let mut diag_messages = Vec::new();
    if let Some(segment) = session.segmenter.finish() {
        if let Some(message) = write_segment(&mut session, &segment) {
            diag_messages.push(message);
        }
    }
    Some((
        session.written,
        session.speech_ms,
        session.total_ms,
        diag_messages,
    ))
}

/// Emit the diag messages a `with_state` closure collected
/// while it held the state lock. Called only after the
/// lock is released; see `write_segment` for why.
fn log_collected(messages: &[String]) {
    for message in messages {
        state::diag_log(message);
    }
}

fn segments_json(written: &[WrittenSegment]) -> serde_json::Value {
    serde_json::Value::Array(written.iter().map(WrittenSegment::to_json).collect())
}

/// `nativeVoiceSessionStartJson()`: open a recording
/// session. Refuses in plain words when the device gate
/// fails (checked with free RAM unknown, so only the
/// enabled and road checks apply here; the shell runs
/// `nativeVoiceGateJson` with the real free RAM first) or
/// when a session is already active. On success the
/// session directory is created under `files_dir/voice/`
/// and named in the reply.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceSessionStartJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let outcome = state::with_state(|state| {
        if state.voice_session.is_some() {
            return (
                error_json("a voice session is already recording"),
                Vec::new(),
            );
        }
        let settings = &state.settings;
        let (road, recognized) = pa_voice_in::road_from_setting(&settings.transcription_road);
        if !recognized {
            return (
                error_json("the transcription road setting is not a recognized road"),
                Vec::new(),
            );
        }
        let verdict = pa_voice_in::device_gate(
            settings.voice_enabled,
            road,
            u64::MAX,
            settings.voice_memory_fit_min_free_mb,
        );
        if !verdict.ok {
            return (error_json(&verdict.reason), Vec::new());
        }
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dir = state
            .files_dir
            .join("voice")
            .join(format!("session-{millis}"));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return (
                error_json(&format!(
                    "the voice session folder could not be created: {e}"
                )),
                Vec::new(),
            );
        }
        let segmenter =
            pa_voice_in::Segmenter::new(pa_voice_in::VadConfig::from_settings(settings));
        state.voice_session = Some(VoiceSession {
            segmenter,
            dir: dir.clone(),
            sample_rate: settings.voice_sample_rate_hz,
            speech_ms: 0,
            total_ms: 0,
            written: Vec::new(),
        });
        let started = format!("voice: session started in {}", dir.display());
        (
            json!({
                "ok": true,
                "sessionDir": dir.to_string_lossy(),
            })
            .to_string(),
            vec![started],
        )
    });
    let (reply, diag_messages) =
        outcome.unwrap_or_else(|| (error_json("the app core is not set up yet"), Vec::new()));
    log_collected(&diag_messages);
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceSessionPushJson(byte[] pcmLe16)`: feed one
/// frame of little-endian 16-bit PCM to the session's
/// segmenter, write any segments it completes, and report
/// the live level, whether speech is active, the running
/// tallies, and the segments this frame finished. An odd
/// trailing byte is dropped with a diag line. When the
/// total passes the settings' max record seconds, the
/// session is finished exactly like stop and the reply
/// carries `"capped": true`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceSessionPushJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pcm_le16: JByteArray<'local>,
) -> JString<'local> {
    let bytes = env.convert_byte_array(&pcm_le16).unwrap_or_default();
    let (pairs, trailing) = bytes.as_chunks::<2>();
    if !trailing.is_empty() {
        state::diag_log("voice: push frame had an odd byte count, the trailing byte was dropped");
    }
    let samples: Vec<i16> = pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect();
    let outcome = state::with_state(|state| {
        let max_record_seconds = state.settings.voice_max_record_seconds as u64;
        let Some(session) = state.voice_session.as_mut() else {
            return (error_json("no voice session is recording"), Vec::new());
        };
        let outcome = session.segmenter.push(&samples);
        session.speech_ms = outcome.speech_ms;
        session.total_ms = outcome.total_ms;
        let written_before = session.written.len();
        let mut diag_messages = Vec::new();
        for segment in &outcome.completed {
            if let Some(message) = write_segment(session, segment) {
                diag_messages.push(message);
            }
        }
        let completed: Vec<serde_json::Value> = session.written[written_before..]
            .iter()
            .map(WrittenSegment::to_json)
            .collect();
        let capped = outcome.total_ms / 1000 >= max_record_seconds;
        if !capped {
            return (
                json!({
                    "ok": true,
                    "level": outcome.level,
                    "speechActive": outcome.speech_active,
                    "speechSeconds": outcome.speech_ms / 1000,
                    "totalSeconds": outcome.total_ms / 1000,
                    "segments": completed,
                })
                .to_string(),
                diag_messages,
            );
        }
        let Some((written, speech_ms, total_ms, finish_messages)) = finish_session(state) else {
            return (error_json("no voice session is recording"), diag_messages);
        };
        diag_messages.extend(finish_messages);
        diag_messages
            .push("voice: session reached the max record length and was finished".to_string());
        (
            json!({
                "ok": true,
                "capped": true,
                "level": outcome.level,
                "speechActive": outcome.speech_active,
                "speechSeconds": speech_ms / 1000,
                "totalSeconds": total_ms / 1000,
                "segments": segments_json(&written),
            })
            .to_string(),
            diag_messages,
        )
    });
    let (reply, diag_messages) =
        outcome.unwrap_or_else(|| (error_json("the app core is not set up yet"), Vec::new()));
    log_collected(&diag_messages);
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceSessionStopJson()`: finish the active
/// session, write its trailing segment if it has one, and
/// report every segment the session wrote with the final
/// tallies.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceSessionStopJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let outcome = state::with_state(|state| match finish_session(state) {
        Some((written, speech_ms, total_ms, mut diag_messages)) => {
            diag_messages.push("voice: session stopped".to_string());
            (
                json!({
                    "ok": true,
                    "segments": segments_json(&written),
                    "speechSeconds": speech_ms / 1000,
                    "totalSeconds": total_ms / 1000,
                })
                .to_string(),
                diag_messages,
            )
        }
        None => (error_json("no voice session is recording"), Vec::new()),
    });
    let (reply, diag_messages) =
        outcome.unwrap_or_else(|| (error_json("the app core is not set up yet"), Vec::new()));
    log_collected(&diag_messages);
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceTranscribeJson(String wavPath, String
/// doorAuth)`: send one WAV file to the active
/// transcription door and return its text. An empty
/// `doorAuth` sends no credentials; a non-empty one is the
/// door's basic-auth value. Diag lines name the door and
/// the outcome, never the transcript or the auth value.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceTranscribeJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    wav_path: JString<'local>,
    door_auth: JString<'local>,
) -> JString<'local> {
    let wav_path = jstring_to_string(&mut env, &wav_path);
    let door_auth = jstring_to_string(&mut env, &door_auth);
    let settings = state::settings_or_default();
    let door = pa_voice_in::active_url(&settings).to_string();
    let reply = match std::fs::read(&wav_path) {
        Ok(bytes) => {
            let file_name = PathBuf::from(&wav_path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let transcriber = pa_voice_in::Transcriber::new(
                &door,
                settings.transcription_connect_timeout_ms,
                settings.transcription_read_timeout_ms,
            );
            let basic_auth = if door_auth.is_empty() {
                None
            } else {
                Some(door_auth.as_str())
            };
            match transcriber.transcribe_wav(&bytes, &file_name, basic_auth) {
                Ok(transcript) => {
                    state::diag_log(&format!(
                        "voice: transcribe via {door} ok, {} door segments",
                        transcript.door_segments
                    ));
                    json!({
                        "ok": true,
                        "text": transcript.text,
                        "doorSegments": transcript.door_segments,
                        "door": door,
                    })
                    .to_string()
                }
                Err(e) => {
                    state::diag_log(&format!("voice: transcribe via {door} failed: {e}"));
                    json!({
                        "ok": false,
                        "error": e.to_string(),
                        "door": door,
                    })
                    .to_string()
                }
            }
        }
        Err(e) => {
            state::diag_log(&format!("voice: transcribe could not read {wav_path}: {e}"));
            json!({
                "ok": false,
                "error": format!("the recording could not be read: {e}"),
                "door": door,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceDoorHealthJson(String doorAuth)`: ask the
/// active transcription door for its health. The door's
/// health route needs no auth, so the auth argument is
/// accepted for signature stability and never sent.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceDoorHealthJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    _door_auth: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let door = pa_voice_in::active_url(&settings).to_string();
    let transcriber = pa_voice_in::Transcriber::new(
        &door,
        settings.transcription_connect_timeout_ms,
        settings.transcription_read_timeout_ms,
    );
    let reply = match transcriber.health() {
        Ok(detail) => {
            state::diag_log(&format!("voice: door health via {door} ok"));
            json!({
                "ok": true,
                "door": door,
                "detail": detail,
            })
            .to_string()
        }
        Err(e) => {
            state::diag_log(&format!("voice: door health via {door} failed: {e}"));
            json!({
                "ok": false,
                "error": e.to_string(),
                "door": door,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceWerGradeJson(String referenceText, String
/// transcriptText)`: grade one transcript against its
/// known reference with the WER grade in pa-voice-in,
/// enforcing the named ceiling
/// (`voice_wer_ceiling_percent`) under its named switch
/// (`voice_wer_enforcement_enabled`). The reply carries
/// the measurement, the verdict, the action, and the
/// plain-words reason. A breach is stated on the diag
/// channel with the numbers only: the reason text never
/// carries transcript or reference words. The transcript
/// is the caller's and is never dropped by a grade: a
/// breach flags it and keeps it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceWerGradeJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    reference_text: JString<'local>,
    transcript_text: JString<'local>,
) -> JString<'local> {
    let reference_text = jstring_to_string(&mut env, &reference_text);
    let transcript_text = jstring_to_string(&mut env, &transcript_text);
    let settings = state::settings_or_default();
    let verdict = pa_voice_in::wer_grade(
        &reference_text,
        &transcript_text,
        settings.voice_wer_ceiling_percent,
        settings.voice_wer_enforcement_enabled,
    );
    let gate = pa_voice_in::wer_road_gate(&verdict);
    if verdict.action == pa_voice_in::WerAction::FlagAndKeep {
        state::diag_log(&format!(
            "voice: {} {}",
            pa_voice_in::wer::events::WER_BREACH,
            verdict.reason
        ));
    } else if verdict.measured {
        state::diag_log(&format!(
            "voice: {} {}",
            pa_voice_in::wer::events::WER_GRADED,
            verdict.reason
        ));
    }
    let reply = json!({
        "ok": true,
        "measured": verdict.measured,
        "edits": verdict.edits,
        "referenceWords": verdict.reference_words,
        "werTenthsPercent": verdict.wer_tenths_percent,
        "ceilingPercent": verdict.ceiling_percent,
        "withinCeiling": verdict.within_ceiling,
        "action": verdict.action.as_str(),
        "reason": verdict.reason,
        "roadGateOk": gate.ok,
        "roadGateReason": gate.reason,
    })
    .to_string();
    string_to_jstring(&mut env, &reply)
}

/// `nativeVoiceSpeakTextJson(String replyText)`: prepare
/// one assistant reply for speech with pa-voice-out (think
/// blocks stripped, text chunked at the settings' first
/// and max chunk sizes) and return the cleaned text with
/// its chunks.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVoiceSpeakTextJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    reply_text: JString<'local>,
) -> JString<'local> {
    let reply_text = jstring_to_string(&mut env, &reply_text);
    let settings = state::settings_or_default();
    let speech = pa_voice_out::prepare_speech(
        &reply_text,
        settings.voice_speech_first_chunk_chars,
        settings.voice_speech_max_chunk_chars,
    );
    let reply = json!({
        "ok": true,
        "text": speech.text,
        "strippedThink": speech.stripped_think,
        "chunks": speech.chunks,
    })
    .to_string();
    string_to_jstring(&mut env, &reply)
}
