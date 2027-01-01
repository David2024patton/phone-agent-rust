//! The approvals `Core` JNI exports: the native approvals
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::tools_jni`: gather the arguments, call
//! pa-approvals (module 12-approvals, which owns the
//! behavior), and hand the result back as JSON. The logic
//! that lives here is only what this crate owns by design:
//! the mapping between the 01-config settings fields and
//! the approvals sheet JSON, and the three persisted
//! approvals stores (tier overrides, standing answers, and
//! the approval log) rooted under the app files dir.
//!
//! The stores are loaded lazily on first use and cached in
//! a slot beside the other app-core slots, the same pattern
//! as the model catalog slot in `crate::state`. Every load
//! note the stores collect is written to the diagnostic
//! log; no store content beyond package names, tool names,
//! and plain-words notes ever reaches a diagnostic line.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_approvals::floor::FLOOR_PACKAGES;
use pa_approvals::{log as approval_log_store, standing_store, tier_store};
use pa_approvals::{ApprovalLog, StandingAnswer, StandingAnswers, Tier, TierBook};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The tier overrides store file, under the app files dir.
const TIERS_FILE: &str = "approvals_tiers.json";

/// The standing answers store file, under the app files dir.
const STANDING_FILE: &str = "approvals_standing.json";

/// The approval log store file, under the app files dir.
const LOG_FILE: &str = "approvals_log.json";

/// The plain-words floor refusal text, in the words
/// pa-approvals' own decision function uses for a floor
/// denial (core/12-approvals `decide`), minus the package
/// name: the floor is absolute and no rung softens it.
const FLOOR_NOTE: &str = "Banking, authenticator, and crypto apps on the blocked floor are always blocked, and no setting or permission rung can soften that.";

// ----------------------------------------------------------------
// The persisted stores, lazily loaded and cached
// ----------------------------------------------------------------

/// The three approvals stores in memory, plus the files
/// dir they were loaded from (a different files dir, which
/// only a fresh setup can produce, reloads them).
struct ApprovalsStores {
    files_dir: PathBuf,
    book: TierBook,
    standing: StandingAnswers,
    log: ApprovalLog,
}

/// The approvals stores slot: `None` until the first
/// approvals call loads the stores from disk.
static STORES: OnceLock<Mutex<Option<ApprovalsStores>>> = OnceLock::new();

/// Lock the stores slot. A poisoned lock still yields its
/// contents; one bad approvals call must not wedge the rest.
fn stores_lock() -> std::sync::MutexGuard<'static, Option<ApprovalsStores>> {
    STORES
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Load the three stores from `files_dir`, writing every
/// load note to the diagnostic log.
fn load_stores(files_dir: PathBuf) -> ApprovalsStores {
    let tiers = tier_store::load(&files_dir.join(TIERS_FILE));
    for note in &tiers.notes {
        state::diag_log(note);
    }
    let standing = standing_store::load(&files_dir.join(STANDING_FILE));
    for note in &standing.notes {
        state::diag_log(note);
    }
    let log = approval_log_store::load(&files_dir.join(LOG_FILE));
    for note in &log.notes {
        state::diag_log(note);
    }
    ApprovalsStores {
        files_dir,
        book: tiers.book,
        standing: standing.answers,
        log: log.log,
    }
}

/// Run `f` against the cached stores, loading them from
/// the app files dir on first use. Returns `None` when
/// setup has not run, so no files dir is known; callers
/// then answer with empty stores or a plain refusal,
/// never a panic.
fn with_stores<R>(f: impl FnOnce(&mut ApprovalsStores) -> R) -> Option<R> {
    let files_dir = state::with_state(|s| s.files_dir.clone())?;
    let mut guard = stores_lock();
    let needs_load = match guard.as_ref() {
        Some(stores) => stores.files_dir != files_dir,
        None => true,
    };
    if needs_load {
        *guard = Some(load_stores(files_dir));
    }
    let stores = guard.as_mut().expect("stores loaded above");
    Some(f(stores))
}

/// The current tier book (bundled floor and tables plus
/// the persisted overrides), cloned out of the cache. An
/// empty book when setup has not run.
pub(crate) fn tier_book() -> TierBook {
    with_stores(|stores| stores.book.clone()).unwrap_or_default()
}

/// The current standing answers, cloned out of the cache.
/// Empty when setup has not run.
pub(crate) fn standing_answers() -> StandingAnswers {
    with_stores(|stores| stores.standing.clone()).unwrap_or_default()
}

/// Persist one standing answer the agent session emitted:
/// add it to the cached store (an answer with the same id
/// replaces the old one, per pa-approvals) and save the
/// standing store file. A failed save is logged in plain
/// words; the answer still lives in the cache for this
/// process.
pub(crate) fn persist_standing_update(answer: StandingAnswer) {
    let tool = answer.tool.clone();
    let saved = with_stores(|stores| {
        stores.standing.add(answer);
        let (ok, notes) =
            standing_store::save(&stores.files_dir.join(STANDING_FILE), &stores.standing);
        for note in &notes {
            state::diag_log(note);
        }
        ok
    });
    match saved {
        Some(true) => state::diag_log(&format!(
            "approvals: standing answer for the tool {tool} saved"
        )),
        _ => state::diag_log(&format!(
            "approvals: standing answer for the tool {tool} could not be written to its store"
        )),
    }
}

/// Append one approval record to the persisted approval
/// log and save the log file. Used by the GitHub write
/// tools' approval hook, so every granted write approval
/// is on the audit record. A failed save is logged in
/// plain words; the record still lives in the cache.
pub(crate) fn record_approval(record: &pa_approvals::ApprovalRecord) {
    let tool = record.tool.clone();
    let saved = with_stores(|stores| {
        stores.log.append(record.clone());
        let (ok, notes) = approval_log_store::save(&stores.files_dir.join(LOG_FILE), &stores.log);
        for note in &notes {
            state::diag_log(note);
        }
        ok
    });
    if saved != Some(true) {
        state::diag_log(&format!(
            "approvals: the approval record for the tool {tool} could not be written to the approval log"
        ));
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeApprovalsJson()`: the approvals settings as one
/// JSON object, read from the live settings: the master
/// switch, the rung, the auto-continue switch, the ask
/// expiry, the per-request action cap, the action-once
/// switch, the GitHub write tools switch, and the
/// pending-approval notification switch (0.36.143).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeApprovalsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "approvals_enabled": settings.approvals_enabled,
        "rung": settings.approval_rung,
        "auto_continue": settings.approval_auto_continue,
        "expiry_secs": settings.approval_confirm_expiry_secs,
        "max_action_tools": settings.approval_max_action_tools_per_request,
        "action_once": settings.approval_action_once_per_request,
        "github_write_tools_enabled": settings.github_write_tools_enabled,
        "approval_notify": settings.approval_notify_enabled,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Read one optional bool field out of a save object.
/// `Err(())` when the field is present but not a bool.
fn save_bool(parsed: &serde_json::Value, key: &str) -> Result<Option<bool>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => value.as_bool().map(Some).ok_or(()),
    }
}

/// Read one optional unsigned field out of a save object.
/// `Err(())` when the field is present but not an unsigned
/// number that fits the target width.
fn save_u64(parsed: &serde_json::Value, key: &str) -> Result<Option<u64>, ()> {
    match parsed.get(key) {
        None => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or(()),
    }
}

/// `nativeSaveApprovalsJson(String json)`: apply a partial
/// approvals settings object (any subset of the
/// `nativeApprovalsJson` fields) to the current settings
/// and persist them through the same store path the tool
/// settings use (`files_dir/settings.json`). A field of
/// the wrong type, or bad JSON, returns false with a diag
/// line and changes nothing; a successful save returns
/// true.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveApprovalsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("approvals: settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    // Validate everything before touching the settings, so
    // a refused save changes nothing.
    let enabled = match save_bool(&parsed, "approvals_enabled") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log("approvals: settings save refused, approvals_enabled was not a bool");
            return JNI_FALSE;
        }
    };
    let rung = match save_u64(&parsed, "rung") {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log("approvals: settings save refused, rung was not a number");
            return JNI_FALSE;
        }
    };
    if parsed.get("rung").is_some() && rung.is_none() {
        state::diag_log("approvals: settings save refused, rung was out of range");
        return JNI_FALSE;
    }
    let auto_continue = match save_bool(&parsed, "auto_continue") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log("approvals: settings save refused, auto_continue was not a bool");
            return JNI_FALSE;
        }
    };
    let expiry_secs = match save_u64(&parsed, "expiry_secs") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log("approvals: settings save refused, expiry_secs was not a number");
            return JNI_FALSE;
        }
    };
    let max_action_tools = match save_u64(&parsed, "max_action_tools") {
        Ok(value) => value.and_then(|v| u32::try_from(v).ok()),
        Err(()) => {
            state::diag_log("approvals: settings save refused, max_action_tools was not a number");
            return JNI_FALSE;
        }
    };
    if parsed.get("max_action_tools").is_some() && max_action_tools.is_none() {
        state::diag_log("approvals: settings save refused, max_action_tools was out of range");
        return JNI_FALSE;
    }
    let action_once = match save_bool(&parsed, "action_once") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log("approvals: settings save refused, action_once was not a bool");
            return JNI_FALSE;
        }
    };
    let github_writes = match save_bool(&parsed, "github_write_tools_enabled") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log(
                "approvals: settings save refused, github_write_tools_enabled was not a bool",
            );
            return JNI_FALSE;
        }
    };
    let approval_notify = match save_bool(&parsed, "approval_notify") {
        Ok(value) => value,
        Err(()) => {
            state::diag_log("approvals: settings save refused, approval_notify was not a bool");
            return JNI_FALSE;
        }
    };
    let saved = state::with_state(|state| {
        if let Some(flag) = enabled {
            state.settings.approvals_enabled = flag;
        }
        if let Some(value) = rung {
            state.settings.approval_rung = value;
        }
        if let Some(flag) = auto_continue {
            state.settings.approval_auto_continue = flag;
        }
        if let Some(value) = expiry_secs {
            state.settings.approval_confirm_expiry_secs = value;
        }
        if let Some(value) = max_action_tools {
            state.settings.approval_max_action_tools_per_request = value;
        }
        if let Some(flag) = action_once {
            state.settings.approval_action_once_per_request = flag;
        }
        if let Some(flag) = github_writes {
            state.settings.github_write_tools_enabled = flag;
        }
        if let Some(flag) = approval_notify {
            state.settings.approval_notify_enabled = flag;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("approvals: settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log("approvals: settings save failed, the settings could not be written");
            JNI_FALSE
        }
    }
}

/// `nativeApprovalsStateJson()`: the approvals state the
/// tiers screen renders: the bundled floor packages, the
/// plain-words floor refusal text, David's tier overrides
/// as `{"package","tier"}` rows, and the standing answers,
/// all from the persisted stores.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeApprovalsStateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let (overrides, standing) = with_stores(|stores| {
        let overrides: Vec<serde_json::Value> = stores
            .book
            .overrides()
            .iter()
            .map(|(package, tier)| serde_json::json!({ "package": package, "tier": tier.as_str() }))
            .collect();
        // The standing rows in the shape the screen renders:
        // id, tool, app (empty when the answer is scoped to
        // the tool alone), recipient, the decision word, and
        // the expiry as a plain UTC line (empty when the
        // answer never expires).
        let standing: Vec<serde_json::Value> = stores
            .standing
            .list()
            .iter()
            .map(|answer| {
                serde_json::json!({
                    "id": answer.id,
                    "tool": answer.tool,
                    "app": answer.app_package.clone().unwrap_or_default(),
                    "recipient": answer.recipient,
                    "decision": answer.decision.as_str(),
                    "expires": answer
                        .expires_at_unix
                        .map(format_unix_utc)
                        .unwrap_or_default(),
                })
            })
            .collect();
        (overrides, standing)
    })
    .unwrap_or_else(|| (Vec::new(), Vec::new()));
    let json = serde_json::json!({
        "floor": FLOOR_PACKAGES,
        "floor_note": FLOOR_NOTE,
        "overrides": overrides,
        "standing": standing,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeClassifyAppsJson(String packagesJson)`: an array
/// of package names in, an array of `{"package","tier"}`
/// rows out, one per package in input order, classified by
/// a tier book built from the bundled floor plus the
/// persisted overrides. Each app is classified with no
/// host category (`AppRef` category None); the crate's
/// keyword category table still applies to the package
/// name's segments. Bad JSON answers an empty array.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeClassifyAppsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    packages_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &packages_json);
    let packages: Vec<String> = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let book = tier_book();
    let classified: Vec<serde_json::Value> = packages
        .iter()
        .map(|package| {
            let tier = book.tier_of(&pa_approvals::AppRef::new(package.clone()));
            serde_json::json!({ "package": package, "tier": tier.as_str() })
        })
        .collect();
    string_to_jstring(&mut env, &serde_json::Value::Array(classified).to_string())
}

/// Format a unix timestamp as `YYYY-MM-DD HH:MM UTC`, for
/// the standing answer expiry line. The civil-from-days
/// conversion is Howard Hinnant's, the inverse of the
/// days-from-civil the chat tools crate uses.
fn format_unix_utc(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let (hour, minute) = (secs / 3600, (secs % 3600) / 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

/// The plain result of one approvals command: whether it
/// landed, and the note in plain words.
fn command_result(ok: bool, note: impl Into<String>) -> String {
    serde_json::json!({ "ok": ok, "note": note.into() }).to_string()
}

/// `nativeApprovalsCommand(String commandJson)`: run one
/// approvals mutation and return `{"ok","note"}` with the
/// note in plain words. The command word rides in the
/// `cmd` field (an `op` field is read as a fallback). The
/// commands:
///
/// - `{"cmd":"set_override","package":..,"tier":..}`
///   records David's tier for a package through
///   `TierBook::set_override` itself, which refuses floor
///   packages in plain words; the Java side's say-so (a
///   `credential_ok` flag rides along from the shell's
///   device credential check) is never what protects the
///   floor, and this wire does not consult it.
/// - `{"cmd":"clear_override","package":..}` drops one
///   override.
/// - `{"cmd":"revoke_standing","id":..}` revokes one
///   standing answer by id.
///
/// Every mutation that lands persists its store before
/// answering. An unknown op or bad JSON answers ok false
/// with the reason.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeApprovalsCommand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    command_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &command_json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("approvals: command refused, the JSON did not parse");
            return string_to_jstring(
                &mut env,
                &command_result(false, "The command could not be read, so nothing changed."),
            );
        }
    };
    let op = parsed
        .get("cmd")
        .or_else(|| parsed.get("op"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let result = match op {
        "set_override" => command_set_override(&parsed),
        "clear_override" => command_clear_override(&parsed),
        "revoke_standing" => command_revoke_standing(&parsed),
        _ => command_result(
            false,
            "That approvals command is not one this app understands, so nothing changed.",
        ),
    };
    string_to_jstring(&mut env, &result)
}

/// The `set_override` command. The floor refusal comes
/// from `TierBook::set_override` itself, verbatim.
fn command_set_override(parsed: &serde_json::Value) -> String {
    let Some(package) = parsed.get("package").and_then(|value| value.as_str()) else {
        return command_result(false, "The command named no package, so nothing changed.");
    };
    let Some(tier_word) = parsed.get("tier").and_then(|value| value.as_str()) else {
        return command_result(false, "The command named no tier, so nothing changed.");
    };
    let Some(tier) = Tier::from_word(tier_word) else {
        return command_result(
            false,
            format!("{tier_word:?} is not a tier word, so nothing changed."),
        );
    };
    let package = package.to_owned();
    let outcome = with_stores(|stores| match stores.book.set_override(&package, tier) {
        Err(reason) => (false, reason, false),
        Ok(()) => {
            let (saved, notes) = tier_store::save(&stores.files_dir.join(TIERS_FILE), &stores.book);
            for note in &notes {
                state::diag_log(note);
            }
            if saved {
                (
                        true,
                        format!(
                            "{package} is now tiered as {} by your override. That decision is recorded and you can undo it here.",
                            tier.as_str()
                        ),
                        true,
                    )
            } else {
                (
                    false,
                    "The override could not be written to its store, so it was not kept."
                        .to_owned(),
                    false,
                )
            }
        }
    });
    match outcome {
        Some((ok, note, _)) => {
            if ok {
                state::diag_log(&format!(
                    "approvals: tier override set for {package} to {}",
                    tier.as_str()
                ));
            }
            command_result(ok, note)
        }
        None => command_result(false, "The app is not set up yet, so nothing changed."),
    }
}

/// The `clear_override` command.
fn command_clear_override(parsed: &serde_json::Value) -> String {
    let Some(package) = parsed.get("package").and_then(|value| value.as_str()) else {
        return command_result(false, "The command named no package, so nothing changed.");
    };
    let package = package.to_owned();
    let outcome = with_stores(|stores| {
        if !stores.book.clear_override(&package) {
            return (
                false,
                format!("{package} has no override to clear, so nothing changed."),
            );
        }
        let (saved, notes) = tier_store::save(&stores.files_dir.join(TIERS_FILE), &stores.book);
        for note in &notes {
            state::diag_log(note);
        }
        if saved {
            (
                true,
                format!(
                    "The override for {package} is cleared. The app is tiered by the bundled lists again."
                ),
            )
        } else {
            (
                false,
                "The override could not be written to its store, so it was not kept.".to_owned(),
            )
        }
    });
    match outcome {
        Some((ok, note)) => {
            if ok {
                state::diag_log(&format!("approvals: tier override cleared for {package}"));
            }
            command_result(ok, note)
        }
        None => command_result(false, "The app is not set up yet, so nothing changed."),
    }
}

/// The `revoke_standing` command.
fn command_revoke_standing(parsed: &serde_json::Value) -> String {
    let Some(id) = parsed.get("id").and_then(|value| value.as_str()) else {
        return command_result(
            false,
            "The command named no standing answer, so nothing changed.",
        );
    };
    let id = id.to_owned();
    let outcome = with_stores(|stores| {
        if !stores.standing.revoke(&id) {
            return (
                false,
                "That standing answer is not in the store, so nothing changed.".to_owned(),
            );
        }
        let (saved, notes) =
            standing_store::save(&stores.files_dir.join(STANDING_FILE), &stores.standing);
        for note in &notes {
            state::diag_log(note);
        }
        if saved {
            (
                true,
                "That standing answer is revoked. The app will ask again next time.".to_owned(),
            )
        } else {
            (
                false,
                "The standing answers could not be written to their store, so the revoke was not kept."
                    .to_owned(),
            )
        }
    });
    match outcome {
        Some((ok, note)) => {
            if ok {
                state::diag_log("approvals: one standing answer revoked");
            }
            command_result(ok, note)
        }
        None => command_result(false, "The app is not set up yet, so nothing changed."),
    }
}
