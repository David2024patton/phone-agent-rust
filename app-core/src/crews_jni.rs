//! The Crews JNI exports (Phase 22): declared on `Core`
//! in `app-android/src/net/itak/phoneagent/Core.java`.
//! The Crew logic, validation, and the crew store live
//! in the pa-crews crate (module 29-crews); this file is
//! only the wire between the Java face and that crate.
//! The state JSON shape is:
//!
//! ```json
//! {"crews": [Crew]}
//! ```
//!
//! where a Crew is `{"id": "...", "name": "...",
//! "memberIds": ["...", "..."], "joins": [...],
//! "createdMs": 0, "updatedMs": 0}`.
//!
//! The store file is the global state's files dir joined
//! with "crews.json", rooted here the way `crate::
//! pals_jni` roots its store. Before setup there is no
//! state, so data answers "" and save answers false. The
//! whole feature sits behind the `crews_enabled`
//! setting (01-config, named opt-out, default on), and
//! the crew limits (min and max members, name cap, store
//! cap) ride in from the same settings, never hard coded
//! here. A save whose member ids name no known Pro
//! (built-in or user, read through the Pal store) is
//! refused with a plain words note, so a crew can never
//! seat a Pro that does not exist. Every note the crate
//! returns is logged here through the app diag channel,
//! and each landed save pulses the `crew_saved` event
//! name to the Beacon collector (event names only,
//! never chat content).

use std::collections::HashSet;
use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Crews store file from the global state, or `None`
/// before setup has run.
fn crews_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("crews.json"))
}

/// The Pals store file from the global state.
fn pals_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("pals.json"))
}

/// Whether the Crews switch is on in the loaded settings.
fn crews_enabled() -> bool {
    state::with_state(|s| s.settings.crews_enabled).unwrap_or(false)
}

/// The crew limits from the loaded settings.
fn crew_limits() -> pa_crews::Limits {
    state::with_state(|s| pa_crews::Limits {
        min_members: s.settings.crew_min_members as usize,
        max_members: s.settings.crew_max_members as usize,
        name_max_chars: s.settings.crew_name_max_chars as usize,
    })
    .unwrap_or_default()
}

/// The crew store cap from the loaded settings.
fn crew_max_crews() -> usize {
    state::with_state(|s| s.settings.crew_max_crews as usize).unwrap_or(32)
}

/// Every known Pro id: built-ins plus user Pros, read
/// through the Pal store the same way `pals_jni` does.
fn known_pro_ids() -> HashSet<String> {
    let mut ids = HashSet::new();
    let (builtins_list, _notes) = pa_pals::builtins();
    for pal in &builtins_list {
        ids.insert(pal.id.clone());
    }
    if let Some(path) = pals_path() {
        let loaded = pa_pals::load(&path);
        for pal in &loaded.user {
            ids.insert(pal.id.clone());
        }
    }
    ids
}

/// `nativeCrewsData()`: the full Crews state JSON (see
/// the module doc), or "" when setup has not run or the
/// Crews switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCrewsData<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = match crews_path() {
        Some(path) if crews_enabled() => {
            let (text, notes) = pa_crews::state_json(&path, crew_limits());
            for note in &notes {
                state::diag_log(note);
            }
            text
        }
        Some(_) => {
            state::diag_log("crews: data refused, the crews_enabled switch is off");
            String::new()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveCrewsData(String json)`: persist the crews
/// from a full state JSON; true when the store landed on
/// disk. A crew naming a member id that is no known Pro
/// is refused whole, with the reason logged, so a save
/// can never seat a ghost at a table.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveCrewsData(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    match crews_path() {
        Some(path) if crews_enabled() => {
            // The membership check rides ahead of the
            // store: parse the crews, and refuse the save
            // when any member id names no known Pro.
            let known = known_pro_ids();
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&json_text) {
                if let Some(list) = value.get("crews").and_then(|v| v.as_array()) {
                    for item in list {
                        if let Some(crew) = pa_crews::Crew::from_json(item) {
                            for member in &crew.member_ids {
                                if !known.contains(member) {
                                    state::diag_log(&format!(
                                        "crews: save refused, the Crew {:?} names member {member:?}, which is no known Pro",
                                        crew.name
                                    ));
                                    return JNI_FALSE;
                                }
                            }
                        }
                    }
                }
            }
            let (ok, notes) = pa_crews::save(&path, &json_text, crew_limits(), crew_max_crews());
            for note in &notes {
                state::diag_log(note);
            }
            if ok {
                JNI_TRUE
            } else {
                JNI_FALSE
            }
        }
        Some(_) => {
            state::diag_log("crews: save refused, the crews_enabled switch is off");
            JNI_FALSE
        }
        None => JNI_FALSE,
    }
}

/// `nativeCrewConfigJson()`: the crew settings the shell
/// needs, read live from the loaded settings so no crew
/// value is hard coded in the shell: the switch, the
/// exchange turn cap, the cap note, the composer labels,
/// the mention chain cap and no-address note, and the
/// pull-in and Pro creation modes the follow-on
/// releases ride. Before setup, the shipped defaults.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCrewConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = state::with_state(|s| {
        serde_json::json!({
            "enabled": s.settings.crews_enabled,
            "exchangeMaxTurns": s.settings.crew_exchange_max_turns,
            "capNote": s.settings.crew_cap_note,
            "davidLabel": s.settings.crew_david_label,
            "addressAllLabel": s.settings.crew_address_all_label,
            "mentionChainMaxTurns": s.settings.crew_mention_chain_max_turns,
            "noAddressNote": s.settings.crew_mention_no_address_note,
            "mentionReason": s.settings.crew_mention_pull_in_reason,
            "pullInMode": s.settings.crew_pull_in_mode,
            "proCreationMode": s.settings.pro_creation_mode,
            "minMembers": s.settings.crew_min_members,
            "maxMembers": s.settings.crew_max_members,
        })
        .to_string()
    })
    .unwrap_or_else(|| {
        let s = pa_config::Settings::default();
        serde_json::json!({
            "enabled": s.crews_enabled,
            "exchangeMaxTurns": s.crew_exchange_max_turns,
            "capNote": s.crew_cap_note,
            "davidLabel": s.crew_david_label,
            "addressAllLabel": s.crew_address_all_label,
            "mentionChainMaxTurns": s.crew_mention_chain_max_turns,
            "noAddressNote": s.crew_mention_no_address_note,
            "mentionReason": s.crew_mention_pull_in_reason,
            "pullInMode": s.crew_pull_in_mode,
            "proCreationMode": s.pro_creation_mode,
            "minMembers": s.crew_min_members,
            "maxMembers": s.crew_max_members,
        })
        .to_string()
    });
    string_to_jstring(&mut env, &json)
}

/// The seats of one crew JSON (the record plus its
/// companion `memberNames` object, which the shell
/// builds because the record itself carries ids only).
fn seats_of(crew_text: &str) -> Option<(pa_crews::Crew, Vec<pa_crews::Seat>)> {
    let value: serde_json::Value = serde_json::from_str(crew_text).ok()?;
    let crew = pa_crews::Crew::from_json(&value)?;
    let names = value.get("memberNames");
    let seats: Vec<pa_crews::Seat> = crew
        .member_ids
        .iter()
        .map(|id| pa_crews::Seat {
            pro_id: id.clone(),
            name: names
                .and_then(|m| m.get(id))
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .to_owned(),
        })
        .collect();
    Some((crew, seats))
}

/// `nativeCrewMentionPlan(String crewJson, String
/// libraryJson, String text, String authorId)`: the
/// mention policy (pa-crews `mentions`, 0.36.138) as a
/// wire seam for the shell driver. `libraryJson` is
/// every Pro on the phone as `{"roster":[{"id","name"}]}`
/// (the shell builds it from the Pro state); `authorId`
/// is "david" for David's own message or the speaking
/// Pro's id for a reply. Answers a JSON plan:
/// `{"addressed":[{"id","member"}], "orchestratorId"}`.
/// Members in the plan are run once more through
/// pa-crew-roster's addressee rule, the stated-twice
/// isolation guard: the seats are the crew's members by
/// construction, and a name outside the crew can never
/// resolve to a speaker here (an outsider rides the
/// plan only as a pull-in trigger, never as a member).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCrewMentionPlan<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    crew_json: JString<'local>,
    library_json: JString<'local>,
    text: JString<'local>,
    author_id: JString<'local>,
) -> JString<'local> {
    let crew_text = jstring_to_string(&mut env, &crew_json);
    let library_text = jstring_to_string(&mut env, &library_json);
    let text = jstring_to_string(&mut env, &text);
    let author = jstring_to_string(&mut env, &author_id);
    let answer = crew_mention_plan(&crew_text, &library_text, &text, &author)
        .unwrap_or_else(|| "{\"addressed\":[],\"orchestratorId\":\"\"}".to_owned());
    string_to_jstring(&mut env, &answer)
}

fn crew_mention_plan(
    crew_text: &str,
    library_text: &str,
    text: &str,
    author_id: &str,
) -> Option<String> {
    let (crew, seats) = seats_of(crew_text)?;
    let library_value: serde_json::Value =
        serde_json::from_str(library_text).unwrap_or(serde_json::Value::Null);
    let mut library: Vec<pa_crews::Seat> = Vec::new();
    if let Some(rows) = library_value.get("roster").and_then(|v| v.as_array()) {
        for row in rows {
            let id = row.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                continue;
            }
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or(id);
            library.push(pa_crews::Seat {
                pro_id: id.to_owned(),
                name: name.to_owned(),
            });
        }
    }
    let author = if author_id.is_empty() || author_id == pa_crew_roster::DAVID_REQUESTER_ID {
        pa_crews::Author::David
    } else {
        pa_crews::Author::Pro(author_id.to_owned())
    };
    let plan = pa_crews::mention_plan(text, &author, &seats, &library, pa_pals::ORCHESTRATOR_ID);
    let record = pa_crew_roster::CrewRecord {
        id: crew.id.clone(),
        name: crew.name.clone(),
        member_ids: crew.member_ids.clone(),
    };
    let addressed: Vec<serde_json::Value> = plan
        .addressed
        .iter()
        .filter(|a| !a.member || pa_crew_roster::resolve_addressee(&record, &a.pro_id).is_some())
        .map(|a| {
            serde_json::json!({
                "id": a.pro_id,
                "member": a.member,
            })
        })
        .collect();
    Some(
        serde_json::json!({
            "addressed": addressed,
            "orchestratorId": plan.orchestrator_id,
        })
        .to_string(),
    )
}

/// `nativeCrewRulesBlock(String crewJson, String
/// speakerId)`: the crew table rules as a prompt block
/// for one speaking Pro's turn, built by the mention
/// policy from the crew's seats. "" when the crew JSON
/// does not parse.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCrewRulesBlock<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    crew_json: JString<'local>,
    speaker_id: JString<'local>,
) -> JString<'local> {
    let crew_text = jstring_to_string(&mut env, &crew_json);
    let speaker = jstring_to_string(&mut env, &speaker_id);
    let block = seats_of(&crew_text)
        .map(|(_, seats)| pa_crews::rules_block(&seats, pa_pals::ORCHESTRATOR_ID, &speaker))
        .unwrap_or_default();
    string_to_jstring(&mut env, &block)
}
