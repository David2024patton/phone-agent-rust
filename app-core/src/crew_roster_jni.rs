//! The crew roster and pull-in JNI exports (Phase 22
//! addendum two, part 1): the master Pro list and crew
//! pull-ins, declared on the `Crews` class in
//! `app-android/src/net/itak/phoneagent/Crews.java`.
//!
//! The roster logic lives in pa-pals (`roster` module:
//! identity basics only, built from the same records the
//! Pro list surface shows). The pull-in logic lives in
//! pa-crew-roster (module 29-crew-roster), written
//! against a small crew seam; the seam is backed by
//! `crate::crew_link`, the adapter over the crews core's
//! crew store (`crews.json`) and the real thread store,
//! which is the landing join between the two Phase 22
//! releases (see docs/DRIFT-0.36.56.md). The branch's
//! JSON file store behind the seam retired at that
//! landing; these exports did not change.
//!
//! Gates: everything here sits behind `pals_enabled`
//! (the Pros feature switch) and the roster exports also
//! behind `crew_roster_enabled`. Before setup there is no
//! state, so reads answer "" and writes answer a refused
//! outcome: a missing setup is a plain empty result,
//! never a panic. Every note the crates return is logged
//! through the app diag channel, and every pull-in
//! outcome JSON carries its Beacon pulse event name in
//! its `pulse` field for the shell to fire (event names
//! only, never thread content).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use serde_json::{json, Value};

use pa_crew_roster::{
    pending_requests, request_pull_in, settle_pull_in, CrewRecord, CrewStore, CrewThreadLog,
    PullInOutcome,
};
use pa_pals::RosterEntry;

use crate::crew_link::CrewLinkStore;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Pals store file from the global state, or `None`
/// before setup has run.
fn pals_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("pals.json"))
}

/// The crews core store file from the global state.
fn crews_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("crews.json"))
}

/// The thread store root from the global state.
fn threads_root() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("threads"))
}

/// Whether the Pals switch is on in the loaded settings.
fn pals_enabled() -> bool {
    state::with_state(|s| s.settings.pals_enabled).unwrap_or(false)
}

/// The loaded settings, or the defaults before setup.
fn settings() -> pa_config::Settings {
    state::settings_or_default()
}

/// Now in milliseconds, for event stamps.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The full roster from the Pro store: built-ins first,
/// then user Pros, the same records and order the Pro
/// list surface shows. Notes ride back for the diag log.
fn full_roster() -> Option<(Vec<RosterEntry>, Vec<String>)> {
    let path = pals_path()?;
    let (builtins, mut notes) = pa_pals::builtins();
    let loaded = pa_pals::load(&path);
    notes.extend(loaded.notes);
    let mut all = builtins;
    all.extend(loaded.user);
    Some((pa_pals::roster_of(&all), notes))
}

/// The crew seam store: the adapter over the crews
/// core's crew store and the real thread store, with
/// the crew limits read from the loaded settings the
/// same way `crate::crews_jni` reads them. `None`
/// before setup.
fn crew_store() -> Option<CrewLinkStore> {
    let crews = crews_path()?;
    let threads = threads_root()?;
    let limits = state::with_state(|s| pa_crews::Limits {
        min_members: s.settings.crew_min_members as usize,
        max_members: s.settings.crew_max_members as usize,
        name_max_chars: s.settings.crew_name_max_chars as usize,
    })
    .unwrap_or_default();
    let max_crews = state::with_state(|s| s.settings.crew_max_crews as usize).unwrap_or(32);
    Some(CrewLinkStore::new(crews, threads, limits, max_crews))
}

/// One pull-in outcome in its wire shape. `pulse` names
/// the telemetry event the shell fires for the outcome.
fn outcome_json(outcome: &PullInOutcome) -> String {
    let body = match outcome {
        PullInOutcome::Joined(event) => json!({
            "outcome": "joined",
            "event": event_json(event),
        }),
        PullInOutcome::Pending(request) => json!({
            "outcome": "pending",
            "request": {
                "requesterId": request.requester_id,
                "targetId": request.target_id,
                "reason": request.reason,
                "seq": request.seq,
                "atMs": request.at_ms,
            },
        }),
        PullInOutcome::Seated(event) => json!({
            "outcome": "seated",
            "event": event_json(event),
        }),
        PullInOutcome::RefusalRecorded(event) => json!({
            "outcome": "refusalRecorded",
            "event": event_json(event),
        }),
        PullInOutcome::NoPending(why) => json!({
            "outcome": "noPending",
            "message": why,
        }),
        PullInOutcome::Refused(why) => json!({
            "outcome": "refused",
            "message": why,
        }),
    };
    let mut body = body;
    body["pulse"] = json!(outcome.event_name());
    body.to_string()
}

fn event_json(event: &pa_crew_roster::CrewEvent) -> Value {
    event.to_json()
}

fn refused_json(why: &str) -> String {
    outcome_json(&PullInOutcome::Refused(why.to_owned()))
}

/// `Crews.nativeRosterJson()`: the master Pro list as
/// `{"roster": [{id, name, avatar, description}]}`. ""
/// when setup has not run, the Pals switch is off, or
/// the roster switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeRosterJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let text = if !pals_enabled() {
        state::diag_log("crew roster: roster refused, the pals_enabled switch is off");
        String::new()
    } else if !settings().crew_roster_enabled {
        state::diag_log("crew roster: roster refused, the crew_roster_enabled switch is off");
        String::new()
    } else {
        match full_roster() {
            Some((roster, notes)) => {
                for note in &notes {
                    state::diag_log(note);
                }
                state::diag_log(&format!(
                    "crew_roster_built: {} entries on the master Pro list",
                    roster.len()
                ));
                pa_pals::roster_json(&roster)
            }
            None => String::new(),
        }
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeRosterBlock(String viewerId)`: the roster
/// as a prompt block for the Pro named by `viewerId`, the
/// text that rides a Pro's prompt context in solo and
/// crew work alike. "" under the same gates as the roster
/// JSON, or when the roster is empty.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeRosterBlock<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    viewer_id: JString<'local>,
) -> JString<'local> {
    let viewer = jstring_to_string(&mut env, &viewer_id);
    let text = if !pals_enabled() || !settings().crew_roster_enabled {
        String::new()
    } else {
        match full_roster() {
            Some((roster, notes)) => {
                for note in &notes {
                    state::diag_log(note);
                }
                state::diag_log(&format!(
                    "crew_roster_built: {} entries on the master Pro list",
                    roster.len()
                ));
                pa_pals::roster_prompt_block(&roster, &viewer)
            }
            None => String::new(),
        }
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeCrewRosterConfigJson()`: the crew roster
/// settings in force, so the shell and any dashboard read
/// the same named values the core runs on:
/// `{"pullInMode": "ask", "rosterEnabled": true,
/// "reasonMaxChars": 500, "pendingMaxPerCrew": 8}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeCrewRosterConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = settings();
    let text = json!({
        "pullInMode": s.crew_pull_in_mode,
        "rosterEnabled": s.crew_roster_enabled,
        "reasonMaxChars": s.crew_pull_in_reason_max_chars,
        "pendingMaxPerCrew": s.crew_pull_in_pending_max_per_crew,
    })
    .to_string();
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeSaveCrewJson(String crewJson)`: upsert
/// one crew record (`{"id", "name", "members": [...]}`)
/// through the seam. True when the record landed. The
/// backing store is the crews core's real crew store
/// behind the `crate::crew_link` adapter (the landing
/// join, see DRIFT-0.36.56), so a record written here is
/// the same record the crew editor reads; the crew
/// store's own validation applies.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeSaveCrewJson(
    mut env: JNIEnv,
    _class: JClass,
    crew_json: JString,
) -> jboolean {
    let text = jstring_to_string(&mut env, &crew_json);
    let Some(mut store) = crew_store() else {
        return JNI_FALSE;
    };
    if !pals_enabled() {
        state::diag_log("crew roster: crew save refused, the pals_enabled switch is off");
        return JNI_FALSE;
    }
    let parsed: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => {
            state::diag_log("crew roster: crew save refused, the crew JSON could not be read");
            return JNI_FALSE;
        }
    };
    let Some(crew) = CrewRecord::from_json(&parsed) else {
        state::diag_log("crew roster: crew save refused, the crew record has no readable id");
        return JNI_FALSE;
    };
    let (ok, notes) = store.save_crew(&crew);
    for note in &notes {
        state::diag_log(note);
    }
    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `Crews.nativeCrewJson(String crewId)`: one crew record
/// as JSON, or "" when no crew carries the id.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeCrewJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    crew_id: JString<'local>,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &crew_id);
    let text = match crew_store() {
        Some(store) => {
            let (crew, notes) = store.crew(&id);
            for note in &notes {
                state::diag_log(note);
            }
            crew.map(|c| c.to_json().to_string()).unwrap_or_default()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeThreadEventsJson(String threadId)`: the
/// recorded events of one crew thread as
/// `{"events": [...]}`, oldest first, read from the real
/// thread store through the seam adapter. This is the
/// proof surface for requests, refusals, and joins; the
/// crew thread surface renders the same events from the
/// thread's note messages.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeThreadEventsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &thread_id);
    let text = match crew_store() {
        Some(store) => {
            let (events, notes) = store.events(&id);
            for note in &notes {
                state::diag_log(note);
            }
            json!({
                "events": events.iter().map(event_json).collect::<Vec<_>>(),
            })
            .to_string()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativePendingPullInsJson(String threadId)`: the
/// pull-in requests still waiting for David's tap in one
/// crew thread, as `{"pending": [...]}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativePendingPullInsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &thread_id);
    let text = match crew_store() {
        Some(store) => {
            let (events, notes) = store.events(&id);
            for note in &notes {
                state::diag_log(note);
            }
            let pending: Vec<Value> = pending_requests(&events)
                .iter()
                .map(|r| {
                    json!({
                        "requesterId": r.requester_id,
                        "targetId": r.target_id,
                        "reason": r.reason,
                        "seq": r.seq,
                        "atMs": r.at_ms,
                    })
                })
                .collect();
            json!({ "pending": pending }).to_string()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeRequestPullIn(String crewId, String
/// threadId, String requesterId, String targetId, String
/// reason)`: raise one pull-in request and answer the
/// outcome JSON (see `outcome_json`). Under ask mode the
/// request is recorded and waits; under auto mode the
/// target is seated at once.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeRequestPullIn<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    crew_id: JString<'local>,
    thread_id: JString<'local>,
    requester_id: JString<'local>,
    target_id: JString<'local>,
    reason: JString<'local>,
) -> JString<'local> {
    let crew_id = jstring_to_string(&mut env, &crew_id);
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let requester_id = jstring_to_string(&mut env, &requester_id);
    let target_id = jstring_to_string(&mut env, &target_id);
    let reason = jstring_to_string(&mut env, &reason);
    let text = match (crew_store(), full_roster()) {
        (Some(mut store), Some((roster, notes))) => {
            for note in &notes {
                state::diag_log(note);
            }
            let (outcome, notes) = request_pull_in(
                &mut store,
                &settings(),
                &roster,
                &crew_id,
                &thread_id,
                &requester_id,
                &target_id,
                &reason,
                now_ms(),
            );
            for note in &notes {
                state::diag_log(note);
            }
            outcome_json(&outcome)
        }
        _ => refused_json("the app state is not ready yet"),
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeSettlePullIn(String crewId, String
/// threadId, String targetId, boolean approve)`: David's
/// tap on a waiting request. Approval seats the Pro and
/// records the join; refusal records the refusal in the
/// thread. Answers the outcome JSON.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeSettlePullIn<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    crew_id: JString<'local>,
    thread_id: JString<'local>,
    target_id: JString<'local>,
    approve: jboolean,
) -> JString<'local> {
    let crew_id = jstring_to_string(&mut env, &crew_id);
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let target_id = jstring_to_string(&mut env, &target_id);
    let text = match (crew_store(), full_roster()) {
        (Some(mut store), Some((roster, notes))) => {
            for note in &notes {
                state::diag_log(note);
            }
            let (outcome, notes) = settle_pull_in(
                &mut store,
                &roster,
                &crew_id,
                &thread_id,
                &target_id,
                approve != JNI_FALSE,
                now_ms(),
            );
            for note in &notes {
                state::diag_log(note);
            }
            outcome_json(&outcome)
        }
        _ => refused_json("the app state is not ready yet"),
    };
    string_to_jstring(&mut env, &text)
}

/// `Crews.nativeRecallFloor(String crewId, String
/// threadId, String proId)`: the first thread event
/// sequence this Pro may recall from in this crew: its
/// join point, 0 for a founding member, or -1 when the
/// Pro is not a member and reaches nothing of the crew.
/// The crews core's memory seam reads this at landing
/// (Step 4's scoping); here it proves the join point at
/// the surface.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Crews_nativeRecallFloor(
    mut env: JNIEnv,
    _class: JClass,
    crew_id: JString,
    thread_id: JString,
    pro_id: JString,
) -> jlong {
    let crew_id = jstring_to_string(&mut env, &crew_id);
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let pro_id = jstring_to_string(&mut env, &pro_id);
    let Some(store) = crew_store() else {
        return -1;
    };
    let (crew, _) = store.crew(&crew_id);
    let Some(crew) = crew else {
        return -1;
    };
    let (events, _) = store.events(&thread_id);
    match pa_crew_roster::recall_floor(&crew, &events, &pro_id) {
        Some(floor) => floor as jlong,
        None => -1,
    }
}
