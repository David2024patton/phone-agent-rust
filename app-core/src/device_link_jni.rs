//! The device link `Core` JNI exports (Phase 14, the
//! connection release): the sheet read and the command
//! wire declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire over pa-device-link
//! (core/30-device-link, which owns the behavior). The
//! registry is one JSON file under the app files dir,
//! loaded lazily and cached in a slot beside the other
//! stores; lines live in the same slot, in memory only.
//!
//! Pairing material never crosses this wire in a
//! result, a diagnostic line, or an event: results
//! carry device ids, names, states, counts, and reason
//! names only. The pairing token stays inside the
//! pairing outcome in the core crate and is dropped
//! when the command returns; the line layer in this
//! build is the core state machine, and the transport
//! that would present the token to the computer side
//! is the recorded gap in DRIFT-0.36.121.
//!
//! The placement decision for `start_run` arrives as
//! command fields (`placement_allow`,
//! `placement_reason`) because the placement settings
//! module (0.36.120) had not landed when this wire was
//! built: the wire adapts those fields to the core
//! crate's PlacementGate trait, so the gate is still
//! asked on every frame and its refusal still stops
//! the run. The pre-gate lane replaces the field pair
//! with the landed placement module's own call; the
//! seam is recorded in DRIFT-0.36.121.
//!
//! Telemetry: every command result carries `events`,
//! the pa-device-link event names for the shell to
//! pulse through the existing Beacon path
//! (`Core.nativePulse`). Event names, counts, and
//! reason names only.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_device_link::line::{HandoffFailureSink, Line};
use pa_device_link::pairing;
use pa_device_link::registry::{sheet, Registry, SheetFilter};
use pa_device_link::runframe::{frame_run, JobMeta, PlacementGate};
use pa_device_link::LinkConfig;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The device registry store file, under the app
/// files dir.
const DEVICES_FILE: &str = "devices.json";

/// The link slot: registry, lines, and the files dir
/// they were loaded from.
struct LinkSlot {
    files_dir: PathBuf,
    registry: Registry,
    lines: HashMap<String, Line>,
    /// In-flight failures recorded by the most recent
    /// drop, as (run id, reason name) pairs the command
    /// result reports. Run ids are record ids, not
    /// content.
    last_failures: Vec<(String, String)>,
}

/// The link slot: `None` until the first device link
/// call loads the registry from disk.
static SLOT: OnceLock<Mutex<Option<LinkSlot>>> = OnceLock::new();

/// Lock the link slot. A poisoned lock still yields
/// its contents.
fn slot_lock() -> std::sync::MutexGuard<'static, Option<LinkSlot>> {
    SLOT.get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Run `f` against the cached slot, loading the
/// registry from the app files dir on first use.
/// Returns `None` when setup has not run.
fn with_slot<R>(f: impl FnOnce(&mut LinkSlot) -> R) -> Option<R> {
    let files_dir = state::with_state(|s| s.files_dir.clone())?;
    let mut guard = slot_lock();
    let needs_load = match guard.as_ref() {
        Some(slot) => slot.files_dir != files_dir,
        None => true,
    };
    if needs_load {
        let path = files_dir.join(DEVICES_FILE);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let (registry, note) = Registry::from_json(&text);
        if let Some(note) = note {
            state::diag_log(&format!("device_link: {note}"));
        }
        *guard = Some(LinkSlot {
            files_dir,
            registry,
            lines: HashMap::new(),
            last_failures: Vec::new(),
        });
    }
    let slot = guard.as_mut().expect("slot loaded above");
    Some(f(slot))
}

/// Save the registry after a mutation. Failures are
/// logged with names only.
fn save_registry(slot: &LinkSlot) -> bool {
    let path = slot.files_dir.join(DEVICES_FILE);
    match std::fs::write(&path, slot.registry.to_json()) {
        Ok(()) => true,
        Err(_) => {
            state::diag_log("device_link: the devices store could not be written");
            false
        }
    }
}

/// The link config from the live settings.
fn link_config() -> LinkConfig {
    let settings = state::settings_or_default();
    LinkConfig {
        enabled: settings.device_link_enabled,
        sheet_label: settings.device_link_sheet_label.clone(),
        all_label: settings.device_link_all_label.clone(),
        remote_label: settings.device_link_remote_label.clone(),
        empty_text: settings.device_link_empty_text.clone(),
        connect_label: settings.device_link_connect_label.clone(),
        pairing_hint: settings.device_link_pairing_hint.clone(),
        pairing_payload_max_chars: settings.device_link_pairing_payload_max_chars,
        device_name_max_chars: settings.device_link_device_name_max_chars,
        max_devices: settings.device_link_max_devices,
        reconnect_base_delay_ms: settings.device_link_reconnect_base_delay_ms,
        reconnect_max_delay_ms: settings.device_link_reconnect_max_delay_ms,
        reconnect_max_attempts: settings.device_link_reconnect_max_attempts,
        run_frame_label: settings.device_link_run_frame_label.clone(),
    }
}

/// The failure sink that records a drop's in-flight
/// failures into the slot for the command result.
struct SlotSink<'a> {
    failures: &'a mut Vec<(String, String)>,
}

impl HandoffFailureSink for SlotSink<'_> {
    fn fail_in_flight(&mut self, run_id: &str, reason_name: &str) {
        self.failures
            .push((run_id.to_owned(), reason_name.to_owned()));
    }
}

/// The placement gate as the wire receives it today:
/// the decision and its reason name, adapted to the
/// core trait so the frame still asks the gate.
struct WirePlacementGate {
    allow: bool,
    reason: &'static str,
}

impl PlacementGate for WirePlacementGate {
    fn allow_remote(&self, _job: &JobMeta) -> Result<(), &'static str> {
        if self.allow {
            Ok(())
        } else {
            Err(self.reason)
        }
    }
}

/// Map a wire reason word to a stable reason name. The
/// names are the landed placement vocabulary
/// (0.36.120's PolicyGate reason names, verified at
/// the pre-gate seam check); an unknown word falls
/// back to the generic refusal name rather than
/// inventing one.
fn placement_reason_name(word: &str) -> &'static str {
    match word {
        // The landed 0.36.120 PolicyGate vocabulary
        // (PlacementReason::name in pa-cloud-brain
        // placement.rs), verified at the pre-gate seam
        // check on 2026-12-27. These words pass through
        // unchanged so the frame carries the gate's own
        // reason name.
        "never_offload_class" => "never_offload_class",
        "manual_local" => "manual_local",
        "master_off" => "master_off",
        "pro_not_allowed" => "pro_not_allowed",
        "no_pro_context" => "no_pro_context",
        "too_large" => "too_large",
        "below_size_floor" => "below_size_floor",
        // The pre-landing plan word for the never
        // offload refusal, translated to the landed
        // name at this seam.
        "never_offload" => "never_offload_class",
        _ => "placement_refused",
    }
}

/// One string field of a command document, or empty.
fn field_str(doc: &serde_json::Value, name: &str) -> String {
    doc.get(name)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// One integer field of a command document, or 0.
fn field_i64(doc: &serde_json::Value, name: &str) -> i64 {
    doc.get(name)
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
}

/// One boolean field of a command document.
fn field_bool(doc: &serde_json::Value, name: &str) -> bool {
    doc.get(name)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

/// The sheet JSON for one filter and search text.
fn sheet_json(filter_word: &str, search: &str) -> String {
    let config = link_config();
    let settings = state::settings_or_default();
    let filter = if filter_word == "remote" {
        SheetFilter::Remote
    } else {
        SheetFilter::All
    };
    let view = with_slot(|slot| sheet(&config, &slot.registry, filter, search))
        .unwrap_or_else(|| sheet(&config, &Registry::default(), filter, search));
    serde_json::json!({
        "enabled": settings.device_link_enabled,
        "title": view.title,
        "pairing_hint": settings.device_link_pairing_hint,
        "shown": view.shown,
        "total": view.total,
        "rows": view.rows,
    })
    .to_string()
}

/// `nativeDeviceLinkSheetJson(String filter, String
/// search)`: the Devices sheet read: the switch, the
/// title, the pairing hint, counts, and the rows
/// (filters, devices with real states, the honest
/// empty row, one connect row).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeviceLinkSheetJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    filter: JString<'local>,
    search: JString<'local>,
) -> JString<'local> {
    let filter = jstring_to_string(&mut env, &filter);
    let search = jstring_to_string(&mut env, &search);
    string_to_jstring(&mut env, &sheet_json(&filter, &search))
}

/// The plain result of one device link command.
fn command_result(ok: bool, note: impl Into<String>, events: Vec<String>) -> String {
    serde_json::json!({
        "ok": ok,
        "note": note.into(),
        "events": events,
    })
    .to_string()
}

/// `nativeDeviceLinkCommand(String commandJson)`: run
/// one device link command and return its result JSON.
/// The commands:
///
/// - `{"cmd":"pair","payload":..}` gates and pairs one
///   scanned pairing payload. Refusals carry the gate's
///   plain words and reason name. The payload itself
///   never appears in the result or the diag log.
/// - `{"cmd":"remove","device_id":..}` removes a
///   paired computer and closes its line.
/// - `{"cmd":"line_open","device_id":..,"now_ms":..}`
///   opens the line state machine for a device.
/// - `{"cmd":"line_drop","device_id":..}` drops the
///   line: the device reads unreachable and every
///   in-flight run fails; the result carries the failed
///   run ids with their reason names.
/// - `{"cmd":"note_handoff","device_id":..,
///   "run_id":..}` and `{"cmd":"note_settled",...}`
///   track in-flight runs on an open line.
/// - `{"cmd":"reconnect_failed","device_id":..}` and
///   `{"cmd":"reconnected","device_id":..,"now_ms":..}`
///   drive the reconnect pacing.
/// - `{"cmd":"start_run","device_id":..,"run_id":..,
///   "thread_id":..,"rung":..,"size_class":..,
///   "pro_id":..,"classes":[..],"placement_allow":bool,
///   "placement_reason":..}` frames one run against a
///   paired computer through the placement gate seam.
///
/// Bad JSON or an unknown command answers ok false
/// with the reason, and changes nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeviceLinkCommand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    command_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &command_json);
    let doc: serde_json::Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => {
            return string_to_jstring(
                &mut env,
                &command_result(false, "That device command could not be read.", Vec::new()),
            )
        }
    };
    let config = link_config();
    let cmd = field_str(&doc, "cmd");
    let result = with_slot(|slot| -> String {
        match cmd.as_str() {
            "pair" => {
                let payload = field_str(&doc, "payload");
                match pairing::gate(&config, &payload) {
                    Ok(offer) => {
                        let device_id = offer.device_id.clone();
                        match slot.registry.pair(&config, &offer) {
                            Ok(()) => {
                                save_registry(slot);
                                state::diag_log(&format!(
                                    "device_link: paired device {device_id}; devices {}",
                                    slot.registry.count()
                                ));
                                serde_json::json!({
                                    "ok": true,
                                    "note": "Computer paired.",
                                    "device_id": device_id,
                                    "events": [pa_device_link::events::DEVICE_PAIRED],
                                })
                                .to_string()
                            }
                            Err(refusal) => {
                                state::diag_log(&format!(
                                    "device_link: pairing refused reason {}",
                                    refusal.name()
                                ));
                                command_result(
                                    false,
                                    refusal.plain(),
                                    vec![pa_device_link::events::PAIRING_REFUSED.to_owned()],
                                )
                            }
                        }
                    }
                    Err(refusal) => {
                        state::diag_log(&format!(
                            "device_link: pairing refused reason {}",
                            refusal.name()
                        ));
                        command_result(
                            false,
                            refusal.plain(),
                            vec![pa_device_link::events::PAIRING_REFUSED.to_owned()],
                        )
                    }
                }
            }
            "remove" => {
                let device_id = field_str(&doc, "device_id");
                let removed = slot.registry.remove(&device_id);
                slot.lines.remove(&device_id);
                if removed {
                    save_registry(slot);
                }
                state::diag_log(&format!(
                    "device_link: remove device {device_id} removed {removed}; devices {}",
                    slot.registry.count()
                ));
                serde_json::json!({
                    "ok": removed,
                    "note": if removed { "Computer removed." } else { "That computer is not paired." },
                    "events": [pa_device_link::events::DEVICE_REMOVED],
                })
                .to_string()
            }
            "line_open" => {
                let device_id = field_str(&doc, "device_id");
                let now_ms = field_i64(&doc, "now_ms");
                let line = slot
                    .lines
                    .entry(device_id.clone())
                    .or_insert_with(|| Line::new(&device_id));
                match line.open(&config, &mut slot.registry, now_ms) {
                    Ok(_) => {
                        save_registry(slot);
                        state::diag_log(&format!(
                            "device_link: line opened device {device_id}; connected {}",
                            slot.registry.connected_count()
                        ));
                        command_result(
                            true,
                            "Line opened.",
                            vec![pa_device_link::events::LINE_OPENED.to_owned()],
                        )
                    }
                    Err(refusal) => command_result(false, refusal.plain(), Vec::new()),
                }
            }
            "line_drop" => {
                let device_id = field_str(&doc, "device_id");
                slot.last_failures.clear();
                let mut events: Vec<String> = Vec::new();
                if let Some(line) = slot.lines.get_mut(&device_id) {
                    let mut sink = SlotSink {
                        failures: &mut slot.last_failures,
                    };
                    for name in line.on_drop(&mut slot.registry, &mut sink) {
                        events.push(name.to_owned());
                    }
                }
                save_registry(slot);
                let failed: Vec<serde_json::Value> = slot
                    .last_failures
                    .iter()
                    .map(|(run_id, reason)| serde_json::json!({"run_id": run_id, "reason": reason}))
                    .collect();
                state::diag_log(&format!(
                    "device_link: line dropped device {device_id}; failed in flight {}",
                    failed.len()
                ));
                serde_json::json!({
                    "ok": true,
                    "note": "Line dropped. The computer reads unreachable and any work on the line was failed with its reason.",
                    "failed": failed,
                    "events": events,
                })
                .to_string()
            }
            "note_handoff" | "note_settled" => {
                let device_id = field_str(&doc, "device_id");
                let run_id = field_str(&doc, "run_id");
                let Some(line) = slot.lines.get_mut(&device_id) else {
                    return command_result(false, "No line is open for that computer.", Vec::new());
                };
                if cmd == "note_handoff" {
                    match line.note_handoff(&run_id) {
                        Ok(()) => command_result(true, "Handoff noted.", Vec::new()),
                        Err(refusal) => command_result(false, refusal.plain(), Vec::new()),
                    }
                } else {
                    line.note_settled(&run_id);
                    command_result(true, "Run settled.", Vec::new())
                }
            }
            "reconnect_failed" => {
                let device_id = field_str(&doc, "device_id");
                let Some(line) = slot.lines.get_mut(&device_id) else {
                    return command_result(false, "No line is open for that computer.", Vec::new());
                };
                let settled = line.note_reconnect_failed(&config);
                let next_delay = line.next_reconnect_delay_ms(&config);
                state::diag_log(&format!(
                    "device_link: reconnect failed device {device_id}; settled {settled}"
                ));
                serde_json::json!({
                    "ok": true,
                    "note": if settled { "The computer reads unreachable." } else { "Reconnect will try again after its wait." },
                    "settled": settled,
                    "next_delay_ms": next_delay,
                    "events": if settled { vec![pa_device_link::events::LINE_UNREACHABLE] } else { vec![] },
                })
                .to_string()
            }
            "reconnected" => {
                let device_id = field_str(&doc, "device_id");
                let now_ms = field_i64(&doc, "now_ms");
                let Some(line) = slot.lines.get_mut(&device_id) else {
                    return command_result(false, "No line is open for that computer.", Vec::new());
                };
                line.note_reconnected(&mut slot.registry, now_ms);
                save_registry(slot);
                command_result(
                    true,
                    "Line reconnected.",
                    vec![pa_device_link::events::LINE_OPENED.to_owned()],
                )
            }
            "start_run" => {
                let device_id = field_str(&doc, "device_id");
                let gate = WirePlacementGate {
                    allow: field_bool(&doc, "placement_allow"),
                    reason: placement_reason_name(&field_str(&doc, "placement_reason")),
                };
                let classes = doc
                    .get("classes")
                    .and_then(serde_json::Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| row.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                let job = JobMeta {
                    size_class: field_str(&doc, "size_class"),
                    pro_id: field_str(&doc, "pro_id"),
                    classes,
                };
                match frame_run(
                    &config,
                    &slot.registry,
                    &gate,
                    &job,
                    &field_str(&doc, "run_id"),
                    &field_str(&doc, "thread_id"),
                    &device_id,
                    &field_str(&doc, "rung"),
                ) {
                    Ok(frame) => {
                        state::diag_log(&format!(
                            "device_link: run framed device {device_id} placement {} rung {}",
                            frame.placement, frame.approvals_rung
                        ));
                        serde_json::json!({
                            "ok": true,
                            "note": frame.label.clone(),
                            "frame": frame,
                            "events": [pa_device_link::events::RUN_FRAMED],
                        })
                        .to_string()
                    }
                    Err(refusal) => {
                        state::diag_log(&format!(
                            "device_link: run frame refused reason {}",
                            refusal.name()
                        ));
                        command_result(
                            false,
                            refusal.plain(),
                            vec![pa_device_link::events::RUN_FRAME_REFUSED.to_owned()],
                        )
                    }
                }
            }
            _ => command_result(false, "That device command is not known.", Vec::new()),
        }
    });
    match result {
        Some(text) => string_to_jstring(&mut env, &text),
        None => string_to_jstring(
            &mut env,
            &command_result(false, "The app core is not set up yet.", Vec::new()),
        ),
    }
}
