//! The memory `Core` JNI exports (Phase 9): the native
//! memory methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::perception_jni`: gather the arguments, call
//! pa-memory (module 14-memory, which owns the behavior),
//! and hand the result back. The logic that lives here is
//! only what this crate owns by design: the store slot in
//! `crate::state`, the base64 key decode at open, the
//! settings switches read and saved through pa-config,
//! the recall block shape the plain chat seam consumes,
//! and the per-run memory tool registry `agent_jni`
//! installs beside the other family registries.
//!
//! Memory text handling, stated once for the whole file:
//! memory text appears only in the return value of
//! `nativeMemoryListJson` (which renders the owner's own
//! memory screen) and in the memory_list tool outcome
//! (whose job is to let the model read the owner's saved
//! facts). No diagnostic line, pulse, or log built here
//! ever carries memory text: diagnostics carry memory ids
//! and counts only.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_memory::Store;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

// ----------------------------------------------------------------
// Small helpers
// ----------------------------------------------------------------

/// The current unix time in seconds, or 0 when the clock
/// cannot be read.
fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The organisation caps from settings (NG24), as the
/// plain values pa-memory takes.
fn org_caps(settings: &pa_config::Settings) -> pa_memory::OrgCaps {
    pa_memory::OrgCaps {
        folder_name_max_chars: settings.memory_folder_name_max_chars as usize,
        folder_max_count: settings.memory_folder_max_count as usize,
        keywords_max_count: settings.memory_keywords_max_count as usize,
        keyword_max_chars: settings.memory_keyword_max_chars as usize,
    }
}

/// One memory's organisation as JSON for the shell: the
/// six NG24 fields, with the folder label the original's
/// surfaces show (the custom folder, or the category in
/// lowercase).
fn org_json(m: &pa_memory::Memory) -> serde_json::Value {
    serde_json::json!({
        "category": m.org.category,
        "folder": m.org.folder,
        "folder_label": pa_memory::folder_label(&m.org.category, m.org.folder.as_deref()),
        "pinned": m.org.pinned,
        "enabled": m.org.enabled,
        "keywords": m.org.keywords,
        "trigger_only": m.org.trigger_only,
    })
}

/// Apply the present fields of a shell or tool JSON
/// object onto an organisation value. Unknown or wrongly
/// typed fields are ignored; validation happens in the
/// store, which refuses in plain words.
fn apply_org_json(org: &mut pa_memory::Organisation, value: &serde_json::Value) {
    if let Some(v) = value.get("category").and_then(|v| v.as_str()) {
        org.category = v.to_owned();
    }
    if let Some(v) = value.get("folder").and_then(|v| v.as_str()) {
        org.folder = if v.is_empty() {
            None
        } else {
            Some(v.to_owned())
        };
    }
    if let Some(v) = value.get("pinned").and_then(|v| v.as_bool()) {
        org.pinned = v;
    }
    if let Some(v) = value.get("enabled").and_then(|v| v.as_bool()) {
        org.enabled = v;
    }
    if let Some(v) = value.get("keywords").and_then(|v| v.as_str()) {
        org.keywords = v.to_owned();
    }
    if let Some(v) = value.get("trigger_only").and_then(|v| v.as_bool()) {
        org.trigger_only = v;
    }
}

/// The rough token estimate used across the app for a
/// plain text block: one token per four characters.
fn estimate_tokens(text: &str) -> u64 {
    (text.chars().count() / 4) as u64
}

/// Format a unix timestamp as a YYYY-MM-DD date in UTC.
/// The civil-from-days conversion is the standard
/// algorithm (Howard Hinnant's), worked in plain
/// arithmetic so no date crate is needed for one format.
fn date_word(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}")
}

/// Decode a standard base64 string (with or without
/// padding) into bytes. `None` on any character outside
/// the alphabet or a malformed tail. Written locally:
/// no base64 helper exists elsewhere in this crate.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value_of(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a') as u32 + 26),
            b'0'..=b'9' => Some((byte - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let cleaned: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(cleaned.len() * 3 / 4 + 3);
    let mut at = 0usize;
    while at + 4 <= cleaned.len() {
        let chunk = &cleaned[at..at + 4];
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, byte) in chunk.iter().enumerate() {
            if *byte == b'=' {
                pad += 1;
                vals[i] = 0;
            } else {
                if pad > 0 {
                    return None;
                }
                vals[i] = value_of(*byte)?;
            }
        }
        if pad > 2 {
            return None;
        }
        let triple = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push((triple >> 16) as u8);
        if pad < 2 {
            out.push((triple >> 8) as u8);
        }
        if pad < 1 {
            out.push(triple as u8);
        }
        at += 4;
    }
    let rem = &cleaned[at..];
    if !rem.is_empty() {
        if rem.len() < 2 {
            return None;
        }
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, byte) in rem.iter().enumerate() {
            if *byte == b'=' {
                pad += 1;
            } else {
                vals[i] = value_of(*byte)?;
            }
        }
        let triple = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push((triple >> 16) as u8);
        if rem.len() == 3 && pad < 1 {
            out.push((triple >> 8) as u8);
        }
    }
    Some(out)
}

/// The section access (NG25) the live settings describe:
/// the master switch, the two section switches, and the
/// two cross-recall switches, in the shape core/14-memory
/// consumes.
fn section_access(settings: &pa_config::Settings) -> pa_memory::SectionAccess {
    pa_memory::SectionAccess {
        memory_enabled: settings.memory_enabled,
        chat_enabled: settings.memory_chat_enabled,
        code_enabled: settings.memory_code_enabled,
        chat_recall_code: settings.memory_chat_recall_code_enabled,
        code_recall_chat: settings.memory_code_recall_chat_enabled,
    }
}

/// The display label for one section, from settings.
fn section_label(settings: &pa_config::Settings, section: pa_memory::MemorySection) -> &str {
    match section {
        pa_memory::MemorySection::Chat => &settings.memory_section_chat_label,
        pa_memory::MemorySection::Code => &settings.memory_section_code_label,
        pa_memory::MemorySection::Shared => &settings.memory_section_shared_label,
    }
}

/// The NG27 hygiene settings as plain values for the
/// memory crate, read from the live settings: every
/// threshold is a named setting in core/01-config, never
/// a literal at a call site.
fn hygiene_settings() -> pa_memory::HygieneSettings {
    let settings = state::settings_or_default();
    pa_memory::HygieneSettings {
        enabled: settings.memory_hygiene_enabled,
        near_overlap_percent: settings.memory_near_duplicate_overlap_percent,
        near_min_shared_words: settings.memory_near_duplicate_min_shared_words,
        near_size_ratio_percent: settings.memory_near_duplicate_size_ratio_percent,
        decay_half_life_days: settings.memory_decay_half_life_days,
        max_enabled: settings.memory_max_enabled,
    }
}

/// Run `f` against the open memory store. `None` when the
/// store is not open, so every caller answers honestly
/// instead of panicking.
fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> Option<R> {
    let mut guard = state::MEMORY.lock();
    let store = guard.as_mut()?;
    Some(f(store))
}

/// Normalize a caller-supplied project name into its
/// stored scope value (KG31), honoring the named settings:
/// the scope switch off, or a blank name, both land in the
/// shared pool. Diag lines built from this value carry the
/// scope word only, never the project name, which is the
/// owner's own naming.
fn scoped_project(settings: &pa_config::Settings, raw: &str) -> String {
    if !settings.memory_project_scope_enabled {
        return String::new();
    }
    pa_memory::scope::normalize_project(raw, settings.memory_project_name_max_chars as usize)
}

/// The exports JSON array shape shared by the forget
/// preview, the forget report, and the export answer.
fn exports_json(exports: &[pa_memory::ExportInfo]) -> serde_json::Value {
    serde_json::Value::Array(
        exports
            .iter()
            .map(|info| {
                serde_json::json!({
                    "id": info.id,
                    "created_unix": info.created_unix,
                    "memory_count": info.memory_count,
                })
            })
            .collect(),
    )
}

/// The plain error JSON every string export answers with
/// when the store is not open.
fn not_open_json() -> String {
    serde_json::json!({
        "ok": false,
        "error": "The memory store is not open.",
    })
    .to_string()
}

// ----------------------------------------------------------------
// Store open and close
// ----------------------------------------------------------------

/// `nativeMemoryOpen(String keyBase64)`: decode the store
/// key (32 bytes, base64) the shell holds in its key
/// vault, open the store at files_dir/memory/memory.db
/// (creating the folder), and hold it in the state slot.
/// False with a plain diag line when the key does not
/// decode to 32 bytes or the store refuses to open; the
/// key itself never reaches a diag line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryOpen<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    key_base64: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &key_base64);
    let Some(bytes) = base64_decode(&text) else {
        state::diag_log("memory: store open refused, the key did not decode");
        return JNI_FALSE;
    };
    let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice()) else {
        state::diag_log("memory: store open refused, the key is not 32 bytes");
        return JNI_FALSE;
    };
    let Some(files_dir) = state::with_state(|s| s.files_dir.clone()) else {
        state::diag_log("memory: store open refused, setup has not run");
        return JNI_FALSE;
    };
    let dir = files_dir.join("memory");
    if std::fs::create_dir_all(&dir).is_err() {
        state::diag_log("memory: store open refused, the memory folder could not be made");
        return JNI_FALSE;
    }
    match Store::open(&dir.join("memory.db"), &key) {
        Ok(store) => match store.list() {
            Ok(memories) => {
                let count = memories.len();
                *state::MEMORY.lock() = Some(store);
                state::diag_log(&format!("memory: store opened, {count} memories held"));
                JNI_TRUE
            }
            Err(_) => {
                state::diag_log(
                    "memory: store open failed, the store could not be read with this key",
                );
                JNI_FALSE
            }
        },
        Err(_) => {
            state::diag_log("memory: store open failed, the store refused to open");
            JNI_FALSE
        }
    }
}

/// `nativeMemoryClose()`: drop the open store, if any.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryClose(
    _env: JNIEnv,
    _class: JClass,
) {
    *state::MEMORY.lock() = None;
    state::diag_log("memory: store closed");
}

// ----------------------------------------------------------------
// The memory screen seam
// ----------------------------------------------------------------

/// `nativeMemoryListJson()`: every memory plus the two
/// memory switches, as one JSON object for the memory
/// screen. Memory text appears in this return value only:
/// it renders the owner's own screen and is never written
/// to diag or pulses. When the store is not open the
/// answer is the honest ok:false shape, still carrying
/// the switch states so the screen can render its header.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryListJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = match with_store(|store| store.list()) {
        Some(Ok(memories)) => {
            let rows: Vec<serde_json::Value> = memories
                .iter()
                .map(|m| {
                    let mut row = serde_json::json!({
                        "id": m.id,
                        "kind": m.kind,
                        "text": m.text,
                        "source_chat": m.source_chat,
                        "source_kind": m.source_kind,
                        "speaker_pro_id": m.speaker_pro_id,
                        "created_unix": m.created_unix,
                        "updated_unix": m.updated_unix,
                        "last_used_unix": m.last_used_unix,
                        "use_count": m.use_count,
                        "section": m.section,
                        "agent_id": m.agent_id,
                        "project": m.project,
                        "scope_label": pa_memory::scope::scope_label(
                            &m.project,
                            &settings.memory_scope_shared_label,
                            &settings.memory_scope_project_label,
                        ),
                    });
                    if let (Some(obj), serde_json::Value::Object(org)) =
                        (row.as_object_mut(), org_json(m))
                    {
                        for (k, v) in org {
                            obj.insert(k, v);
                        }
                    }
                    row
                })
                .collect();
            let folders = with_store(|store| store.folders())
                .and_then(|r| r.ok())
                .unwrap_or_default();
            let projects = with_store(|store| store.projects())
                .and_then(|r| r.ok())
                .unwrap_or_default();
            serde_json::json!({
                "ok": true,
                "memories": rows,
                "projects": projects,
                "scope_shared_label": settings.memory_scope_shared_label,
                "scope_project_label": settings.memory_scope_project_label,
                "folders": folders,
                "categories": pa_memory::CATEGORIES,
                "memory_enabled": settings.memory_enabled,
                "personalization_enabled": settings.personalization_enabled,
                "sections": ["CHAT", "CODE", "SHARED"],
                "section_labels": {
                    "CHAT": settings.memory_section_chat_label,
                    "CODE": settings.memory_section_code_label,
                    "SHARED": settings.memory_section_shared_label,
                },
            })
            .to_string()
        }
        _ => serde_json::json!({
            "ok": false,
            "error": "The memory store is not open, or it could not be read.",
            "memories": [],
            "projects": [],
            "memory_enabled": settings.memory_enabled,
            "personalization_enabled": settings.personalization_enabled,
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryAddCrew(String text, String sourceChat,
/// String speakerProId)`: save one memory from a crew
/// exchange (Phase 22 Step 4), recording the speaking
/// Pro's id and the crew thread (as `sourceChat`) so the
/// crew memory rule can scope later recall. The new id,
/// or -1 when the store is not open or the save fails.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryAddCrew<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    source_chat: JString<'local>,
    speaker_pro_id: JString<'local>,
) -> jlong {
    let text = jstring_to_string(&mut env, &text);
    let source_chat = jstring_to_string(&mut env, &source_chat);
    let speaker = jstring_to_string(&mut env, &speaker_pro_id);
    let now = now_unix();
    match with_store(|store| {
        store.add_with_speaker("fact", &text, &source_chat, "crew_exchange", &speaker, now)
    }) {
        Some(Ok(id)) => {
            state::diag_log(&format!(
                "memory: crew memory #{id} saved for speaker {speaker}"
            ));
            id as jlong
        }
        Some(Err(_)) => {
            state::diag_log("memory: crew add failed, the store could not save it");
            -1
        }
        None => {
            state::diag_log("memory: crew add refused, the store is not open");
            -1
        }
    }
}

/// `nativeMemoryAdd(String text, String sourceChat)`: save
/// one memory typed on the memory screen (source kind
/// "owner_form"). The new id, or -1 when the store is not
/// open or the save fails.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryAdd<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    source_chat: JString<'local>,
) -> jlong {
    let text = jstring_to_string(&mut env, &text);
    let source_chat = jstring_to_string(&mut env, &source_chat);
    let now = now_unix();
    match with_store(|store| {
        store.write_checked(
            "fact",
            &text,
            &source_chat,
            "owner_form",
            None,
            None,
            false,
            &hygiene_settings(),
            now,
        )
    }) {
        Some(Ok(outcome)) => {
            state::diag_log(&format!(
                "memory_hygiene_write: memory #{} saved from the memory screen, {} decayed",
                outcome.memory.id, outcome.decayed
            ));
            outcome.memory.id as jlong
        }
        Some(Err(e)) => {
            state::diag_log(&format!("memory_hygiene_refused: screen add refused: {e}"));
            -1
        }
        None => {
            state::diag_log("memory: add refused, the store is not open");
            -1
        }
    }
}

/// `nativeMemoryAddSectioned(String text, String
/// sourceChat, String section, String agentId)`: save one
/// memory in a named section (NG25), optionally as one
/// Pro's private memory when `agentId` is non-empty. An
/// unknown section word lands in SHARED, the original's
/// fromStored rule. The new id, or -1 when the store is
/// not open, the save fails, or the agent id is refused.
/// Diag lines carry the section and owner presence only,
/// never the text or the id value.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryAddSectioned<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    source_chat: JString<'local>,
    section: JString<'local>,
    agent_id: JString<'local>,
) -> jlong {
    let text = jstring_to_string(&mut env, &text);
    let source_chat = jstring_to_string(&mut env, &source_chat);
    let section = jstring_to_string(&mut env, &section);
    let agent_id = jstring_to_string(&mut env, &agent_id);
    let settings = state::settings_or_default();
    let section = pa_memory::MemorySection::from_stored(Some(&section));
    let agent =
        match pa_memory::checked_agent_id(Some(&agent_id), settings.memory_agent_id_max_chars) {
            Ok(agent) => agent,
            Err(e) => {
                state::diag_log(&format!(
                    "memory: {} refused, {e}",
                    pa_memory::EVENT_SECTION_SAVE
                ));
                return -1;
            }
        };
    let now = now_unix();
    let private = agent.is_some();
    match with_store(|store| {
        store.add_sectioned(
            "fact",
            &text,
            &source_chat,
            "owner_form",
            now,
            section,
            agent.as_deref(),
        )
    }) {
        Some(Ok(id)) => {
            state::diag_log(&format!(
                "memory: {} memory #{id} saved in section {} (private: {private})",
                pa_memory::EVENT_SECTION_SAVE,
                section.wire()
            ));
            if private {
                state::diag_log(&format!(
                    "memory: {} memory #{id} is private to one Pro",
                    pa_memory::EVENT_PRIVATE_SAVE
                ));
            }
            id as jlong
        }
        Some(Err(_)) => {
            state::diag_log("memory: sectioned add failed, the store could not save it");
            -1
        }
        None => {
            state::diag_log("memory: sectioned add refused, the store is not open");
            -1
        }
    }
}

/// `nativeMemorySetSection(long id, String section,
/// String agentId)`: move one memory to a section and set
/// or clear its owner (NG25). An empty agent id clears the
/// owner back to the shared pool. False when the store is
/// not open, the id is not there, or the agent id is
/// refused.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemorySetSection<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
    section: JString<'local>,
    agent_id: JString<'local>,
) -> jboolean {
    let section = jstring_to_string(&mut env, &section);
    let agent_id = jstring_to_string(&mut env, &agent_id);
    let settings = state::settings_or_default();
    let section = pa_memory::MemorySection::from_stored(Some(&section));
    let agent =
        match pa_memory::checked_agent_id(Some(&agent_id), settings.memory_agent_id_max_chars) {
            Ok(agent) => agent,
            Err(_) => {
                state::diag_log(&format!(
                    "memory: move of #{id} refused, the agent id was not accepted"
                ));
                return JNI_FALSE;
            }
        };
    let now = now_unix();
    match with_store(|store| store.set_section(id as u64, section, agent.as_deref(), now)) {
        Some(Ok(true)) => {
            state::diag_log(&format!(
                "memory: memory #{id} moved to section {} (private: {})",
                section.wire(),
                agent.is_some()
            ));
            JNI_TRUE
        }
        Some(Ok(false)) => {
            state::diag_log(&format!("memory: move refused, no memory #{id}"));
            JNI_FALSE
        }
        Some(Err(_)) => {
            state::diag_log(&format!("memory: move of #{id} failed in the store"));
            JNI_FALSE
        }
        None => {
            state::diag_log("memory: move refused, the store is not open");
            JNI_FALSE
        }
    }
}

/// `nativeMemoryAddChecked(String text, String
/// sourceChat, String section, String agentId)`: the
/// hygiene-checked add for the memory screen, as JSON:
/// {"ok","action","id"} on success (action is saved or
/// unchanged; an exact duplicate is unchanged, never an
/// error) and {"ok":false,"error"} with the plain refusal
/// wording on a hygiene refusal, so the screen can show
/// the owner why in a plain box. Memory text never rides
/// the error beyond the wording the store hands back,
/// which carries ids only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryAddChecked<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    source_chat: JString<'local>,
    section: JString<'local>,
    agent_id: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let source_chat = jstring_to_string(&mut env, &source_chat);
    let section = jstring_to_string(&mut env, &section);
    let agent_id = jstring_to_string(&mut env, &agent_id);
    let settings = state::settings_or_default();
    let section = pa_memory::MemorySection::from_stored(Some(&section));
    let agent =
        match pa_memory::checked_agent_id(Some(&agent_id), settings.memory_agent_id_max_chars) {
            Ok(agent) => agent,
            Err(e) => {
                state::diag_log(&format!(
                    "memory_hygiene_refused: screen add refused, the agent id was not accepted"
                ));
                let json = serde_json::json!({ "ok": false, "error": e.to_string() }).to_string();
                return string_to_jstring(&mut env, &json);
            }
        };
    let now = now_unix();
    let json = match with_store(|store| {
        store.write_checked_saving(
            "fact",
            &text,
            &source_chat,
            "owner_form",
            None,
            None,
            false,
            &hygiene_settings(),
            now,
            &|store, kind, text, source_chat, source_kind, when| {
                store.add_sectioned(
                    kind,
                    text,
                    source_chat,
                    source_kind,
                    when,
                    section,
                    agent.as_deref(),
                )
            },
        )
    }) {
        Some(Ok(outcome)) => {
            let action = match outcome.action {
                pa_memory::WriteAction::Saved => "saved",
                pa_memory::WriteAction::Updated => "updated",
                pa_memory::WriteAction::Unchanged => "unchanged",
            };
            state::diag_log(&format!(
                "memory_hygiene_write: memory #{} from the memory screen, action {action}, {} decayed",
                outcome.memory.id, outcome.decayed
            ));
            serde_json::json!({
                "ok": true,
                "action": action,
                "id": outcome.memory.id,
                "decayed": outcome.decayed,
            })
            .to_string()
        }
        Some(Err(e)) => {
            state::diag_log(&format!("memory_hygiene_refused: screen add refused: {e}"));
            serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
        }
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryUpdateChecked(long id, String text,
/// String previousText)`: the hygiene-checked edit for
/// the memory screen, as JSON like the checked add. The
/// previous text is the text the screen rendered when
/// the owner opened the edit, so an edit that lands
/// after the memory changed elsewhere is refused as
/// stale with the original's wording instead of
/// overwriting the newer text.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryUpdateChecked<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
    text: JString<'local>,
    previous_text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let previous_text = jstring_to_string(&mut env, &previous_text);
    let now = now_unix();
    let json = match with_store(|store| {
        store.write_checked(
            "fact",
            &text,
            "",
            "owner_form",
            Some(id as u64),
            Some(&previous_text),
            false,
            &hygiene_settings(),
            now,
        )
    }) {
        Some(Ok(outcome)) => {
            let action = match outcome.action {
                pa_memory::WriteAction::Saved => "saved",
                pa_memory::WriteAction::Updated => "updated",
                pa_memory::WriteAction::Unchanged => "unchanged",
            };
            state::diag_log(&format!(
                "memory_hygiene_write: memory #{} edited from the memory screen, action {action}, {} decayed",
                outcome.memory.id, outcome.decayed
            ));
            serde_json::json!({
                "ok": true,
                "action": action,
                "id": outcome.memory.id,
                "decayed": outcome.decayed,
            })
            .to_string()
        }
        Some(Err(e)) => {
            state::diag_log(&format!("memory_hygiene_refused: screen edit refused: {e}"));
            serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
        }
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryAddScoped(String text, String sourceChat,
/// String project)`: save one memory under a project scope
/// (KG31). A blank project, or the scope switch off, saves
/// to the shared pool. The new id, or -1 on failure. The
/// diag line names the scope kind only, never the project
/// name or the memory text.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryAddScoped<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    source_chat: JString<'local>,
    project: JString<'local>,
) -> jlong {
    let text = jstring_to_string(&mut env, &text);
    let source_chat = jstring_to_string(&mut env, &source_chat);
    let project = jstring_to_string(&mut env, &project);
    let settings = state::settings_or_default();
    let project = scoped_project(&settings, &project);
    let now = now_unix();
    match with_store(|store| {
        store.add_scoped("fact", &text, &source_chat, "owner_form", &project, now)
    }) {
        Some(Ok(id)) => {
            state::diag_log(&format!(
                "memory.project_scoped: memory #{id} saved under {} scope",
                if project.is_empty() {
                    "shared"
                } else {
                    "project"
                }
            ));
            id as jlong
        }
        Some(Err(_)) => {
            state::diag_log("memory.project_scoped: add failed, the store could not save it");
            -1
        }
        None => {
            state::diag_log("memory.project_scoped: add refused, the store is not open");
            -1
        }
    }
}

/// `nativeMemoryListProjectJson(String project)`: the
/// memory list JSON (same shape as `nativeMemoryListJson`)
/// filtered to exactly one scope (KG31): a project name
/// lists that project, an empty string lists the shared
/// pool only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryListProjectJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    project: JString<'local>,
) -> JString<'local> {
    let project = jstring_to_string(&mut env, &project);
    let settings = state::settings_or_default();
    let project = scoped_project(&settings, &project);
    let json = match with_store(|store| store.list_for_project(&project)) {
        Some(Ok(memories)) => {
            let rows: Vec<serde_json::Value> = memories
                .iter()
                .map(|m| {
                    serde_json::json!({
                        "id": m.id,
                        "kind": m.kind,
                        "text": m.text,
                        "source_chat": m.source_chat,
                        "source_kind": m.source_kind,
                        "project": m.project,
                        "scope_label": pa_memory::scope::scope_label(
                            &m.project,
                            &settings.memory_scope_shared_label,
                            &settings.memory_scope_project_label,
                        ),
                        "created_unix": m.created_unix,
                        "updated_unix": m.updated_unix,
                    })
                })
                .collect();
            state::diag_log(&format!(
                "memory.project_filter: {} memories listed under {} scope",
                rows.len(),
                if project.is_empty() {
                    "shared"
                } else {
                    "project"
                }
            ));
            serde_json::json!({
                "ok": true,
                "memories": rows,
                "memory_enabled": settings.memory_enabled,
                "personalization_enabled": settings.personalization_enabled,
            })
            .to_string()
        }
        _ => serde_json::json!({
            "ok": false,
            "error": "The memory store is not open, or it could not be read.",
            "memories": [],
            "memory_enabled": settings.memory_enabled,
            "personalization_enabled": settings.personalization_enabled,
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemorySetProject(long id, String project)`: move
/// one memory to a scope (KG31); a blank project moves it
/// back to the shared pool. False when the store is not
/// open or no memory carries that id.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemorySetProject<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
    project: JString<'local>,
) -> jboolean {
    let project = jstring_to_string(&mut env, &project);
    let settings = state::settings_or_default();
    let project = scoped_project(&settings, &project);
    let now = now_unix();
    match with_store(|store| store.set_project(id as u64, &project, now)) {
        Some(Ok(true)) => {
            state::diag_log(&format!(
                "memory.project_scoped: memory #{id} moved to {} scope",
                if project.is_empty() {
                    "shared"
                } else {
                    "project"
                }
            ));
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}

/// `nativeMemoryUpdate(long id, String text)`: replace one
/// memory's text. False when the store is not open or no
/// memory carries that id.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryUpdate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
    text: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &text);
    let now = now_unix();
    match with_store(|store| store.update_text(id as u64, &text, now)) {
        Some(Ok(true)) => {
            state::diag_log(&format!("memory: memory #{id} edited"));
            JNI_TRUE
        }
        Some(Ok(false)) => {
            state::diag_log(&format!("memory: edit refused, no memory #{id}"));
            JNI_FALSE
        }
        Some(Err(_)) => {
            state::diag_log(&format!("memory: edit of #{id} failed in the store"));
            JNI_FALSE
        }
        None => {
            state::diag_log("memory: edit refused, the store is not open");
            JNI_FALSE
        }
    }
}

/// `nativeMemoryForgetPreview(long id)`: the exports that
/// name this memory, as {"exports":[...]} for the forget
/// confirmation. The store closed shape carries an empty
/// exports array plus ok:false.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryForgetPreview<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
) -> JString<'local> {
    let json = match with_store(|store| store.exports_naming(id as u64)) {
        Some(Ok(exports)) => serde_json::json!({ "exports": exports_json(&exports) }).to_string(),
        _ => serde_json::json!({
            "ok": false,
            "error": "The memory store is not open.",
            "exports": [],
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryForget(long id)`: forget one memory
/// everywhere the store holds it, and answer the report
/// as JSON: the forgotten flag, the scrub counts for
/// checkpoints, scratchpad, and todos, and the exports
/// that still name it. The diag line carries counts only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryForget<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
) -> JString<'local> {
    let json = match with_store(|store| store.forget(id as u64)) {
        Some(Ok(report)) => {
            state::diag_log(&format!(
                "memory: forget of #{id} done, forgotten {}, {} checkpoints scrubbed, {} scratchpad notes scrubbed, {} todo lists scrubbed, {} exports still name it",
                report.forgotten,
                report.checkpoints_scrubbed,
                report.scratchpad_scrubbed,
                report.todos_scrubbed,
                report.exports.len()
            ));
            serde_json::json!({
                "forgotten": report.forgotten,
                "checkpoints_scrubbed": report.checkpoints_scrubbed,
                "scratchpad_scrubbed": report.scratchpad_scrubbed,
                "todos_scrubbed": report.todos_scrubbed,
                "exports": exports_json(&report.exports),
            })
            .to_string()
        }
        Some(Err(_)) => serde_json::json!({
            "ok": false,
            "error": "The forget could not be done in the store.",
        })
        .to_string(),
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryClear()`: remove every memory and answer
/// how many were removed, or -1 when the store is not
/// open.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryClear(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    match with_store(|store| store.clear()) {
        Some(Ok(count)) => {
            state::diag_log(&format!("memory: all memories cleared, {count} removed"));
            count as jlong
        }
        Some(Err(_)) => {
            state::diag_log("memory: clear failed in the store");
            -1
        }
        None => {
            state::diag_log("memory: clear refused, the store is not open");
            -1
        }
    }
}

/// `nativeMemoryExport(String path, String password)`:
/// write the encrypted export to the given path under a
/// password the owner sets, with the KDF iteration count
/// from settings. The answer names the export id, its
/// creation time, and its memory count, or the plain
/// error shape. The password never reaches a diag line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryExport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
    password: JString<'local>,
) -> JString<'local> {
    let path = jstring_to_string(&mut env, &path);
    let password = jstring_to_string(&mut env, &password);
    let settings = state::settings_or_default();
    let now = now_unix();
    let json = match with_store(|store| {
        store.export_to_file(
            Path::new(&path),
            &password,
            settings.memory_export_kdf_iterations,
            now,
        )
    }) {
        Some(Ok(info)) => {
            state::diag_log(&format!(
                "memory: export {} written with {} memories",
                info.id, info.memory_count
            ));
            serde_json::json!({
                "ok": true,
                "id": info.id,
                "created_unix": info.created_unix,
                "memory_count": info.memory_count,
            })
            .to_string()
        }
        Some(Err(_)) => serde_json::json!({
            "ok": false,
            "error": "The export could not be written to the place you picked.",
        })
        .to_string(),
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryImport(String path, String password)`:
/// read an encrypted export from the given path and add
/// its memories, skipping ones already held. The answer
/// names how many were added and how many were skipped
/// as duplicates, or the plain error shape.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryImport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
    password: JString<'local>,
) -> JString<'local> {
    let path = jstring_to_string(&mut env, &path);
    let password = jstring_to_string(&mut env, &password);
    let now = now_unix();
    let json = match with_store(|store| store.import_from_file(Path::new(&path), &password, now)) {
        Some(Ok(report)) => {
            state::diag_log(&format!(
                "memory: import done, {} added, {} duplicates skipped",
                report.added, report.skipped_duplicates
            ));
            serde_json::json!({
                "ok": true,
                "added": report.added,
                "skipped_duplicates": report.skipped_duplicates,
            })
            .to_string()
        }
        Some(Err(_)) => serde_json::json!({
            "ok": false,
            "error": "The import could not be read. The password may be wrong, or the file is not a memory export.",
        })
        .to_string(),
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

// ----------------------------------------------------------------
// Organisation for the memory screen (NG24)
// ----------------------------------------------------------------

/// `nativeMemoryOrganise(long id, String orgJson)`: set
/// one memory's organisation. The answer is {"ok":true}
/// or {"ok":false,"error":...} in the store's plain
/// words. The diag line carries the id only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryOrganise<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: jlong,
    org_json_text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &org_json_text);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let settings = state::settings_or_default();
    let caps = org_caps(&settings);
    let now = now_unix();
    let json = match with_store(|store| {
        let Some(current) = store.get(id as u64)? else {
            return Ok(None);
        };
        let mut org = current.org.clone();
        apply_org_json(&mut org, &value);
        store.set_organisation(id as u64, org, caps, now).map(Some)
    }) {
        Some(Ok(Some(true))) => {
            state::diag_log(&format!(
                "memory: memory #{id} organised from the memory screen"
            ));
            serde_json::json!({ "ok": true }).to_string()
        }
        Some(Ok(_)) => serde_json::json!({
            "ok": false, "error": "That memory is not there anymore."
        })
        .to_string(),
        Some(Err(e)) => {
            state::diag_log(&format!("memory: organise of #{id} refused: {e}"));
            serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
        }
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &json)
}

// Consolidation digests and the memory graph (NG26)
// ----------------------------------------------------------------

/// The consolidation caps read from the live settings,
/// handed to pa-memory as plain values (the crate reads
/// no settings itself).
fn consolidation_caps(settings: &pa_config::Settings) -> pa_memory::ConsolidationCaps {
    pa_memory::ConsolidationCaps {
        min_cluster: settings.memory_consolidation_min_cluster,
        max_digest_chars: settings.memory_consolidation_max_digest_chars,
        fact_heading: settings.memory_digest_fact_heading.clone(),
        experience_heading: settings.memory_digest_experience_heading.clone(),
        graph_max_links_per_node: settings.memory_graph_max_links_per_node,
        graph_min_strength: settings.memory_graph_min_strength,
        graph_common_word_fraction: settings.memory_graph_common_word_fraction,
        graph_common_word_floor: settings.memory_graph_common_word_floor,
    }
}

/// The graph JSON shape the memory surface renders:
/// hubs with sizes, nodes with their memory ids and hub
/// indexes, and links between node indexes with
/// strengths. Ids and counts only in the diag line; the
/// graph carries no memory text.
fn graph_json(store: &Store, caps: &pa_memory::ConsolidationCaps) -> Result<String, ()> {
    let memories = store.list().map_err(|_| ())?;
    let graph = pa_memory::build_graph(&memories, caps);
    let hubs: Vec<serde_json::Value> = graph
        .hubs
        .iter()
        .map(|h| serde_json::json!({ "key": h.key, "size": h.size }))
        .collect();
    let nodes: Vec<serde_json::Value> = graph
        .nodes
        .iter()
        .map(|n| serde_json::json!({ "memory_id": n.memory_id, "hub": n.hub }))
        .collect();
    let links: Vec<serde_json::Value> = graph
        .links
        .iter()
        .map(|l| {
            serde_json::json!({
                "a": l.a, "b": l.b,
                "strength": (l.strength * 1000.0).round() / 1000.0,
                "why": l.why.wire_word(),
            })
        })
        .collect();
    state::diag_log(&format!(
        "memory: graph built, {} hubs, {} nodes, {} links",
        graph.hubs.len(),
        graph.nodes.len(),
        graph.links.len()
    ));
    Ok(serde_json::json!({
        "ok": true,
        "hubs": hubs,
        "nodes": nodes,
        "links": links,
    })
    .to_string())
}

/// `nativeMemoryGraphJson()`: the folder-hub memory
/// graph view data (NG26) for the memory surface, as
/// {"ok", "hubs", "nodes", "links"} JSON.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryGraphJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let caps = consolidation_caps(&settings);
    let json = match with_store(|store| graph_json(store, &caps)) {
        Some(Ok(json)) => json,
        Some(Err(())) => serde_json::json!({
            "ok": false,
            "error": "The memory graph could not be built from the store.",
            "hubs": [], "nodes": [], "links": [],
        })
        .to_string(),
        None => serde_json::json!({
            "ok": false,
            "error": "The memory store is not open.",
            "hubs": [], "nodes": [], "links": [],
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryFolders(String actionJson)`: the folder
/// actions (list, create, rename, delete, move) for the
/// memory screen. Answers JSON with ok, plus folders for
/// list, name for create and rename, moved for delete and
/// move, or the plain error.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryFolders<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    action_json_text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &action_json_text);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let settings = state::settings_or_default();
    let caps = org_caps(&settings);
    let now = now_unix();
    let action = value.get("action").and_then(|v| v.as_str()).unwrap_or("");
    let name = value.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let result: String = match with_store(|store| match action {
        "list" => store
            .folders()
            .map(|folders| serde_json::json!({ "ok": true, "folders": folders })),
        "create" => store
            .create_folder(name, caps, now)
            .map(|name| serde_json::json!({ "ok": true, "name": name })),
        "rename" => {
            let to = value.get("to").and_then(|v| v.as_str()).unwrap_or("");
            store
                .rename_folder(name, to, caps, now)
                .map(|name| serde_json::json!({ "ok": true, "name": name }))
        }
        "delete" => {
            let move_to =
                if value.get("move_category").is_some() || value.get("move_folder").is_some() {
                    let mut org = pa_memory::Organisation::default();
                    if let Some(v) = value.get("move_category").and_then(|v| v.as_str()) {
                        org.category = v.to_owned();
                    }
                    if let Some(v) = value.get("move_folder").and_then(|v| v.as_str()) {
                        org.folder = if v.is_empty() {
                            None
                        } else {
                            Some(v.to_owned())
                        };
                    }
                    Some(org.checked(caps)?)
                } else {
                    None
                };
            store
                .delete_folder(name, move_to.as_ref(), caps, now)
                .map(|moved| serde_json::json!({ "ok": true, "moved": moved }))
        }
        "move" => {
            let ids: Vec<u64> = value
                .get("ids")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
                .unwrap_or_default();
            let category = value
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or("FACT");
            let folder = value.get("folder").and_then(|v| v.as_str());
            store
                .move_memories(&ids, category, folder, caps, now)
                .map(|moved| serde_json::json!({ "ok": true, "moved": moved }))
        }
        _ => Ok(serde_json::json!({
            "ok": false, "error": "That folder action is not one this app knows."
        })),
    }) {
        Some(Ok(v)) => v.to_string(),
        Some(Err(e)) => {
            state::diag_log(&format!("memory: folder action {action} refused: {e}"));
            serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
        }
        None => not_open_json(),
    };
    string_to_jstring(&mut env, &result)
}

/// `nativeMemoryConsolidationJson()`: the consolidation
/// surface data (NG26): whether a pass is due under the
/// named period, the plans ready for review (original
/// ids, built digest text, fingerprint), and the live
/// digests with their original ids. Digest and original
/// texts ride in this answer only because it renders
/// the owner's own review screen; diag lines carry ids
/// and counts only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryConsolidationJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let caps = consolidation_caps(&settings);
    let now = now_unix();
    let json = if !settings.memory_consolidation_enabled {
        serde_json::json!({
            "ok": true, "enabled": false, "due": false, "plans": [], "digests": [],
        })
        .to_string()
    } else {
        match with_store(|store| {
            let plans = store.consolidation_plans(&caps)?;
            let digests = store.digests()?;
            Ok::<_, pa_memory::MemoryError>((plans, digests))
        }) {
            Some(Ok((plans, digests))) => {
                let due = pa_memory::consolidation_due(
                    settings.memory_last_consolidation_unix,
                    now,
                    settings.memory_consolidation_period_hours,
                    !plans.is_empty(),
                );
                state::diag_log(&format!(
                    "memory: consolidation surface read, {} plans, {} digests, due {due}",
                    plans.len(),
                    digests.len()
                ));
                let plan_rows: Vec<serde_json::Value> = plans
                    .iter()
                    .map(|p| {
                        serde_json::json!({
                            "original_ids": p.original_ids,
                            "text": p.text,
                            "fingerprint": p.fingerprint,
                        })
                    })
                    .collect();
                let digest_rows: Vec<serde_json::Value> = digests
                    .iter()
                    .map(|d| {
                        serde_json::json!({
                            "id": d.summary.id,
                            "text": d.summary.text,
                            "kind": d.summary.kind,
                            "created_unix": d.summary.created_unix,
                            "original_ids": d.originals.iter().map(|m| m.id).collect::<Vec<u64>>(),
                        })
                    })
                    .collect();
                serde_json::json!({
                    "ok": true, "enabled": true, "due": due,
                    "plans": plan_rows, "digests": digest_rows,
                })
                .to_string()
            }
            Some(Err(_)) => serde_json::json!({
                "ok": false,
                "error": "The consolidation data could not be read from the store.",
                "plans": [], "digests": [],
            })
            .to_string(),
            None => not_open_json(),
        }
    };
    string_to_jstring(&mut env, &json)
}

/// Save the last-consolidation stamp into the live
/// settings and persist it, the same save path the
/// memory switches use. True when the settings were
/// written.
fn save_last_consolidation(now: i64) -> bool {
    let saved = state::with_state(|state| {
        state.settings.memory_last_consolidation_unix = now;
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    matches!(saved, Some(true))
}

/// `nativeMemoryConsolidate(String idsCsv, String
/// fingerprint, String text)`: approve one reviewed
/// consolidation plan from the memory screen. The
/// answer is {"ok":true, "id": summary_id} or the
/// plain refusal shape; a stale review refuses with
/// the plan-changed line and folds nothing. On success
/// the last-consolidation stamp is saved for the due
/// check.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryConsolidate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    ids_csv: JString<'local>,
    fingerprint: JString<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let ids_csv = jstring_to_string(&mut env, &ids_csv);
    let fingerprint = jstring_to_string(&mut env, &fingerprint);
    let text = jstring_to_string(&mut env, &text);
    let settings = state::settings_or_default();
    let json = if !settings.memory_consolidation_enabled {
        serde_json::json!({
            "ok": false,
            "error": "Consolidation is switched off in settings.",
        })
        .to_string()
    } else {
        let ids: Vec<u64> = ids_csv
            .split(',')
            .filter_map(|part| part.trim().parse::<u64>().ok())
            .collect();
        let plan = pa_memory::ConsolidationPlan {
            original_ids: ids,
            text: String::new(),
            fingerprint,
        };
        let caps = consolidation_caps(&settings);
        let now = now_unix();
        match with_store(|store| store.consolidate(&plan, &text, &caps, now)) {
            Some(Ok(summary)) => {
                let stamped = save_last_consolidation(now);
                state::diag_log(&format!(
                    "memory: consolidation approved, digest #{} folded {} originals, stamp saved {stamped}",
                    summary.id,
                    plan.original_ids.len()
                ));
                serde_json::json!({ "ok": true, "id": summary.id }).to_string()
            }
            Some(Err(e)) => {
                state::diag_log("memory: consolidation refused by the store");
                serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
            }
            None => not_open_json(),
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryRestoreOriginals(long summaryId)`:
/// restore one digest's originals from the memory
/// screen. The answer names how many came back and
/// whether the digest row was removed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryRestoreOriginals<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    summary_id: jlong,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let caps = consolidation_caps(&settings);
    let json = if !settings.memory_consolidation_enabled {
        serde_json::json!({
            "ok": false,
            "error": "Consolidation is switched off in settings.",
        })
        .to_string()
    } else {
        match with_store(|store| store.restore_originals(summary_id as u64, &caps)) {
            Some(Ok(report)) => {
                state::diag_log(&format!(
                    "memory: digest #{summary_id} restored, {} originals back, digest removed {}",
                    report.restored, report.digest_deleted
                ));
                serde_json::json!({
                    "ok": true,
                    "restored": report.restored,
                    "digest_deleted": report.digest_deleted,
                })
                .to_string()
            }
            Some(Err(e)) => {
                state::diag_log("memory: restore refused by the store");
                serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
            }
            None => not_open_json(),
        }
    };
    string_to_jstring(&mut env, &json)
}

// ----------------------------------------------------------------
// Recall for the plain chat seam
// ----------------------------------------------------------------

/// Build the recall answer shared by the plain chat seam
/// export below and (in shape) the agent begin prep in
/// `crate::agent_jni`: the block text, its token estimate,
/// and the memory ids it carries, honoring both switches.
/// The disabled shape answers when memory is off, the
/// store is closed, or the brain class has no caps row
/// even after the local fallback; the off shape answers
/// with the off notice when personalization is off. No
/// memory text reaches a diag line here either.
pub(crate) fn recall_block_json(thread_id: &str, query: &str, brain_class: &str) -> String {
    recall_block_json_inner(thread_id, query, brain_class, None, Some(""))
}

/// The recall block for a request running in the project
/// context `context_project` (KG31): the shared pool plus
/// that project's memories, never another project's. The
/// empty string is no project context (shared pool only).
/// Hygiene (NG27) still applies inside the visible set.
pub(crate) fn recall_block_json_project(
    thread_id: &str,
    query: &str,
    brain_class: &str,
    context_project: &str,
) -> String {
    recall_block_json_inner(thread_id, query, brain_class, None, Some(context_project))
}

/// The scoped recall answer (NG25): like
/// [`recall_block_json`], but the selection runs inside
/// one viewer's section and owner scope, so a Code viewer
/// never receives CHAT-only memories and no viewer ever
/// receives another Pro's private memories. The diag line
/// carries the section, owner presence, ids, and counts
/// only.
pub(crate) fn recall_block_json_scoped(
    thread_id: &str,
    query: &str,
    brain_class: &str,
    scope: &pa_memory::RecallScope,
) -> String {
    recall_block_json_inner(thread_id, query, brain_class, Some(scope), Some(""))
}

fn recall_block_json_inner(
    thread_id: &str,
    query: &str,
    brain_class: &str,
    scope: Option<&pa_memory::RecallScope>,
    project: Option<&str>,
) -> String {
    let settings = state::settings_or_default();
    let project_owned;
    let project = match project {
        Some(raw) => {
            project_owned = scoped_project(&settings, raw);
            Some(project_owned.as_str())
        }
        None => None,
    };
    if !settings.memory_enabled {
        state::diag_log(&format!(
            "memory: recall skipped for thread {thread_id}, memory is switched off"
        ));
        return serde_json::json!({
            "block": "", "tokens": 0, "ids": [], "off": false, "disabled": true,
        })
        .to_string();
    }
    if !settings.personalization_enabled {
        let notice = settings.memory_off_notice.clone();
        let tokens = estimate_tokens(&notice);
        state::diag_log(&format!(
            "memory: recall for thread {thread_id} is the off notice, personalization is off"
        ));
        return serde_json::json!({
            "block": notice, "tokens": tokens, "ids": [], "off": true,
        })
        .to_string();
    }
    let caps = settings
        .context_caps_for(brain_class)
        .or_else(|| settings.context_caps_for("local"));
    let Some(caps) = caps else {
        state::diag_log(&format!(
            "memory: recall skipped for thread {thread_id}, no context caps for its brain class"
        ));
        return serde_json::json!({
            "block": "", "tokens": 0, "ids": [], "off": false, "disabled": true,
        })
        .to_string();
    };
    match with_store(|store| match (scope, project) {
        (Some(scope), Some(proj)) => pa_memory::select_recall_scoped_project_hygiene(
            store,
            query,
            &settings.memory_recall_heading,
            caps.memory_recall,
            settings.memory_recall_max_items,
            scope,
            proj,
            &hygiene_settings(),
            now_unix(),
        ),
        (Some(scope), None) => pa_memory::select_recall_scoped_hygiene(
            store,
            query,
            &settings.memory_recall_heading,
            caps.memory_recall,
            settings.memory_recall_max_items,
            scope,
            &hygiene_settings(),
            now_unix(),
        ),
        (None, Some(proj)) => pa_memory::select_recall_project_hygiene(
            store,
            query,
            &settings.memory_recall_heading,
            caps.memory_recall,
            settings.memory_recall_max_items,
            proj,
            &hygiene_settings(),
            now_unix(),
        ),
        (None, None) => pa_memory::select_recall_hygiene(
            store,
            query,
            &settings.memory_recall_heading,
            caps.memory_recall,
            settings.memory_recall_max_items,
            &hygiene_settings(),
            now_unix(),
        ),
    }) {
        Some(Ok(recall)) => {
            let ids: Vec<u64> = recall.memories.iter().map(|m| m.id).collect();
            let id_list = ids
                .iter()
                .map(u64::to_string)
                .collect::<Vec<String>>()
                .join(",");
            state::diag_log(&format!(
                "memory: recall loaded {} memories (ids {id_list}) for thread {thread_id}, {} tokens under a {} cap",
                ids.len(),
                recall.token_estimate,
                caps.memory_recall
            ));
            if let Some(proj) = project {
                if !proj.is_empty() {
                    state::diag_log(&format!(
                        "memory.project_scoped: recall for thread {thread_id} ran in project scope, {} memories",
                        ids.len()
                    ));
                }
            }
            if let Some(scope) = scope {
                state::diag_log(&format!(
                    "memory: {} for thread {thread_id}, section {} (private owner present: {}), {} memories",
                    pa_memory::EVENT_SECTION_RECALL,
                    scope.section.wire(),
                    scope.agent_id.is_some(),
                    ids.len()
                ));
            }
            serde_json::json!({
                "block": recall.block_text,
                "tokens": recall.token_estimate,
                "ids": ids,
                "off": false,
            })
            .to_string()
        }
        Some(Err(_)) => {
            state::diag_log(&format!(
                "memory: recall failed for thread {thread_id}, the store could not be read"
            ));
            serde_json::json!({
                "block": "", "tokens": 0, "ids": [], "off": false, "disabled": true,
            })
            .to_string()
        }
        None => {
            state::diag_log(&format!(
                "memory: recall skipped for thread {thread_id}, the store is not open"
            ));
            serde_json::json!({
                "block": "", "tokens": 0, "ids": [], "off": false, "disabled": true,
            })
            .to_string()
        }
    }
}

/// `nativeMemoryRecallBlock(String threadId, String query,
/// String brainClass)`: the recall block for one plain
/// chat turn, as {"block","tokens","ids","off"} JSON (see
/// `recall_block_json` for the switch shapes).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryRecallBlock<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
    query: JString<'local>,
    brain_class: JString<'local>,
) -> JString<'local> {
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let query = jstring_to_string(&mut env, &query);
    let brain_class = jstring_to_string(&mut env, &brain_class);
    let json = recall_block_json(&thread_id, &query, &brain_class);
    string_to_jstring(&mut env, &json)
}

/// `nativeMemoryRecallScopedJson(String section, String
/// agentId, String query, String brainClass)`: the recall
/// block one scoped viewer would receive (NG25), in the
/// same JSON shape as `nativeMemoryRecallBlock`, plus the
/// viewer's section word and the section label from
/// settings. The memory screen's recall preview rides
/// this; a mode or Pro scoped chat seam can ride it the
/// same way. An empty agent id is the owner-level view:
/// the shared pool only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryRecallScopedJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    section: JString<'local>,
    agent_id: JString<'local>,
    query: JString<'local>,
    brain_class: JString<'local>,
) -> JString<'local> {
    let section = jstring_to_string(&mut env, &section);
    let agent_id = jstring_to_string(&mut env, &agent_id);
    let query = jstring_to_string(&mut env, &query);
    let brain_class = jstring_to_string(&mut env, &brain_class);
    let settings = state::settings_or_default();
    let section = pa_memory::MemorySection::from_stored(Some(&section));
    let agent = pa_memory::checked_agent_id(Some(&agent_id), settings.memory_agent_id_max_chars)
        .unwrap_or(None);
    let scope = pa_memory::RecallScope {
        section,
        agent_id: agent,
        access: section_access(&settings),
    };
    let label = section_label(&settings, section).to_owned();
    let inner = recall_block_json_scoped("memory-screen", &query, &brain_class, &scope);
    let mut value: serde_json::Value =
        serde_json::from_str(&inner).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(obj) = value.as_object_mut() {
        obj.insert("section".to_owned(), serde_json::json!(section.wire()));
        obj.insert("section_label".to_owned(), serde_json::json!(label));
    }
    string_to_jstring(&mut env, &value.to_string())
}

/// `nativeMemoryRecallBlockScoped(String threadId, String
/// query, String brainClass, String project)`: the recall
/// block for one turn running in a project context (KG31).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryRecallBlockScoped<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
    query: JString<'local>,
    brain_class: JString<'local>,
    project: JString<'local>,
) -> JString<'local> {
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let query = jstring_to_string(&mut env, &query);
    let brain_class = jstring_to_string(&mut env, &brain_class);
    let project = jstring_to_string(&mut env, &project);
    let json = recall_block_json_project(&thread_id, &query, &brain_class, &project);
    string_to_jstring(&mut env, &json)
}

// ----------------------------------------------------------------
// Checkpoints for the resume seam
// ----------------------------------------------------------------

/// `nativeMemoryCheckpointJson(String threadId)`: the
/// stored checkpoint payload for one thread, or "" when
/// none is held or the store is not open.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryCheckpointJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
) -> JString<'local> {
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let payload = with_store(|store| store.load_checkpoint(&thread_id))
        .and_then(|result| result.ok())
        .flatten()
        .map(|checkpoint| checkpoint.payload_json)
        .unwrap_or_default();
    string_to_jstring(&mut env, &payload)
}

/// `nativeMemoryDiscardCheckpoint(String threadId)`: drop
/// one thread's stored checkpoint, if any.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemoryDiscardCheckpoint<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
) {
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let _ = with_store(|store| store.clear_checkpoint(&thread_id));
    state::diag_log(&format!(
        "memory: checkpoint for thread {thread_id} discarded"
    ));
}

// ----------------------------------------------------------------
// The two switches
// ----------------------------------------------------------------

/// Save one memory switch through the same settings save
/// path the multimodal switch uses: set the field on the
/// live settings in place and write files_dir/settings.json.
/// True when the settings were written.
fn save_memory_switch(personalization: bool, flag: bool) -> bool {
    let saved = state::with_state(|state| {
        if personalization {
            state.settings.personalization_enabled = flag;
        } else {
            state.settings.memory_enabled = flag;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log(if personalization {
                "memory: personalization_enabled saved"
            } else {
                "memory: memory_enabled saved"
            });
            true
        }
        _ => {
            state::diag_log("memory: switch save failed, the settings could not be written");
            false
        }
    }
}

/// `nativeMemorySetPersonalization(boolean on)`: set the
/// personalization switch and persist the settings; true
/// when the settings were written.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemorySetPersonalization(
    _env: JNIEnv,
    _class: JClass,
    on: jboolean,
) -> jboolean {
    if save_memory_switch(true, on == JNI_TRUE) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeMemorySetEnabled(boolean on)`: set the memory
/// module switch and persist the settings; true when the
/// settings were written.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMemorySetEnabled(
    _env: JNIEnv,
    _class: JClass,
    on: jboolean,
) -> jboolean {
    if save_memory_switch(false, on == JNI_TRUE) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

// ----------------------------------------------------------------
// The per-run memory tool registry
// ----------------------------------------------------------------

/// The agent loop class for one class word from the
/// memory crate's tool table. Copied from
/// `crate::perception_jni` (the house pattern for this
/// tiny mapper): an unknown word falls back to the safest
/// class, read only.
fn class_from_word(word: &str) -> ToolClass {
    match word {
        "network_read" => ToolClass::NetworkRead,
        "draft_intent" => ToolClass::DraftIntent,
        "phone_read" => ToolClass::PhoneRead,
        "world_acting" => ToolClass::WorldActing,
        "sensitive" => ToolClass::Sensitive,
        _ => ToolClass::ReadOnly,
    }
}

/// The memory registry installed on an agent run that
/// asked for this family: the remember, forget,
/// memory_list, scratchpad, and todo tools the memory
/// crate owns, run over the state memory slot, stamped
/// with the run's thread id and begin time. Every other
/// name falls through to the empty registry's answer.
pub(crate) struct MemoryRegistry {
    /// The run's thread id: the source chat for memories
    /// the run saves, and the key for its scratchpad and
    /// todo state.
    pub(crate) thread_id: String,
    /// The run's begin time, stamped on what it saves.
    pub(crate) now_unix: i64,
    /// The run's memory section (NG25), from the begin's
    /// optional "memory_section": the default section for
    /// memories the run saves and the viewer section for
    /// its memory_list. Absent begin values keep the
    /// SHARED default, the flat pool behavior.
    pub(crate) section: pa_memory::MemorySection,
    /// The run's Pro id (NG25), from the begin's optional
    /// "memory_agent_id": the default owner for memories
    /// the run saves privately, and the viewer whose
    /// private memories its memory_list may read.
    pub(crate) agent_id: Option<String>,
}

impl MemoryRegistry {
    /// The honest error outcome every memory tool answers
    /// with while its door is closed: the store is not
    /// open, or memory is switched off in settings.
    fn closed_reason(&self) -> Option<String> {
        let settings = state::settings_or_default();
        if !settings.memory_enabled {
            return Some(
                "Memory is switched off in settings, so this call could not run.".to_owned(),
            );
        }
        if state::MEMORY.lock().is_none() {
            return Some("The memory store is not open, so this call could not run.".to_owned());
        }
        None
    }

    fn remember(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(text) = arguments.get("text").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The remember call carried no text to save.");
        };
        let kind = arguments
            .get("kind")
            .and_then(|v| v.as_str())
            .unwrap_or("fact");
        let source_kind = arguments
            .get("derived_from")
            .and_then(|v| v.as_str())
            .unwrap_or("derived");
        // Section and owner (NG25): the call may name them;
        // otherwise the run's own section and Pro apply. An
        // explicit empty agent_id saves to the shared pool.
        let section = arguments
            .get("section")
            .and_then(|v| v.as_str())
            .map(|word| pa_memory::MemorySection::from_stored(Some(word)))
            .unwrap_or(self.section);
        let settings = state::settings_or_default();
        let agent_raw = arguments
            .get("agent_id")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .or_else(|| self.agent_id.clone());
        let agent = match pa_memory::checked_agent_id(
            agent_raw.as_deref(),
            settings.memory_agent_id_max_chars,
        ) {
            Ok(agent) => agent,
            Err(e) => return ToolOutcome::error(e.to_string()),
        };
        let project = scoped_project(
            &settings,
            arguments
                .get("project")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        );
        let explicit_pool = arguments.get("agent_id").and_then(|v| v.as_str()) == Some("");
        let agent = if explicit_pool { None } else { agent };
        let thread_id = self.thread_id.clone();
        let now = self.now_unix;
        let caps = org_caps(&settings);
        let mut org = pa_memory::Organisation::default();
        apply_org_json(&mut org, arguments);
        let memory_id = arguments.get("memory_id").and_then(|v| v.as_u64());
        let previous_text = arguments
            .get("previous_text")
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let allow_similar = arguments
            .get("allow_similar")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let outcome = with_store(|store| {
            store.write_checked_saving(
                kind,
                text,
                &thread_id,
                source_kind,
                memory_id,
                previous_text.as_deref(),
                allow_similar,
                &hygiene_settings(),
                now,
                &|store, kind, text, source_chat, source_kind, when| {
                    let id = store.add_full(
                        kind,
                        text,
                        source_chat,
                        source_kind,
                        org.clone(),
                        caps,
                        section,
                        agent.as_deref(),
                        when,
                    )?;
                    if !project.is_empty() {
                        store.set_project(id, &project, when)?;
                    }
                    Ok(id)
                },
            )
        });
        match outcome {
            Some(Ok(outcome)) => {
                let id = outcome.memory.id;
                state::diag_log(&format!(
                    "memory: memory #{id} saved by a run for thread {thread_id} in section {} (private: {})",
                    section.wire(),
                    agent.is_some()
                ));
                state::diag_log(&format!(
                    "memory_hygiene_write: memory #{id} written by a run for thread {thread_id}, {} decayed",
                    outcome.decayed
                ));
                if outcome.decayed > 0 {
                    state::diag_log(&format!(
                        "memory_hygiene_decay: {} memories disabled by the decay trim",
                        outcome.decayed
                    ));
                }
                match outcome.action {
                    pa_memory::WriteAction::Saved => {
                        ToolOutcome::ok(format!("Memory saved.\n[memory_id:{id}]"))
                    }
                    pa_memory::WriteAction::Updated => {
                        ToolOutcome::ok(format!("Memory updated.\n[memory_id:{id}]"))
                    }
                    pa_memory::WriteAction::Unchanged => ToolOutcome::ok(format!(
                        "Already saved; no duplicate was created.\n[memory_id:{id}]"
                    )),
                }
            }
            Some(Err(e)) => {
                state::diag_log(&format!(
                    "memory_hygiene_refused: run write refused for thread {thread_id}: {e}"
                ));
                ToolOutcome::error(e.to_string())
            }
            None => ToolOutcome::error("The memory store is not open, so nothing was saved."),
        }
    }

    fn organise(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(id) = arguments.get("memory_id").and_then(|v| v.as_u64()) else {
            return ToolOutcome::error("The memory_organise call carried no memory_id.");
        };
        let settings = state::settings_or_default();
        let caps = org_caps(&settings);
        let now = self.now_unix;
        match with_store(|store| {
            let Some(current) = store.get(id)? else {
                return Ok(None);
            };
            let mut org = current.org.clone();
            apply_org_json(&mut org, arguments);
            store.set_organisation(id, org, caps, now).map(Some)
        }) {
            Some(Ok(Some(true))) => {
                state::diag_log(&format!("memory: memory #{id} organised by a run"));
                ToolOutcome::ok(format!("Memory #{id} organised."))
            }
            Some(Ok(_)) => ToolOutcome::error(format!("There is no memory #{id} to organise.")),
            Some(Err(e)) => ToolOutcome::error(match e {
                pa_memory::MemoryError::BadOrganisation(why) => why,
                _ => "The memory store could not organise that memory.".to_owned(),
            }),
            None => ToolOutcome::error("The memory store is not open, so nothing was organised."),
        }
    }

    fn forget(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(id) = arguments.get("memory_id").and_then(|v| v.as_u64()) else {
            return ToolOutcome::error("The forget call carried no memory_id to forget.");
        };
        match with_store(|store| store.forget(id)) {
            Some(Ok(report)) => {
                if !report.forgotten {
                    return ToolOutcome::error(format!("There is no memory #{id} to forget."));
                }
                state::diag_log(&format!(
                    "memory: memory #{id} forgotten by a run, {} checkpoints scrubbed, {} scratchpad notes scrubbed, {} todo lists scrubbed, {} exports still name it",
                    report.checkpoints_scrubbed,
                    report.scratchpad_scrubbed,
                    report.todos_scrubbed,
                    report.exports.len()
                ));
                let mut text = format!(
                    "Forgot memory #{id}. It was also removed from {} saved checkpoints and {} scratchpad notes.",
                    report.checkpoints_scrubbed, report.scratchpad_scrubbed
                );
                if !report.exports.is_empty() {
                    let dates: Vec<String> = report
                        .exports
                        .iter()
                        .map(|info| date_word(info.created_unix))
                        .collect();
                    let joined = if dates.len() == 1 {
                        dates[0].clone()
                    } else {
                        let (last, rest) = dates.split_last().expect("non-empty dates");
                        format!("{} (and {})", rest.join(", "), last)
                    };
                    text.push_str(&format!(
                        " Exports made on {joined} still contain it; this app cannot reach into files you already exported."
                    ));
                }
                ToolOutcome::ok(text)
            }
            Some(Err(_)) => ToolOutcome::error("The memory store could not forget that memory."),
            None => ToolOutcome::error("The memory store is not open, so nothing was forgotten."),
        }
    }

    fn memory_list(&self, arguments: &serde_json::Value) -> ToolOutcome {
        // The list is the run's scoped view (NG25): the
        // run's section reach and its own Pro's private
        // memories. Other sections and other Pros' private
        // memories are not listed.
        let settings = state::settings_or_default();
        let scope = pa_memory::RecallScope {
            section: self.section,
            agent_id: self.agent_id.clone(),
            access: section_access(&settings),
        };
        let project_filter = arguments
            .get("project")
            .and_then(|v| v.as_str())
            .map(|raw| scoped_project(&settings, raw));
        match with_store(|store| store.list()) {
            Some(Ok(memories)) => {
                let visible: Vec<&pa_memory::Memory> = memories
                    .iter()
                    .filter(|m| scope.visible(m))
                    .filter(|m| match &project_filter {
                        Some(project) => &m.project == project,
                        None => true,
                    })
                    .collect();
                if visible.is_empty() {
                    return ToolOutcome::ok("No memories are saved.");
                }
                let lines: Vec<String> = visible
                    .iter()
                    .map(|m| {
                        let mut marks = String::new();
                        if m.org.pinned {
                            marks.push_str(", pinned");
                        }
                        if !m.org.enabled {
                            marks.push_str(", disabled");
                        }
                        if m.org.trigger_only {
                            marks.push_str(", only when triggered");
                        }
                        if !m.org.keywords.is_empty() {
                            marks.push_str(&format!(", triggers: {}", m.org.keywords));
                        }
                        if let Some(owner) = &m.agent_id {
                            marks.push_str(&format!(", private to {owner}"));
                        }
                        format!(
                            "#{} ({}, {}, {}, {}, {}{}) {}",
                            m.id,
                            m.kind,
                            pa_memory::scope::scope_label(
                                &m.project,
                                &settings.memory_scope_shared_label,
                                &settings.memory_scope_project_label,
                            ),
                            pa_memory::folder_label(&m.org.category, m.org.folder.as_deref()),
                            m.section,
                            date_word(m.created_unix),
                            marks,
                            m.text
                        )
                    })
                    .collect();
                ToolOutcome::ok(lines.join("\n"))
            }
            Some(Err(_)) => ToolOutcome::error("The memory store could not read the memory list."),
            None => ToolOutcome::error("The memory store is not open, so no list can be read."),
        }
    }

    fn memory_graph(&self) -> ToolOutcome {
        let settings = state::settings_or_default();
        let caps = consolidation_caps(&settings);
        match with_store(|store| {
            let memories = store.list()?;
            Ok::<_, pa_memory::MemoryError>(pa_memory::build_graph(&memories, &caps))
        }) {
            Some(Ok(graph)) => {
                let mut lines: Vec<String> = graph
                    .hubs
                    .iter()
                    .map(|h| format!("Hub {}: {} memories", h.key, h.size))
                    .collect();
                for link in &graph.links {
                    let a = graph.nodes[link.a].memory_id;
                    let b = graph.nodes[link.b].memory_id;
                    lines.push(format!(
                        "Memories #{a} and #{b} are linked ({}, strength {:.2}).",
                        link.why.wire_word(),
                        link.strength
                    ));
                }
                if lines.is_empty() {
                    lines.push("No memories are saved, so the graph is empty.".to_string());
                }
                ToolOutcome::ok(lines.join("\n"))
            }
            Some(Err(_)) => ToolOutcome::error("The memory store could not build the graph."),
            None => ToolOutcome::error("The memory store is not open, so no graph can be read."),
        }
    }

    fn consolidation_plans(&self) -> ToolOutcome {
        let settings = state::settings_or_default();
        if !settings.memory_consolidation_enabled {
            return ToolOutcome::error(
                "Consolidation is switched off in settings, so no plans are built.",
            );
        }
        let caps = consolidation_caps(&settings);
        match with_store(|store| store.consolidation_plans(&caps)) {
            Some(Ok(plans)) => {
                if plans.is_empty() {
                    return ToolOutcome::ok(
                        "No consolidation plans are ready. Related memories are grouped \
                         once a cluster reaches the size set in settings.",
                    );
                }
                let blocks: Vec<String> = plans
                    .iter()
                    .map(|p| {
                        let ids = p
                            .original_ids
                            .iter()
                            .map(u64::to_string)
                            .collect::<Vec<String>>()
                            .join(",");
                        format!(
                            "Plan over memories {ids} (fingerprint {}):\n{}",
                            p.fingerprint, p.text
                        )
                    })
                    .collect();
                ToolOutcome::ok(blocks.join("\n\n"))
            }
            Some(Err(_)) => {
                ToolOutcome::error("The memory store could not build consolidation plans.")
            }
            None => ToolOutcome::error("The memory store is not open, so no plans can be read."),
        }
    }

    fn consolidate_memories(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let settings = state::settings_or_default();
        if !settings.memory_consolidation_enabled {
            return ToolOutcome::error("Consolidation is switched off in settings.");
        }
        let Some(ids) = arguments.get("original_ids").and_then(|v| v.as_array()) else {
            return ToolOutcome::error("The consolidate call carried no original_ids array.");
        };
        let original_ids: Vec<u64> = ids.iter().filter_map(|v| v.as_u64()).collect();
        let Some(fingerprint) = arguments.get("fingerprint").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The consolidate call carried no plan fingerprint.");
        };
        let Some(text) = arguments.get("text").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The consolidate call carried no reviewed digest text.");
        };
        let plan = pa_memory::ConsolidationPlan {
            original_ids,
            text: String::new(),
            fingerprint: fingerprint.to_string(),
        };
        let caps = consolidation_caps(&settings);
        let now = self.now_unix;
        match with_store(|store| store.consolidate(&plan, text, &caps, now)) {
            Some(Ok(summary)) => {
                let stamped = save_last_consolidation(now);
                state::diag_log(&format!(
                    "memory: digest #{} folded {} originals by a run for thread {}, stamp saved {stamped}",
                    summary.id,
                    plan.original_ids.len(),
                    self.thread_id
                ));
                ToolOutcome::ok(format!(
                    "Consolidated into digest #{}.\n[memory:{}]",
                    summary.id, summary.id
                ))
            }
            Some(Err(e)) => ToolOutcome::error(e.to_string()),
            None => ToolOutcome::error("The memory store is not open, so nothing was folded."),
        }
    }

    fn restore_originals(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let settings = state::settings_or_default();
        if !settings.memory_consolidation_enabled {
            return ToolOutcome::error("Consolidation is switched off in settings.");
        }
        let Some(id) = arguments.get("summary_id").and_then(|v| v.as_u64()) else {
            return ToolOutcome::error("The restore call carried no summary_id.");
        };
        let caps = consolidation_caps(&settings);
        match with_store(|store| store.restore_originals(id, &caps)) {
            Some(Ok(report)) => {
                state::diag_log(&format!(
                    "memory: digest #{id} restored by a run for thread {}, {} originals back, digest removed {}",
                    self.thread_id, report.restored, report.digest_deleted
                ));
                ToolOutcome::ok(format!(
                    "Restored {} original memories from digest #{id}.",
                    report.restored
                ))
            }
            Some(Err(e)) => ToolOutcome::error(e.to_string()),
            None => ToolOutcome::error("The memory store is not open, so nothing was restored."),
        }
    }

    fn scratchpad_write(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(text) = arguments.get("text").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The scratchpad write carried no text.");
        };
        let append = arguments
            .get("append")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let thread_id = self.thread_id.clone();
        let now = self.now_unix;
        let text = text.to_owned();
        let outcome = with_store(|store| {
            let combined = if append {
                match store.scratchpad_get(&thread_id) {
                    Ok(existing) if !existing.is_empty() => format!("{existing}\n{text}"),
                    _ => text.clone(),
                }
            } else {
                text.clone()
            };
            store.scratchpad_set(&thread_id, &combined, now)
        });
        match outcome {
            Some(Ok(())) => ToolOutcome::ok("Scratchpad updated."),
            Some(Err(_)) => ToolOutcome::error("The memory store could not write the scratchpad."),
            None => ToolOutcome::error("The memory store is not open, so nothing was written."),
        }
    }

    fn scratchpad_read(&self) -> ToolOutcome {
        let thread_id = self.thread_id.clone();
        match with_store(|store| store.scratchpad_get(&thread_id)) {
            Some(Ok(text)) if !text.is_empty() => ToolOutcome::ok(text),
            Some(Ok(_)) => ToolOutcome::ok("The scratchpad is empty."),
            Some(Err(_)) => ToolOutcome::error("The memory store could not read the scratchpad."),
            None => ToolOutcome::error("The memory store is not open, so nothing can be read."),
        }
    }

    fn todo_set(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(items) = arguments.get("items").and_then(|v| v.as_array()) else {
            return ToolOutcome::error("The todo call carried no items array.");
        };
        let parsed: Vec<(String, bool)> = items
            .iter()
            .filter_map(|item| {
                let text = item.get("text").and_then(|v| v.as_str())?;
                let done = item.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
                Some((text.to_owned(), done))
            })
            .collect();
        let count = parsed.len();
        let thread_id = self.thread_id.clone();
        let now = self.now_unix;
        match with_store(|store| store.todos_replace(&thread_id, &parsed, now)) {
            Some(Ok(())) => ToolOutcome::ok(format!("Todo list saved with {count} items.")),
            Some(Err(_)) => ToolOutcome::error("The memory store could not save the todo list."),
            None => ToolOutcome::error("The memory store is not open, so nothing was saved."),
        }
    }

    fn todo_list(&self) -> ToolOutcome {
        let thread_id = self.thread_id.clone();
        match with_store(|store| store.todos_list(&thread_id)) {
            Some(Ok(items)) => {
                if items.is_empty() {
                    return ToolOutcome::ok("The todo list is empty.");
                }
                let lines: Vec<String> = items
                    .iter()
                    .map(|(text, done)| {
                        if *done {
                            format!("- [x] {text}")
                        } else {
                            format!("- [ ] {text}")
                        }
                    })
                    .collect();
                ToolOutcome::ok(lines.join("\n"))
            }
            Some(Err(_)) => ToolOutcome::error("The memory store could not read the todo list."),
            None => ToolOutcome::error("The memory store is not open, so no list can be read."),
        }
    }
}

impl ToolRegistry for MemoryRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_memory::is_memory_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        if let Some(reason) = self.closed_reason() {
            return ToolOutcome::error(reason);
        }
        match name {
            "remember" => self.remember(arguments),
            "memory_organise" => self.organise(arguments),
            "forget" => self.forget(arguments),
            "memory_list" => self.memory_list(arguments),
            "memory_graph" => self.memory_graph(),
            "consolidation_plans" => self.consolidation_plans(),
            "consolidate_memories" => self.consolidate_memories(arguments),
            "restore_originals" => self.restore_originals(arguments),
            "scratchpad_write" => self.scratchpad_write(arguments),
            "scratchpad_read" => self.scratchpad_read(),
            "todo_set" => self.todo_set(arguments),
            "todo_list" => self.todo_list(),
            _ => pa_agent_loop::EmptyRegistry.lookup(name, arguments),
        }
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_memory::memory_tool_schemas()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_memory::memory_tool_class(name).map(|(family, class_word)| ToolInfo {
            family: family.to_string(),
            class: class_from_word(class_word),
        })
    }
}
