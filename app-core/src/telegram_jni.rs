//! The Telegram remote control `Core` JNI exports
//! (KG27): the settings read and save, the token
//! validation wire, the pairing scan, and the gateway
//! step, all thin wires over pa-telegram
//! (core/32-telegram).
//!
//! Secret handling, stated once for the whole file: the
//! bot token is a secret. It lives in the shell's KeyVault
//! only, under the telegram_connection record. The shell
//! hands it into the step, validate, and pairing exports
//! one call at a time; this file never logs it, never
//! writes it to the settings file, never puts it in the
//! gateway store, and never includes it in a returned
//! document. Returned documents carry the bot username,
//! counts, request ids, and status words only. Diag lines
//! carry pa-telegram's count-only notes. Telemetry pulses
//! for this family are event names only, emitted by the
//! shell.
//!
//! The gateway step is one pass of the original's four
//! loops: poll (getUpdates at the durable offset, ingest
//! through the allowlist gate), process (commands answer
//! directly, plain messages queue), and deliver (pending
//! deliveries go out to the paired chat). Prompts the step
//! queues are reported in its answer document; the shell
//! runs them through the ordinary agent path and calls
//! nativeTelegramCompleteJson with the final text, which
//! chunks and enqueues the reply for the next step's
//! delivery pass. A remote prompt rides the same approvals
//! ladder as a local one: nothing in this file creates an
//! approval or raises a permission.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_telegram::gateway::{complete_request, fail_request};
use pa_telegram::{BotApi, FileStore, GatewayStore, HttpBotClient, ProcessOutcome, TelegramConfig};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Telegram slice of the live settings.
fn telegram_config() -> TelegramConfig {
    let settings = state::settings_or_default();
    TelegramConfig {
        master_enabled: settings.telegram_enabled,
        enabled: settings.telegram_runtime_enabled,
        mode: settings.telegram_mode.clone(),
        base_url: settings.telegram_base_url.clone(),
        owner_chat_id: settings.telegram_owner_chat_id,
        text_max_chars: settings.telegram_text_max_chars,
        queue_max: settings.telegram_queue_max,
        chunk_chars: settings.telegram_chunk_chars,
        menu_page_size: settings.telegram_menu_page_size,
        action_expiry_ms: settings.telegram_action_expiry_ms,
        pairing_validity_ms: settings.telegram_pairing_validity_ms,
        terminal_kept: settings.telegram_terminal_kept,
        sent_kept: settings.telegram_sent_kept,
        poll_timeout_seconds: settings.telegram_poll_timeout_seconds,
        backoff_base_seconds: settings.telegram_backoff_base_seconds,
        backoff_cap_seconds: settings.telegram_backoff_cap_seconds,
        delivery_pause_ms: settings.telegram_delivery_pause_ms,
        help_text: pa_telegram::config::HELP_TEXT.to_string(),
    }
}

/// The gateway store path under the files dir.
fn gateway_path() -> Option<std::path::PathBuf> {
    let settings = state::settings_or_default();
    let files_dir = state::with_state(|s| s.files_dir.clone())?;
    Some(
        files_dir
            .join("telegram")
            .join(settings.telegram_gateway_file_name),
    )
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The bot id a token names (its numeric head), or 0.
fn bot_id_of(token: &str) -> i64 {
    token
        .split(':')
        .next()
        .and_then(|head| head.parse().ok())
        .unwrap_or(0)
}

/// A bridge for the step's command processing. Its agent
/// seam reports prompts as queued (the step answer lists
/// them for the shell's agent path); it never invents an
/// agent answer.
struct StepBridge {
    mode: String,
    owner_paired: bool,
    total_requests: usize,
}

impl pa_telegram::AgentBridge for StepBridge {
    fn status_text(&self) -> String {
        format!(
            "Telegram remote control is on. Mode: {}. Paired: {}. Saved requests: {}.",
            self.mode,
            if self.owner_paired { "yes" } else { "no" },
            self.total_requests
        )
    }

    fn start_prompt(&self, _request: &pa_telegram::Request) -> Result<String, String> {
        Err("Queued for the agent.".to_string())
    }

    fn stop_current(&self) -> String {
        "Stop requested. The app stops the current task from its own screen controls.".to_string()
    }

    fn new_chat(&self) -> String {
        "New chat noted. The next prompt starts a fresh chat in the app.".to_string()
    }

    fn pending_decision(&self, _request: &pa_telegram::Request) -> Option<pa_telegram::Decision> {
        None
    }

    fn decide(&self, _action: &pa_telegram::store::Action) -> Result<String, String> {
        Err("No decision is waiting.".to_string())
    }
}

/// `nativeTelegramSettingsJson()`: the Telegram settings
/// for the screen: switches, mode, bot username, paired
/// state, and the named base URL. Never the token.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let out = json!({
        "enabled": settings.telegram_enabled,
        "runtimeEnabled": settings.telegram_runtime_enabled,
        "mode": settings.telegram_mode,
        "botUsername": settings.telegram_bot_username,
        "ownerPaired": settings.telegram_owner_chat_id > 0,
        "projectId": settings.telegram_project_id,
        "sessionId": settings.telegram_session_id,
        "baseUrl": settings.telegram_base_url,
    });
    string_to_jstring(&mut env, &out.to_string())
}

/// Apply one Telegram settings change and persist it.
fn save_telegram_setting(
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
            state::diag_log(&format!("telegram: {what} saved"));
            JNI_TRUE
        }
        Some(None) => {
            state::diag_log(&format!(
                "telegram: {what} refused, the value is not one this setting accepts"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!(
                "telegram: {what} save failed, the settings could not be written"
            ));
            JNI_FALSE
        }
    }
}

/// `nativeTelegramSaveSettingsJson(String json)`: save the
/// non secret Telegram settings from one document:
/// {enabled, runtimeEnabled, mode, baseUrl, botUsername,
/// ownerChatId, projectId, sessionId}. A document carrying
/// a token field is refused whole: the token never enters
/// the settings file.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramSaveSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &doc_json);
    let doc: Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => return JNI_FALSE,
    };
    if doc.get("token").is_some() || doc.get("botToken").is_some() {
        state::diag_log("telegram: settings save refused, a token field was present");
        return JNI_FALSE;
    }
    let str_field = |name: &str| doc.get(name).and_then(Value::as_str).map(str::to_string);
    let bool_field = |name: &str| doc.get(name).and_then(Value::as_bool);
    let mode = str_field("mode");
    if let Some(mode) = &mode {
        if mode != "ACT" && mode != "PLAN" {
            state::diag_log("telegram: settings save refused, the mode is not ACT or PLAN");
            return JNI_FALSE;
        }
    }
    let enabled = bool_field("enabled");
    let runtime_enabled = bool_field("runtimeEnabled");
    let base_url = str_field("baseUrl");
    let bot_username = str_field("botUsername");
    let owner_chat_id = doc.get("ownerChatId").and_then(Value::as_i64);
    let project_id = str_field("projectId");
    let session_id = str_field("sessionId");
    save_telegram_setting("settings", move |settings| {
        if let Some(v) = enabled {
            settings.telegram_enabled = v;
        }
        if let Some(v) = runtime_enabled {
            settings.telegram_runtime_enabled = v;
        }
        if let Some(v) = mode {
            settings.telegram_mode = v;
        }
        if let Some(v) = base_url {
            if v.is_empty() {
                return false;
            }
            settings.telegram_base_url = v;
        }
        if let Some(v) = bot_username {
            settings.telegram_bot_username = v;
        }
        if let Some(v) = owner_chat_id {
            settings.telegram_owner_chat_id = v;
        }
        if let Some(v) = project_id {
            settings.telegram_project_id = v;
        }
        if let Some(v) = session_id {
            settings.telegram_session_id = v;
        }
        true
    })
}

/// `nativeTelegramValidateJson(String token, String
/// baseUrl)`: validate a token against the named door:
/// the format check, then getMe. The answer carries the
/// bot id and username or the plain problem word. The
/// token itself never appears in the answer or the log.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramValidateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
    base_url: JString<'local>,
) -> JString<'local> {
    let token_value = jstring_to_string(&mut env, &token);
    let base = jstring_to_string(&mut env, &base_url);
    let config = telegram_config();
    let base = if base.is_empty() {
        config.base_url.clone()
    } else {
        base
    };
    let out = match HttpBotClient::new(&token_value, &base, config.poll_timeout_seconds) {
        Err(error) => {
            state::diag_log(&pa_telegram::diag::refused_note(
                "the token shape was refused",
            ));
            json!({ "ok": false, "problem": error.problem.word() })
        }
        Ok(client) => match client.get_me() {
            Ok(bot) => json!({
                "ok": true,
                "botId": bot.id,
                "botUsername": bot.username,
            }),
            Err(error) => json!({
                "ok": false,
                "problem": error.problem.word(),
                "hint": error.problem.hint(),
            }),
        },
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeTelegramPairScanJson(String token, String
/// baseUrl, String code, long offset)`: one pairing scan:
/// pull updates at the offset and look for the pairing
/// code from a private account that owns its chat. The
/// answer carries the candidate's user id and name (the
/// owner's own values, for the owner's confirm tap) and
/// the next offset, never the token or the code.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramPairScanJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
    base_url: JString<'local>,
    code: JString<'local>,
    offset: jni::sys::jlong,
) -> JString<'local> {
    let token_value = jstring_to_string(&mut env, &token);
    let base = jstring_to_string(&mut env, &base_url);
    let code_value = jstring_to_string(&mut env, &code);
    let config = telegram_config();
    let base = if base.is_empty() {
        config.base_url.clone()
    } else {
        base
    };
    let fail = |problem: &str| json!({ "ok": false, "problem": problem }).to_string();
    let client = match HttpBotClient::new(&token_value, &base, config.poll_timeout_seconds) {
        Ok(client) => client,
        Err(error) => return string_to_jstring(&mut env, &fail(error.problem.word())),
    };
    let updates = match client.get_updates(offset) {
        Ok(updates) => updates,
        Err(error) => return string_to_jstring(&mut env, &fail(error.problem.word())),
    };
    let next_offset = updates
        .iter()
        .map(|u| u.id + 1)
        .max()
        .unwrap_or(offset)
        .max(offset);
    let challenge = pa_telegram::Pairing {
        code: code_value,
        bot_id: bot_id_of(&token_value),
        expires_at: i64::MAX,
        token: String::new(),
    };
    let found = pa_telegram::setup::find_pairing_candidate(&updates, &challenge, offset);
    let out = match found {
        Some(account) => json!({
            "ok": true,
            "found": true,
            "userId": account.user_id,
            "name": account.name,
            "nextOffset": next_offset,
        }),
        None => json!({
            "ok": true,
            "found": false,
            "nextOffset": next_offset,
        }),
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeTelegramStepJson(String token)`: one gateway
/// step against the named base URL in settings, with the
/// token handed in from KeyVault. Poll, process, deliver.
/// The answer counts what happened and lists the prompts
/// now queued for the agent path (id and text, for the
/// shell's own run system on this device only).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramStepJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let token_value = jstring_to_string(&mut env, &token);
    string_to_jstring(&mut env, &step(&token_value))
}

fn step(token_value: &str) -> String {
    let config = telegram_config();
    if !config.master_enabled {
        return json!({ "ok": false, "reason": "Telegram is off in settings." }).to_string();
    }
    if config.owner_chat_id <= 0 {
        return json!({ "ok": false, "reason": "Pair your Telegram account first." }).to_string();
    }
    let Some(path) = gateway_path() else {
        return json!({ "ok": false, "reason": "The app is not set up yet." }).to_string();
    };
    let client =
        match HttpBotClient::new(token_value, &config.base_url, config.poll_timeout_seconds) {
            Ok(client) => client,
            Err(error) => {
                return json!({ "ok": false, "problem": error.problem.word() }).to_string();
            }
        };
    let mut store = FileStore::open(&path);
    if store.load_error.is_some() {
        return json!({ "ok": false, "reason": "Telegram's saved requests could not be read." })
            .to_string();
    }
    let saved_offset = store.record().offset;
    pa_telegram::store::bind(
        &mut store,
        bot_id_of(token_value),
        config.owner_chat_id,
        saved_offset,
    );
    let now = now_ms();
    let outcome =
        match pa_telegram::poll_once(&client, &mut store, config.owner_chat_id, &config, now) {
            Ok(outcome) => outcome,
            Err(error) => {
                state::diag_log(&pa_telegram::diag::refused_note(error.problem.word()));
                return json!({
                    "ok": false,
                    "problem": error.problem.word(),
                    "hint": error.problem.hint(),
                })
                .to_string();
            }
        };
    state::diag_log(&pa_telegram::diag::poll_note(
        outcome.stored,
        outcome.refused,
    ));
    let record = store.record();
    let bridge = StepBridge {
        mode: config.mode.clone(),
        owner_paired: config.owner_chat_id > 0,
        total_requests: record.requests.len(),
    };
    let mut commands = 0usize;
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > config.queue_max as usize + 16 {
            break;
        }
        match pa_telegram::process_next(&mut store, &bridge, &config, now) {
            ProcessOutcome::Idle => break,
            ProcessOutcome::Command(word) => {
                commands += 1;
                state::diag_log(&pa_telegram::diag::command_note(&word));
            }
            ProcessOutcome::Queued(id) => {
                state::diag_log(&pa_telegram::diag::queued_note(id));
            }
            ProcessOutcome::Callback(_) | ProcessOutcome::CallbackRefused => {
                commands += 1;
            }
            ProcessOutcome::Pause(_) => {
                break;
            }
        }
    }
    let mut delivered_count = 0usize;
    while pa_telegram::deliver_next(&client, &mut store, config.owner_chat_id, &config, now) {
        delivered_count += 1;
        if delivered_count > config.queue_max as usize + 16 {
            break;
        }
    }
    if delivered_count > 0 {
        state::diag_log(&pa_telegram::diag::delivered_note());
    }
    let record = store.record();
    let queued: Vec<Value> = record
        .requests
        .iter()
        .filter(|r| r.status == pa_telegram::RequestStatus::Queued)
        .map(|r| json!({ "id": r.id, "text": r.text }))
        .collect();
    json!({
        "ok": true,
        "ingested": outcome.stored,
        "refused": outcome.refused,
        "commands": commands,
        "delivered": delivered_count,
        "queued": queued,
        "offset": record.offset,
        "requests": record.requests.len(),
    })
    .to_string()
}

/// `nativeTelegramCompleteJson(String json)`: the agent
/// path's answer for one queued request:
/// {requestId, text} completes it, {requestId, error}
/// fails it. The reply is chunked and enqueued for the
/// next step's delivery pass.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramCompleteJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &doc_json);
    let doc: Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => return JNI_FALSE,
    };
    let Some(id) = doc.get("requestId").and_then(Value::as_i64) else {
        return JNI_FALSE;
    };
    let Some(path) = gateway_path() else {
        return JNI_FALSE;
    };
    let config = telegram_config();
    let mut store = FileStore::open(&path);
    if store.load_error.is_some() {
        return JNI_FALSE;
    }
    let now = now_ms();
    if let Some(error) = doc.get("error").and_then(Value::as_str) {
        fail_request(&mut store, id, error, &config, now);
    } else if let Some(answer) = doc.get("text").and_then(Value::as_str) {
        complete_request(&mut store, id, answer, &config, now);
    } else {
        return JNI_FALSE;
    }
    state::diag_log(&format!(
        "telegram: request {id} answered from the agent path"
    ));
    JNI_TRUE
}

/// `nativeTelegramRequestsJson()`: the gateway store rows
/// for the Telegram screen: id, status word, and a short
/// text preview per request, plus delivery counts. This
/// is the owner's own screen on the owner's own phone.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeTelegramRequestsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let Some(path) = gateway_path() else {
        return string_to_jstring(&mut env, "{\"requests\":[]}");
    };
    let store = FileStore::open(&path);
    let record = store.record();
    let rows: Vec<Value> = record
        .requests
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "status": format!("{:?}", r.status),
                "preview": r.text.chars().take(80).collect::<String>(),
            })
        })
        .collect();
    let out = json!({
        "requests": rows,
        "deliveries": record.deliveries.len(),
        "offset": record.offset,
    });
    string_to_jstring(&mut env, &out.to_string())
}
