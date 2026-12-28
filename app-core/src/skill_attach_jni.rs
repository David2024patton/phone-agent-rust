//! The skill attach `Core` JNI exports (parity KG32):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! the chat skill picker sheet and the composer's slash
//! list.
//!
//! The wire is thin: the decisions live in
//! pa-skill-attach (core/35-skill-attach), and the
//! entries come from the one skill catalog through
//! `crate::skills_jni::SkillsCore`, filtered to exactly
//! the skills the existing slash loader may load
//! (enabled, user-invocable, and usable, meaning built
//! in or pinned by the owner to its current text). A
//! skill that may not load never appears on either
//! surface.
//!
//! One load path only: these exports never load a skill
//! themselves. Attaching is composer state in the
//! shell; `nativeSkillAttachCompose` returns the
//! "/name note" text the composer's send already
//! carries, and the prepare seam in `crate::skills_jni`
//! loads the named skill from that text, exactly as it
//! does for a slash name the owner typed by hand.
//! Attaching grants nothing: a skill's allowed-tools
//! list stays data, and no export here touches the
//! approvals ladder.
//!
//! The wire fails closed and quiet: a closed skills
//! store answers an empty picker and no slash menu,
//! with the problem on the diag channel. No skill text,
//! no search query, and no chat content ever rides a
//! telemetry pulse; the shell pulses the event names in
//! pa-skill-attach's diag module only.

use jni::objects::{JClass, JString};
use jni::sys::jint;
use jni::JNIEnv;
use pa_skill_attach::{
    compose_send, grouped_picker, menu_query, pick_skill, picker_empty_text, ranked_slash,
    slash_no_match_text, AttachConfig, AttachEntry, MenuQuery,
};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::skills_jni::SkillsCore;
use crate::state;

/// The attach configuration from the live settings.
fn attach_config() -> AttachConfig {
    let settings = state::settings_or_default();
    AttachConfig::from_settings(
        settings.skill_attach_picker_cap,
        settings.skill_attach_slash_cap,
        settings.skill_attach_token_max_chars,
        settings.skill_attach_description_max_chars,
    )
}

/// The attachable entries: the catalog's winners that
/// the existing loader may load, descriptions cut to
/// the named cap. Empty when the skills store is not
/// open or the skills switch is off.
fn attach_entries() -> Vec<AttachEntry> {
    let Some(core) = SkillsCore::from_slot() else {
        state::diag_log("skill attach: the skills store is not open");
        return Vec::new();
    };
    let settings = state::settings_or_default();
    if !settings.skills_enabled {
        return Vec::new();
    }
    let config = attach_config();
    let catalog = core.catalog();
    let pins = core.pins();
    catalog
        .skills
        .iter()
        .filter(|skill| skill.enabled && skill.user_invocable && SkillsCore::usable(&pins, skill))
        .map(|skill| AttachEntry {
            name: skill.name.clone(),
            description: config.cut_description(&skill.description),
            category: skill.category.clone(),
            source_word: skill.source.badge_word().to_owned(),
        })
        .collect()
}

/// One entry's wire shape.
fn entry_json(entry: &AttachEntry) -> Value {
    json!({
        "name": entry.name,
        "description": entry.description,
        "category": entry.category,
        "source": entry.source_word,
    })
}

/// Convert a Java (UTF-16) offset into a character
/// offset into `text`.
fn char_offset(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0usize;
    let mut chars = 0usize;
    for ch in text.chars() {
        if units >= utf16_offset {
            break;
        }
        units += ch.len_utf16();
        chars += 1;
    }
    chars
}

/// Convert a character offset into a Java (UTF-16)
/// offset into `text`.
fn utf16_offset(text: &str, char_offset: usize) -> usize {
    text.chars().take(char_offset).map(char::len_utf16).sum()
}

/// `nativeSkillAttachPickerJson(String query)`: the
/// picker sheet's grouped rows for one search query:
/// `{ok, total, emptyText, groups:[{category,
/// skills:[{name, description, category, source}]}]}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillAttachPickerJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    query: JString<'local>,
) -> JString<'local> {
    let query = jstring_to_string(&mut env, &query);
    let config = attach_config();
    let entries = attach_entries();
    let groups = grouped_picker(&entries, &query, &config);
    let total: usize = groups.iter().map(|g| g.skills.len()).sum();
    let json = json!({
        "ok": true,
        "total": total,
        "emptyText": if total == 0 {
            picker_empty_text(&query)
        } else {
            String::new()
        },
        "groups": groups
            .iter()
            .map(|g| json!({
                "category": g.category,
                "skills": g.skills.iter().map(entry_json).collect::<Vec<_>>(),
            }))
            .collect::<Vec<_>>(),
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillAttachSlashJson(String text, int
/// cursor)`: the slash menu state for the composer
/// text at the cursor (a Java UTF-16 offset):
/// `{state:"none"}`, or `{state:"typing", start, end,
/// query, rows, noMatchText}` with ranked rows, or
/// `{state:"arguments", command, skill}` where `skill`
/// is the matched entry or null for an unknown word.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillAttachSlashJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    cursor: jint,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let config = attach_config();
    let cursor_chars = char_offset(&text, cursor.max(0) as usize);
    let json = match menu_query(&text, cursor_chars, &config) {
        None => json!({ "state": "none" }).to_string(),
        Some(MenuQuery::Typing { start, end, query }) => {
            let entries = attach_entries();
            let rows = ranked_slash(&entries, &query, &config);
            json!({
                "state": "typing",
                "start": utf16_offset(&text, start),
                "end": utf16_offset(&text, end),
                "query": query,
                "rows": rows.iter().map(entry_json).collect::<Vec<_>>(),
                "noMatchText": if rows.is_empty() {
                    slash_no_match_text(&query)
                } else {
                    String::new()
                },
            })
            .to_string()
        }
        Some(MenuQuery::Arguments { command }) => {
            let entries = attach_entries();
            let name = command.strip_prefix('/').unwrap_or(&command);
            let found = entries.iter().find(|e| e.name == name);
            json!({
                "state": "arguments",
                "command": command,
                "skill": found.map(entry_json),
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillAttachPickJson(String name, String
/// text, int start, int end)`: the tap decision for
/// one slash row: `{name, leftover}`, the picked
/// skill's name and the composer text that stays
/// (everything typed around the slash word, whose
/// Java UTF-16 span is start to end).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillAttachPickJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    text: JString<'local>,
    start: jint,
    end: jint,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let text = jstring_to_string(&mut env, &text);
    let entry = AttachEntry {
        name,
        description: String::new(),
        category: String::new(),
        source_word: String::new(),
    };
    let typing = MenuQuery::Typing {
        start: char_offset(&text, start.max(0) as usize),
        end: char_offset(&text, end.max(0) as usize),
        query: String::new(),
    };
    let pick = pick_skill(&entry, &text, &typing);
    let json = json!({ "name": pick.name, "leftover": pick.leftover }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillAttachCompose(String attached, String
/// typed)`: what the composer actually sends with an
/// attached skill: "/name note", "/name" alone, or
/// the plain note when nothing is attached. The
/// returned text rides the composer's existing send
/// path into the one slash loader.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillAttachCompose<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    attached: JString<'local>,
    typed: JString<'local>,
) -> JString<'local> {
    let attached = jstring_to_string(&mut env, &attached);
    let typed = jstring_to_string(&mut env, &typed);
    let attached_ref = if attached.trim().is_empty() {
        None
    } else {
        Some(attached.as_str())
    };
    string_to_jstring(&mut env, &compose_send(attached_ref, &typed))
}
