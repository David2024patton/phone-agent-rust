//! The snippets `Core` JNI exports (parity KG33): the
//! native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! the snippets store, its management surface, the
//! composer's snippets slash list, and the one
//! expansion the send path runs.
//!
//! The wire is thin: the store, validation, expansion,
//! and slash decisions live in pa-snippets
//! (core/36-snippets). The store file
//! (`files_dir/snippets.json`) is read and written
//! here, through the crate's store functions, because
//! this is the layer that knows the files dir. Every
//! call loads the store fresh and saves after a
//! change, so no answer is built from a stale copy.
//!
//! One expansion path only: `nativeSnippetsExpand`
//! runs at the top of the composer's send, ahead of
//! both the plain chat send and the Code run start,
//! and what it returns is what those paths already
//! carry. A usable skill keeps its slash word (the
//! original's precedence: skills resolve ahead of
//! snippets), so an expansion never steals a skill
//! invocation. Expanded text is the user's own saved
//! words; it grants nothing and changes nothing about
//! the approvals ladder.
//!
//! The wire fails closed and quiet: bad input answers
//! a plain refusal document or the unexpanded text,
//! and every problem lands on the diag channel with
//! store health only. No snippet name or body ever
//! rides the diag channel or a telemetry pulse.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_snippets::{
    expand, load_store, menu_query, save_store, slash_rows, Expansion, MenuQuery, SnippetConfig,
    SnippetStore,
};
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The snippets store file name under the files dir.
const SNIPPETS_STORE_FILE: &str = "snippets.json";

/// The snippets configuration from the live settings.
fn snippet_config() -> SnippetConfig {
    let settings = state::settings_or_default();
    SnippetConfig::from_settings(
        settings.snippets_name_max_chars,
        settings.snippets_body_max_chars,
        settings.snippets_slash_cap,
    )
}

/// Load the store fresh from the files dir. None when
/// the app state is not open yet.
fn load() -> Option<SnippetStore> {
    let files_dir = state::with_state(|s| s.files_dir.clone())?;
    let log = |line: &str| state::diag_log(line);
    Some(load_store(&files_dir.join(SNIPPETS_STORE_FILE), &log))
}

/// Save the store to the files dir. False when the
/// state is closed or the write failed.
fn save(store: &SnippetStore) -> bool {
    let Some(files_dir) = state::with_state(|s| s.files_dir.clone()) else {
        return false;
    };
    let log = |line: &str| state::diag_log(line);
    save_store(&files_dir.join(SNIPPETS_STORE_FILE), store, &log)
}

/// A fresh snippet id: the original assigned a random
/// UUID at insert. Ours is the current time in
/// nanoseconds plus the process id, unique enough for
/// a single-user store and free of a new dependency.
fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("s{nanos:x}-{}", std::process::id())
}

/// `nativeSnippetsListJson()`: every snippet as
/// `{snippets: [{id, name, body, hint, takesArgument}]}`,
/// sorted by name, the management surface's list and
/// the slash list's source. An unopened store answers
/// an empty list.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSnippetsListJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let rows: Vec<_> = load()
        .map(|store| store.list())
        .unwrap_or_default()
        .iter()
        .map(|snippet| {
            json!({
                "id": snippet.id,
                "name": snippet.name,
                "body": snippet.body,
                "hint": snippet.hint(),
                "takesArgument": snippet.takes_argument(),
            })
        })
        .collect();
    string_to_jstring(&mut env, &json!({ "snippets": rows }).to_string())
}

/// `nativeSnippetsSaveJson(id, name, body)`: create a
/// snippet when `id` is blank, edit the snippet
/// holding `id` otherwise. Answers `{ok: true, id}` or
/// `{ok: false, error}` with the validation refusal in
/// plain words. The change is saved before answering.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSnippetsSaveJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    name: JString<'local>,
    body: JString<'local>,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    let name = jstring_to_string(&mut env, &name);
    let body = jstring_to_string(&mut env, &body);
    let config = snippet_config();
    let answer = match load() {
        None => json!({"ok": false, "error": "The snippets store is not open yet."}),
        Some(mut store) => {
            let result = if id.trim().is_empty() {
                store.create(new_id(), &name, &body, &config)
            } else {
                store.update(id.trim(), &name, &body, &config)
            };
            match result {
                Ok(snippet) => {
                    if save(&store) {
                        json!({"ok": true, "id": snippet.id})
                    } else {
                        json!({"ok": false, "error": "The snippet could not be saved to the store."})
                    }
                }
                Err(error) => json!({"ok": false, "error": error}),
            }
        }
    };
    string_to_jstring(&mut env, &answer.to_string())
}

/// `nativeSnippetsDelete(id)`: remove the snippet
/// holding `id` and save. True when one was removed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSnippetsDelete<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
) -> jboolean {
    let id = jstring_to_string(&mut env, &id);
    let removed = match load() {
        Some(mut store) => {
            let removed = store.delete(id.trim());
            if removed {
                save(&store)
            } else {
                false
            }
        }
        None => false,
    };
    if removed {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeSnippetsExpand(text)`: the one expansion the
/// send path runs. When the text opens with a slash
/// word a usable skill owns, the text goes back
/// untouched (skills resolve ahead of snippets, the
/// original's precedence). Otherwise the snippet
/// branch runs and an expanded body replaces the
/// text. Anything else goes back exactly as typed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSnippetsExpand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let out = expand_text(&text);
    string_to_jstring(&mut env, &out)
}

/// The expansion behind the JNI export, kept apart so
/// its precedence rule reads in one place.
fn expand_text(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(word) = trimmed
        .strip_prefix('/')
        .and_then(|rest| rest.split_whitespace().next().map(|w| w.to_lowercase()))
    {
        if crate::skills_jni::invocable_skill_names()
            .iter()
            .any(|name| name.to_lowercase() == word)
        {
            return text.to_owned();
        }
    }
    let Some(store) = load() else {
        return text.to_owned();
    };
    match expand(trimmed, &store.list()) {
        Expansion::Expanded { text: expanded, .. } => expanded,
        Expansion::NotASnippet => text.to_owned(),
    }
}

/// Convert a Java UTF-16 offset into a byte offset
/// in `text`, clamped to a char boundary at or before
/// the offset.
fn utf16_to_byte(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units >= utf16 {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

/// Convert a byte offset in `text` into a Java UTF-16
/// offset.
fn byte_to_utf16(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())]
        .chars()
        .map(char::len_utf16)
        .sum()
}

/// `nativeSnippetsSlashJson(text, cursor)`: the
/// snippets slash list state for the composer text.
/// Answers `{show: false}` when no slash word is being
/// typed, or `{show: true, start, end, rows}` with the
/// ranked snippet rows for the word so far. The rows
/// are this release's section of the slash menu; the
/// skills section is KG32's surface on its own branch
/// and the two meet at landing (DRIFT-0.36.91).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSnippetsSlashJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    cursor: jint,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    // Character offsets cross the seam as Java UTF-16
    // offsets; the core works in byte offsets, so both
    // directions convert here at the wire.
    let byte_cursor = utf16_to_byte(&text, cursor.max(0) as usize);
    let answer = match menu_query(&text, byte_cursor) {
        MenuQuery::None => json!({"show": false}),
        MenuQuery::Typing { start, end, query } => {
            let start = byte_to_utf16(&text, start);
            let end = byte_to_utf16(&text, end);
            let rows: Vec<_> = load()
                .map(|store| slash_rows(&store.list(), &query, &snippet_config()))
                .unwrap_or_default()
                .iter()
                .map(|row| {
                    json!({
                        "name": row.name,
                        "hint": row.hint,
                        "takesArgument": row.takes_argument,
                    })
                })
                .collect();
            if rows.is_empty() {
                json!({"show": false})
            } else {
                json!({"show": true, "start": start, "end": end, "rows": rows})
            }
        }
    };
    string_to_jstring(&mut env, &answer.to_string())
}
