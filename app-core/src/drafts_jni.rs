//! The drafts `Core` JNI exports (Phase 21 step 4):
//! the drafts list read and the drafts command wire
//! declared in `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire over pa-drafts
//! (module 29-drafts, which owns the behavior) and
//! pa-approvals (module 12-approvals, which owns the
//! ladder). The store is one JSON file rooted under
//! the app files dir, loaded lazily and cached in a
//! slot beside the approvals stores, with every load
//! and save note written to the diagnostic log.
//!
//! Approval of a draft runs only through pa-drafts'
//! `begin_approval`, which runs pa-approvals `decide`:
//! there is no path from this wire to a send that
//! skips core/12-approvals. When the ladder allows:
//!
//! - A forge write draft executes here, through the
//!   same GitHub tool registry a live run uses, with
//!   the two-stage grant noted through that registry's
//!   own approval hook (which also appends the
//!   approval record), using the token the shell
//!   passes in from its vault. The token never reaches
//!   a diagnostic line or a result string.
//! - A chat tool draft answers `ready` with the tool
//!   and its arguments: the shell runs that same call
//!   through its Java tool host (the host that prepared
//!   it), then calls the `finish` command with the
//!   result, which marks the draft executed or stale.
//!   The ladder is not asked again in between.
//!
//! A user decision given at an ask is appended to the
//! persisted approval log through the approvals wire,
//! so the log shows the decision for a draft approval
//! the same way it shows one for a live ask. The one
//! exception is the forge path above, whose registry
//! hook appends its own record; this wire does not
//! append a second one there.
//!
//! Telemetry: every command result carries `events`,
//! the pa-drafts event names for the shell to pulse
//! through the existing Beacon path (`Core.nativePulse`).
//! Event names and diag notes only, never draft
//! content, never a target, never a token.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::ToolRegistry;
use pa_approvals::{ApprovalsConfig, Decision, Rung};
use pa_drafts::{ApproveOutcome, BeginOutcome, DraftLimits, DraftStore, HoldReason};

use crate::approvals_jni;
use crate::github_jni::GithubToolRegistry;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The drafts store file, under the app files dir.
const DRAFTS_FILE: &str = "drafts.json";

/// The drafts store in memory, plus the files dir it
/// was loaded from.
struct DraftsSlot {
    files_dir: PathBuf,
    store: DraftStore,
}

/// The drafts store slot: `None` until the first
/// drafts call loads the store from disk.
static SLOT: OnceLock<Mutex<Option<DraftsSlot>>> = OnceLock::new();

/// Lock the drafts slot. A poisoned lock still yields
/// its contents.
fn slot_lock() -> std::sync::MutexGuard<'static, Option<DraftsSlot>> {
    SLOT.get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Run `f` against the cached store, loading it from
/// the app files dir on first use. Returns `None` when
/// setup has not run.
fn with_store<R>(f: impl FnOnce(&mut DraftStore, &PathBuf) -> R) -> Option<R> {
    let files_dir = state::with_state(|s| s.files_dir.clone())?;
    let mut guard = slot_lock();
    let needs_load = match guard.as_ref() {
        Some(slot) => slot.files_dir != files_dir,
        None => true,
    };
    if needs_load {
        let loaded = pa_drafts::load(&files_dir.join(DRAFTS_FILE));
        for note in &loaded.notes {
            state::diag_log(note);
        }
        *guard = Some(DraftsSlot {
            files_dir,
            store: loaded.store,
        });
    }
    let slot = guard.as_mut().expect("slot loaded above");
    Some(f(&mut slot.store, &slot.files_dir.clone()))
}

/// Save the cached store after a mutation. Returns
/// whether the file landed; failures are logged.
fn save_store(store: &DraftStore, files_dir: &std::path::Path) -> bool {
    let (ok, notes) = pa_drafts::save(&files_dir.join(DRAFTS_FILE), store);
    for note in &notes {
        state::diag_log(note);
    }
    if !ok {
        state::diag_log("drafts: the drafts store could not be written");
    }
    ok
}

/// The drafts limits from the live settings.
fn limits() -> DraftLimits {
    let settings = state::settings_or_default();
    DraftLimits {
        max_open: settings.drafts_max_open as usize,
        content_max_chars: settings.drafts_content_max_chars as usize,
    }
}

/// Whether the drafts switch is on in settings.
fn enabled() -> bool {
    state::settings_or_default().drafts_enabled
}

/// One draft as the JSON the shell renders.
fn draft_json(draft: &pa_drafts::Draft, preview_chars: usize) -> serde_json::Value {
    serde_json::json!({
        "id": draft.id,
        "kind": draft.kind.as_str(),
        "tool": draft.tool,
        "arguments": draft.arguments,
        "content": draft.content,
        "target": draft.target,
        "subject": draft.subject,
        "pal_id": draft.pal_id,
        "pal_name": draft.pal_name,
        "run_id": draft.run_id,
        "hold_reason": draft.hold_reason.as_str(),
        "created_at_unix": draft.created_at_unix,
        "status": draft.status.as_str(),
        "discarded_by": draft.discarded_by,
        "discarded_at_unix": draft.discarded_at_unix,
        "executed_at_unix": draft.executed_at_unix,
        "failure_note": draft.failure_note,
        "failed_at_unix": draft.failed_at_unix,
        "list_line": draft.list_line(preview_chars),
    })
}

/// Emit a report's events to the diagnostic log and
/// collect their names for the result's `events`
/// field, which the shell pulses.
fn emit_events(events: &[(String, String)]) -> Vec<String> {
    let mut names = Vec::new();
    for (name, note) in events {
        state::diag_log(note);
        names.push(name.clone());
    }
    names
}

/// `nativeDraftsJson()`: the drafts surface read: the
/// switch, the list label, the empty text, the open
/// count, and every draft (open first in list order,
/// then the closed records), from the persisted store.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDraftsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let preview = settings.drafts_preview_chars as usize;
    let (open_count, drafts) = with_store(|store, _| {
        let mut rows: Vec<serde_json::Value> = store
            .open()
            .iter()
            .map(|draft| draft_json(draft, preview))
            .collect();
        let mut closed: Vec<serde_json::Value> = store
            .all()
            .iter()
            .filter(|draft| !draft.status.is_open())
            .rev()
            .map(|draft| draft_json(draft, preview))
            .collect();
        rows.append(&mut closed);
        (store.open_count(), rows)
    })
    .unwrap_or((0, Vec::new()));
    let json = serde_json::json!({
        "enabled": settings.drafts_enabled,
        "label": settings.drafts_list_label,
        "empty_text": settings.drafts_empty_text,
        "preview_chars": settings.drafts_preview_chars,
        "open_count": open_count,
        "drafts": drafts,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// The plain result of one drafts command.
fn command_result(ok: bool, note: impl Into<String>, events: Vec<String>) -> String {
    serde_json::json!({
        "ok": ok,
        "note": note.into(),
        "events": events,
    })
    .to_string()
}

/// `nativeDraftsCommand(String commandJson)`: run one
/// drafts command and return its result JSON. The
/// commands:
///
/// - `{"cmd":"hold","tool":..,"arguments":{..},
///   "reason":"refused|expired|deferred|prepared",
///   "pal_id":..,"pal_name":..,"run_id":..,
///   "at_unix":..}` holds a prepared action whose ask
///   was refused, expired, or deferred. Result carries
///   the new draft `id`.
/// - `{"cmd":"edit","id":..,"content":..,
///   "subject":..}` edits an open draft.
/// - `{"cmd":"discard","id":..,"at_unix":..}` discards
///   an open draft, recorded as discarded by the user
///   with the time. Final.
/// - `{"cmd":"approve","id":..,"at_unix":..,
///   "decision":"allow|deny" (only when a prior
///   approve answered needs_answer and the user has
///   now answered its prompt),
///   "github_token":.. (forge drafts only, from the
///   shell's vault)}` runs the approvals ladder. The
///   result's `outcome` is one of `executed`,
///   `needs_answer` (with a `prompt` object for the
///   shell's approval prompt), `ready` (with `tool`
///   and `arguments`: the shell runs the chat tool
///   call, then finishes), `refused`, `failed`, or
///   `closed`.
/// - `{"cmd":"finish","id":..,"at_unix":..,
///   "ok":bool,"result":..}` records the shell's
///   execution of a `ready` draft: executed on ok,
///   kept and marked stale with the result text on
///   failure.
///
/// Bad JSON or an unknown command answers ok false
/// with the reason, and changes nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDraftsCommand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    command_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &command_json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("drafts: command refused, the JSON did not parse");
            return string_to_jstring(
                &mut env,
                &command_result(
                    false,
                    "The command could not be read, so nothing changed.",
                    Vec::new(),
                ),
            );
        }
    };
    let op = parsed
        .get("cmd")
        .or_else(|| parsed.get("op"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let result = match op {
        "hold" => command_hold(&parsed),
        "edit" => command_edit(&parsed),
        "discard" => command_discard(&parsed),
        "approve" => command_approve(&parsed),
        "finish" => command_finish(&parsed),
        _ => command_result(
            false,
            "That drafts command is not one this app understands, so nothing changed.",
            Vec::new(),
        ),
    };
    string_to_jstring(&mut env, &result)
}

/// Read one string field, empty when absent.
fn field_str(parsed: &serde_json::Value, key: &str) -> String {
    parsed
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_owned()
}

/// Read one unix time field, zero when absent.
fn field_unix(parsed: &serde_json::Value, key: &str) -> i64 {
    parsed
        .get(key)
        .and_then(|value| value.as_i64())
        .unwrap_or(0)
}

/// The `hold` command.
fn command_hold(parsed: &serde_json::Value) -> String {
    if !enabled() {
        return command_result(
            false,
            "Drafts are switched off in settings, so nothing was held.",
            Vec::new(),
        );
    }
    let tool = field_str(parsed, "tool");
    if tool.is_empty() {
        return command_result(
            false,
            "The hold named no tool, so nothing was held.",
            Vec::new(),
        );
    }
    let Some(reason) = HoldReason::from_decision_word(&field_str(parsed, "reason")) else {
        return command_result(
            false,
            "The hold named no known reason, so nothing was held.",
            Vec::new(),
        );
    };
    let arguments = parsed
        .get("arguments")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let outcome = with_store(|store, files_dir| {
        let held = store.hold_from_ask(
            &tool,
            &arguments,
            reason,
            &field_str(parsed, "pal_id"),
            &field_str(parsed, "pal_name"),
            &field_str(parsed, "run_id"),
            field_unix(parsed, "at_unix"),
            limits(),
        );
        match held {
            Ok(id) => {
                if save_store(store, files_dir) {
                    (true, id, String::new())
                } else {
                    (
                        false,
                        id,
                        "The draft could not be written to its store, so it was not kept."
                            .to_owned(),
                    )
                }
            }
            Err(note) => (false, String::new(), note),
        }
    });
    match outcome {
        Some((true, id, _)) => {
            state::diag_log(&format!(
                "drafts: one draft held from a {} ask for the tool {tool}",
                reason.as_str()
            ));
            serde_json::json!({
                "ok": true,
                "note": "The prepared work is held as a draft.",
                "id": id,
                "events": ["draft_held"],
            })
            .to_string()
        }
        Some((false, _, note)) => command_result(false, note, Vec::new()),
        None => command_result(
            false,
            "The app is not set up yet, so nothing was held.",
            Vec::new(),
        ),
    }
}

/// The `edit` command.
fn command_edit(parsed: &serde_json::Value) -> String {
    let id = field_str(parsed, "id");
    let content = field_str(parsed, "content");
    let subject = parsed
        .get("subject")
        .and_then(|value| value.as_str())
        .map(str::to_owned);
    let outcome = with_store(|store, files_dir| {
        match store.edit(&id, &content, subject.as_deref(), limits()) {
            Ok(()) => {
                if save_store(store, files_dir) {
                    (true, String::new())
                } else {
                    (
                        false,
                        "The edit could not be written to its store, so it was not kept."
                            .to_owned(),
                    )
                }
            }
            Err(note) => (false, note),
        }
    });
    match outcome {
        Some((true, _)) => {
            state::diag_log(&format!("drafts: {id} edited"));
            serde_json::json!({
                "ok": true,
                "note": "The draft now carries your edited words.",
                "events": ["draft_edited"],
            })
            .to_string()
        }
        Some((false, note)) => command_result(false, note, Vec::new()),
        None => command_result(
            false,
            "The app is not set up yet, so nothing changed.",
            Vec::new(),
        ),
    }
}

/// The `discard` command.
fn command_discard(parsed: &serde_json::Value) -> String {
    let id = field_str(parsed, "id");
    let at_unix = field_unix(parsed, "at_unix");
    let outcome = with_store(|store, files_dir| match store.discard(&id, at_unix) {
        Ok(()) => {
            if save_store(store, files_dir) {
                (true, String::new())
            } else {
                (
                    false,
                    "The discard could not be written to its store, so it was not kept.".to_owned(),
                )
            }
        }
        Err(note) => (false, note),
    });
    match outcome {
        Some((true, _)) => {
            state::diag_log(&format!("drafts: {id} discarded by the user at {at_unix}"));
            serde_json::json!({
                "ok": true,
                "note": "The draft is discarded. That is final, and the record says you discarded it.",
                "events": ["draft_discarded"],
            })
            .to_string()
        }
        Some((false, note)) => command_result(false, note, Vec::new()),
        None => command_result(
            false,
            "The app is not set up yet, so nothing changed.",
            Vec::new(),
        ),
    }
}

/// The `approve` command: the ladder first, then the
/// execution shape for the draft's family.
fn command_approve(parsed: &serde_json::Value) -> String {
    let id = field_str(parsed, "id");
    let at_unix = field_unix(parsed, "at_unix");
    let user_decision = match parsed.get("decision").and_then(|v| v.as_str()) {
        Some("allow") => Some(Decision::Allow),
        Some("deny") => Some(Decision::Deny),
        _ => None,
    };
    let settings = state::settings_or_default();
    let config = ApprovalsConfig {
        rung: Rung::from_u32(settings.approval_rung),
        auto_continue: settings.approval_auto_continue,
        expiry_secs: settings.approval_confirm_expiry_secs,
    };
    let book = approvals_jni::tier_book();
    let standing = approvals_jni::standing_answers();
    // Begin against a snapshot of the store state the
    // ladder needs: the draft itself. The store is
    // re-entered for the finish, so no lock is held
    // across a network or shell execution.
    let begin = with_store(|store, _| {
        pa_drafts::begin_approval(
            store,
            &id,
            &config,
            &book,
            &standing,
            user_decision,
            at_unix,
        )
    });
    let Some(begin) = begin else {
        return command_result(
            false,
            "The app is not set up yet, so nothing ran.",
            Vec::new(),
        );
    };
    let mut events = emit_events(&begin.events);
    // A user decision at an ask goes on the approval
    // log, except on the forge path, whose registry
    // hook records its own approval when it executes.
    let draft_tool = with_store(|store, _| store.get(&id).map(|draft| draft.tool.clone()))
        .flatten()
        .unwrap_or_default();
    let is_forge = pa_drafts::DraftKind::for_tool(&draft_tool) == pa_drafts::DraftKind::ForgeWrite;
    if let Some(record) = &begin.record {
        // The forge registry's approval hook appends
        // its own record when it notes the two-stage
        // grant, but only when the write tools are
        // enabled in settings (the registry is built
        // without a write runner otherwise, and its
        // hook then records nothing). Skip this wire's
        // record only in that case, so the decision
        // lands in the approval log exactly once.
        let hook_records = is_forge
            && record.decision == Decision::Allow
            && state::settings_or_default().github_write_tools_enabled;
        if !hook_records {
            approvals_jni::record_approval(record);
        }
    }
    match begin.outcome {
        BeginOutcome::NeedsAnswer { prompt } => serde_json::json!({
            "ok": true,
            "outcome": "needs_answer",
            "note": "The approvals ladder is asking first. Nothing has run.",
            "prompt": {
                "title": prompt.title,
                "what": prompt.what,
                "app_label": prompt.app_label,
                "changes": prompt.changes,
                "may_auto_continue": prompt.may_auto_continue,
                "standing_offered": prompt.standing_offered,
            },
            "expires_secs": prompt.expires_secs,
            "events": events,
        })
        .to_string(),
        BeginOutcome::Refused { reason } => serde_json::json!({
            "ok": false,
            "outcome": "refused",
            "note": reason,
            "events": events,
        })
        .to_string(),
        BeginOutcome::Closed { reason } => serde_json::json!({
            "ok": false,
            "outcome": "closed",
            "note": reason,
            "events": events,
        })
        .to_string(),
        BeginOutcome::Allowed => {
            if is_forge {
                let token = parsed
                    .get("github_token")
                    .and_then(|value| value.as_str())
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned);
                let result = execute_forge(&id, token, config.rung.as_u32(), at_unix);
                finish_and_report(&id, result, at_unix, &mut events)
            } else {
                // The preparing call lives in the shell:
                // hand the tool and its arguments back so
                // the shell runs that same call through
                // its tool host, then finishes.
                let payload = with_store(|store, _| {
                    store.get(&id).map(|draft| {
                        serde_json::json!({
                            "ok": true,
                            "outcome": "ready",
                            "note": "Approved through the approvals path. Running the prepared call now.",
                            "tool": draft.tool,
                            "arguments": draft.arguments,
                            "events": events.clone(),
                        })
                        .to_string()
                    })
                });
                payload.flatten().unwrap_or_else(|| {
                    command_result(false, "That draft is gone, so nothing ran.", events)
                })
            }
        }
    }
}

/// Execute one forge write draft through the GitHub
/// tool registry, the same registry a live run uses:
/// the two-stage grant is noted through the registry's
/// approval hook first (that hook also appends the
/// approval record), then the staged call runs.
fn execute_forge(
    id: &str,
    token: Option<String>,
    rung: u32,
    at_unix: i64,
) -> Result<String, String> {
    let draft = with_store(|store, _| store.get(id).cloned())
        .flatten()
        .ok_or_else(|| "That draft is gone, so nothing ran.".to_owned())?;
    let settings = state::settings_or_default();
    let registry = GithubToolRegistry::new(&settings, token);
    registry.note_tool_approval(&draft.tool, &draft.arguments, rung, at_unix);
    let outcome = registry.lookup(&draft.tool, &draft.arguments);
    if outcome.is_error {
        Err(outcome.text)
    } else {
        Ok(outcome.text)
    }
}

/// Finish an execution and shape its result JSON.
fn finish_and_report(
    id: &str,
    result: Result<String, String>,
    at_unix: i64,
    events: &mut Vec<String>,
) -> String {
    let finished = with_store(|store, files_dir| {
        let (outcome, finish_events) = pa_drafts::finish_execution(store, id, result, at_unix);
        let saved = save_store(store, files_dir);
        (outcome, finish_events, saved)
    });
    let Some((outcome, finish_events, saved)) = finished else {
        return command_result(
            false,
            "The app is not set up yet, so nothing ran.",
            Vec::new(),
        );
    };
    events.extend(emit_events(&finish_events));
    if !saved {
        state::diag_log("drafts: the execution result could not be written to the store");
    }
    match outcome {
        ApproveOutcome::Executed { result } => serde_json::json!({
            "ok": true,
            "outcome": "executed",
            "note": result,
            "events": events,
        })
        .to_string(),
        ApproveOutcome::Failed { note } => serde_json::json!({
            "ok": false,
            "outcome": "failed",
            "note": format!("It did not go through: {note} The draft is kept, marked with what failed."),
            "events": events,
        })
        .to_string(),
        _ => command_result(false, "The execution did not finish.", events.clone()),
    }
}

/// The `finish` command: the shell ran a `ready`
/// draft's preparing call and reports how it landed.
fn command_finish(parsed: &serde_json::Value) -> String {
    let id = field_str(parsed, "id");
    let at_unix = field_unix(parsed, "at_unix");
    let ok = parsed
        .get("ok")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let text = field_str(parsed, "result");
    let result = if ok {
        Ok(if text.is_empty() {
            "The prepared call ran.".to_owned()
        } else {
            text
        })
    } else {
        Err(if text.is_empty() {
            "The prepared call could not run.".to_owned()
        } else {
            text
        })
    };
    let mut events = Vec::new();
    finish_and_report(&id, result, at_unix, &mut events)
}
