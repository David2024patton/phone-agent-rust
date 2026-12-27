//! The standing jobs `Core` JNI exports (Phase 21 step 3):
//! thin wires over pa-standing-jobs (core/29-standing-jobs,
//! which owns the behavior). The store file lives under
//! the app files dir, loaded and saved per call, so the
//! shell and any other reader always see the same state.
//!
//! Every load note and every refusal is written to the
//! diagnostic log in plain words. Telemetry pulses carry
//! the pa-standing-jobs event names only, sent by the
//! shell through `Core.nativePulse`; no job name, task
//! word, or chat content ever rides a pulse or a diag
//! line from here.
//!
//! A job run is an ordinary agent run: this file never
//! starts one itself. `nativeJobsLaunchNext` finds the
//! first due job, marks it launched, and hands the shell
//! the run prompt; the shell opens the run through the
//! same MainActivity path a typed message takes, so the
//! run goes through the active Pal and the approvals
//! ladder exactly like a live run.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_standing_jobs as jobs;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The standing jobs store file, under the app files dir.
const JOBS_FILE: &str = "standing_jobs.json";

/// The app files dir and the live settings, or None
/// before setup.
fn context() -> Option<(PathBuf, pa_config::Settings)> {
    state::with_state(|s| (s.files_dir.clone(), s.settings.clone()))
}

/// Load the store, writing every load note to the diag
/// log. None when setup has not run.
fn load_store() -> Option<(jobs::JobStore, pa_config::Settings, PathBuf)> {
    let (files_dir, settings) = context()?;
    let path = files_dir.join(JOBS_FILE);
    let loaded = jobs::load(&path);
    for note in &loaded.notes {
        state::diag_log(note);
    }
    Some((loaded.store, settings, path))
}

/// Save the store, writing every save note to the diag
/// log. Returns whether the file landed.
fn save_store(path: &std::path::Path, store: &jobs::JobStore) -> bool {
    let (ok, notes) = jobs::save(path, store);
    for note in &notes {
        state::diag_log(note);
    }
    ok
}

fn ok_json(extra: serde_json::Value) -> String {
    let mut map = serde_json::json!({ "ok": true });
    if let (Some(obj), Some(extra_obj)) = (map.as_object_mut(), extra.as_object()) {
        for (k, v) in extra_obj {
            obj.insert(k.clone(), v.clone());
        }
    }
    map.to_string()
}

fn fail_json(reason: &str) -> String {
    state::diag_log(&format!("standing jobs: refused: {reason}"));
    serde_json::json!({ "ok": false, "reason": reason }).to_string()
}

/// `nativeJobsStateJson(long nowMs, long utcOffsetSecs)`:
/// the jobs list state: every job with its schedule in
/// plain words, last outcome, and next due, plus the due
/// count. This is also the shape the morning brief reads
/// standing jobs through.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsStateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
    utc_offset_secs: jlong,
) -> JString<'local> {
    let json = match load_store() {
        Some((store, settings, _)) => {
            let mut value = jobs::state_json(
                &store,
                now_ms,
                utc_offset_secs,
                settings.standing_jobs_check_interval_ms as i64,
            );
            if let Some(obj) = value.as_object_mut() {
                obj.insert(
                    "enabled".to_owned(),
                    serde_json::Value::Bool(settings.standing_jobs_enabled),
                );
                obj.insert(
                    "check_interval_ms".to_owned(),
                    serde_json::json!(settings.standing_jobs_check_interval_ms),
                );
                if !settings.standing_jobs_enabled {
                    obj.insert("due_count".to_owned(), serde_json::json!(0));
                }
            }
            value.to_string()
        }
        None => serde_json::json!({ "jobs": [], "due_count": 0, "enabled": false }).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeJobsParseWords(String words)`: read plain-words
/// creation text into a schedule, a job name, a task, and
/// a playbook slug, without creating anything. The shell
/// writes the playbook through the existing skills path
/// first, then calls `nativeJobsCreateWords`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsParseWords<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    words: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &words);
    let settings = state::settings_or_default();
    let json = match jobs::parse_plain_words(
        &text,
        settings.standing_jobs_name_max_chars as usize,
        settings.standing_jobs_task_max_chars as usize,
    ) {
        Ok(parsed) => ok_json(serde_json::json!({
            "name": parsed.name,
            "task": parsed.task,
            "playbook_name": parsed.playbook_name,
            "schedule_words": parsed.schedule.words(),
        })),
        Err(reason) => fail_json(&reason),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeJobsCreateWords(String words, String playbookName,
/// long nowMs)`: create a job from plain words, pointing
/// at the playbook the shell just wrote through the
/// skills path. The words are parsed again here, so the
/// stored schedule always comes from the parser, never
/// from the shell.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsCreateWords<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    words: JString<'local>,
    playbook_name: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &words);
    let playbook = jstring_to_string(&mut env, &playbook_name);
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.standing_jobs_enabled {
                fail_json("Standing jobs are turned off in settings.")
            } else {
                match jobs::parse_plain_words(
                    &text,
                    settings.standing_jobs_name_max_chars as usize,
                    settings.standing_jobs_task_max_chars as usize,
                ) {
                    Ok(parsed) => match jobs::create_job(
                        &mut store,
                        parsed.name.clone(),
                        if playbook.is_empty() {
                            parsed.playbook_name.clone()
                        } else {
                            playbook
                        },
                        "user".to_owned(),
                        parsed.schedule.clone(),
                        now_ms,
                        settings.standing_jobs_max_jobs as usize,
                    ) {
                        Ok(job) => {
                            if save_store(&path, &store) {
                                state::diag_log("standing jobs: a job was created");
                                ok_json(serde_json::json!({
                                    "id": job.id,
                                    "name": job.name,
                                    "schedule_words": job.schedule.words(),
                                    "event": jobs::events::JOB_CREATED,
                                }))
                            } else {
                                fail_json("The job could not be saved.")
                            }
                        }
                        Err(reason) => fail_json(&reason),
                    },
                    Err(reason) => fail_json(&reason),
                }
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeJobsCreateForPlaybook(String name, String
/// playbookName, String source, String kind, long
/// minuteOfDay, String daysCsv, long nowMs)`: create a
/// job for an existing catalog playbook, the picker path.
/// `kind` is "daily" or "weekly"; `daysCsv` carries the
/// weekday indexes (Monday 0) for a weekly job.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsCreateForPlaybook<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    playbook_name: JString<'local>,
    source: JString<'local>,
    kind: JString<'local>,
    minute_of_day: jlong,
    days_csv: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let playbook = jstring_to_string(&mut env, &playbook_name);
    let source = jstring_to_string(&mut env, &source);
    let kind = jstring_to_string(&mut env, &kind);
    let days_text = jstring_to_string(&mut env, &days_csv);
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.standing_jobs_enabled {
                fail_json("Standing jobs are turned off in settings.")
            } else {
                let minute = minute_of_day.clamp(0, 1439) as u32;
                let schedule = if kind == "weekly" {
                    let mut days: Vec<u8> = days_text
                        .split(',')
                        .filter_map(|d| d.trim().parse::<u8>().ok())
                        .filter(|d| *d <= 6)
                        .collect();
                    days.sort_unstable();
                    days.dedup();
                    jobs::Schedule::Weekly {
                        minute_of_day: minute,
                        days,
                    }
                } else {
                    jobs::Schedule::Daily {
                        minute_of_day: minute,
                    }
                };
                match jobs::create_job(
                    &mut store,
                    name,
                    playbook,
                    if source.is_empty() {
                        "user".to_owned()
                    } else {
                        source
                    },
                    schedule,
                    now_ms,
                    settings.standing_jobs_max_jobs as usize,
                ) {
                    Ok(job) => {
                        if save_store(&path, &store) {
                            state::diag_log("standing jobs: a job was created");
                            ok_json(serde_json::json!({
                                "id": job.id,
                                "name": job.name,
                                "schedule_words": job.schedule.words(),
                                "event": jobs::events::JOB_CREATED,
                            }))
                        } else {
                            fail_json("The job could not be saved.")
                        }
                    }
                    Err(reason) => fail_json(&reason),
                }
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// One of pause, resume, delete, shared shape: apply the
/// act in pa-standing-jobs, save, answer.
fn act_on_job(id: &str, now_ms: jlong, action: &str) -> String {
    match load_store() {
        Some((mut store, _settings, path)) => {
            let result = match action {
                "paused" => jobs::pause_job(&mut store, id, now_ms),
                "resumed" => jobs::resume_job(&mut store, id, now_ms),
                _ => jobs::delete_job(&mut store, id, now_ms),
            };
            match result {
                Ok(()) => {
                    if save_store(&path, &store) {
                        state::diag_log(&format!("standing jobs: a job was {action}"));
                        let event = match action {
                            "paused" => jobs::events::JOB_PAUSED,
                            "resumed" => jobs::events::JOB_RESUMED,
                            _ => jobs::events::JOB_DELETED,
                        };
                        ok_json(serde_json::json!({ "event": event }))
                    } else {
                        fail_json("The change could not be saved.")
                    }
                }
                Err(reason) => fail_json(&reason),
            }
        }
        None => fail_json("The app is still setting up."),
    }
}

/// `nativeJobsPause(String id, long nowMs)`: pause a job.
/// The user's own act; no approval; recorded in the store.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsPause<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_job(&id, now_ms, "paused"))
}

/// `nativeJobsResume(String id, long nowMs)`: resume a job.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsResume<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_job(&id, now_ms, "resumed"))
}

/// `nativeJobsDelete(String id, long nowMs)`: delete a job.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsDelete<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_job(&id, now_ms, "deleted"))
}

/// `nativeJobsLaunchNext(long nowMs, long utcOffsetSecs)`:
/// find the first due job, mark it launched, and return
/// its run prompt. The shell starts the run through the
/// ordinary MainActivity path. Answers `due: null` when
/// nothing is due or standing jobs are off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsLaunchNext<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
    utc_offset_secs: jlong,
) -> JString<'local> {
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.standing_jobs_enabled {
                ok_json(serde_json::json!({ "due": serde_json::Value::Null }))
            } else {
                let interval = settings.standing_jobs_check_interval_ms as i64;
                match jobs::first_due(&store, now_ms, utc_offset_secs, interval) {
                    Some(due) => {
                        let job = store.job(&due.job_id).cloned();
                        match job {
                            Some(job) if jobs::mark_launched(&mut store, &due, now_ms) => {
                                if save_store(&path, &store) {
                                    state::diag_log(if due.late {
                                        "standing jobs: a late job was launched"
                                    } else {
                                        "standing jobs: a due job was launched"
                                    });
                                    ok_json(serde_json::json!({
                                        "due": {
                                            "job_id": job.id,
                                            "name": job.name,
                                            "playbook_name": job.playbook_name,
                                            "due_ms": due.due_ms,
                                            "late": due.late,
                                            "prompt": jobs::run_prompt(&job, &due, utc_offset_secs),
                                        },
                                        "event": if due.late {
                                            jobs::events::JOB_LAUNCHED_LATE
                                        } else {
                                            jobs::events::JOB_LAUNCHED
                                        },
                                    }))
                                } else {
                                    fail_json("The launch could not be saved.")
                                }
                            }
                            _ => fail_json("The due job could not be marked launched."),
                        }
                    }
                    None => ok_json(serde_json::json!({ "due": serde_json::Value::Null })),
                }
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeJobsRecordLink(String jobId, String threadId,
/// String runId)`: link a launched job to the thread and
/// run record its run produced.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsRecordLink<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    job_id: JString<'local>,
    thread_id: JString<'local>,
    run_id: JString<'local>,
) -> JString<'local> {
    let job_id = jstring_to_string(&mut env, &job_id);
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let run_id = jstring_to_string(&mut env, &run_id);
    let json = match load_store() {
        Some((mut store, _settings, path)) => {
            if jobs::record_run_link(&mut store, &job_id, &thread_id, &run_id)
                && save_store(&path, &store)
            {
                ok_json(serde_json::json!({}))
            } else {
                fail_json("The run link could not be saved.")
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeJobsRecordOutcome(String jobId, String
/// outcome)`: record a launched job's outcome, refreshed
/// by the shell from the run record.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsRecordOutcome<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    job_id: JString<'local>,
    outcome: JString<'local>,
) -> JString<'local> {
    let job_id = jstring_to_string(&mut env, &job_id);
    let outcome = jstring_to_string(&mut env, &outcome);
    let json = match load_store() {
        Some((mut store, _settings, path)) => {
            if jobs::record_outcome(&mut store, &job_id, &outcome) && save_store(&path, &store) {
                ok_json(serde_json::json!({}))
            } else {
                fail_json("The outcome could not be saved.")
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// The morning brief's standing jobs source, filled by
/// this store (Phase 21 step 3 landing on the step 2
/// brief): the brief (core/29-brief) reads standing jobs
/// through its `StandingJobs` interface, and this is the
/// store-backed source behind that interface, replacing
/// the playbook-only placeholder the brief shipped with.
/// The line is built from the same per-job brief lines
/// `nativeJobsBriefJson` returns, so the brief card and
/// the jobs read never disagree.
pub(crate) struct StoreSchedule {
    store: jobs::JobStore,
    enabled: bool,
}

impl pa_brief::StandingJobs for StoreSchedule {
    fn brief_line(&self, _today: &str, _since_ms: i64) -> String {
        if !self.enabled {
            return "Standing jobs are off.".to_owned();
        }
        if self.store.jobs.is_empty() {
            return "Standing jobs: none scheduled.".to_owned();
        }
        self.store
            .jobs
            .iter()
            .map(jobs::brief_line)
            .collect::<Vec<String>>()
            .join(" ")
    }
}

/// The brief's standing jobs source from the live store,
/// or None before setup has run (the brief then falls
/// back to its playbook-only source).
pub(crate) fn brief_source() -> Option<StoreSchedule> {
    let (store, settings, _) = load_store()?;
    Some(StoreSchedule {
        store,
        enabled: settings.standing_jobs_enabled,
    })
}

/// `nativeJobsBriefJson(long nowMs, long utcOffsetSecs)`:
/// the morning brief's standing jobs read: one brief line
/// per job, plus the jobs due right now. The brief lane
/// (Phase 21 step 2) reads standing jobs through this
/// interface; this store is the real fill for it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeJobsBriefJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
    utc_offset_secs: jlong,
) -> JString<'local> {
    let json = match load_store() {
        Some((store, settings, _)) => {
            let lines: Vec<String> = store.jobs.iter().map(jobs::brief_line).collect();
            let due: Vec<String> = if settings.standing_jobs_enabled {
                jobs::due_jobs(
                    &store,
                    now_ms,
                    utc_offset_secs,
                    settings.standing_jobs_check_interval_ms as i64,
                )
                .iter()
                .filter_map(|d| store.job(&d.job_id).map(|j| j.name.clone()))
                .collect()
            } else {
                Vec::new()
            };
            serde_json::json!({ "lines": lines, "due_names": due }).to_string()
        }
        None => serde_json::json!({ "lines": [], "due_names": [] }).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_brief::StandingJobs as _;

    fn store_with_job(outcome: Option<&str>) -> jobs::JobStore {
        let mut store = jobs::JobStore::default();
        let job = jobs::create_job(
            &mut store,
            "Morning inbox".to_owned(),
            "Inbox pass".to_owned(),
            "user".to_owned(),
            jobs::Schedule::Daily { minute_of_day: 480 },
            1_000,
            50,
        )
        .expect("the job is created");
        if let Some(outcome) = outcome {
            let stored = store.job_mut(&job.id).expect("the job is stored");
            stored.last_run = Some(jobs::LastRun {
                due_ms: 2_000,
                started_ms: 2_000,
                late: false,
                thread_id: String::new(),
                run_id: String::new(),
                outcome: outcome.to_owned(),
            });
        }
        store
    }

    #[test]
    fn brief_reads_jobs_through_the_filled_interface() {
        let source = StoreSchedule {
            store: store_with_job(None),
            enabled: true,
        };
        let line = source.brief_line("2026-12-27", 0);
        assert!(line.contains("Morning inbox"), "{line}");
        assert!(line.contains("Daily at 8:00 AM"), "{line}");
        assert!(line.contains("Not run yet"), "{line}");
    }

    #[test]
    fn brief_line_carries_the_last_outcome() {
        let source = StoreSchedule {
            store: store_with_job(Some("Finished")),
            enabled: true,
        };
        let line = source.brief_line("2026-12-27", 0);
        assert!(line.contains("Last run finished"), "{line}");
    }

    #[test]
    fn brief_line_says_none_scheduled_and_off() {
        let empty = StoreSchedule {
            store: jobs::JobStore::default(),
            enabled: true,
        };
        assert_eq!(
            empty.brief_line("2026-12-27", 0),
            "Standing jobs: none scheduled."
        );
        let off = StoreSchedule {
            store: store_with_job(None),
            enabled: false,
        };
        assert_eq!(off.brief_line("2026-12-27", 0), "Standing jobs are off.");
    }
}
