//! The download and self-update `Core` JNI exports:
//! `nativeDownload`, `nativeFetchUpdateInfo`,
//! `nativeDownloadUpdate`, and `nativeFeedUrl` from
//! `Core.java`.
//!
//! The three transfer exports run blocking on the calling
//! thread, like the Java services that called them from their
//! own worker threads, and report progress to the Java
//! `ProgressCallback`. `nativeFeedUrl` only reads the
//! configured feed URL out of the settings. The transfer
//! behavior itself lives in pa-downloader; this file only wires
//! paths, the transport choice, and the return strings ("" on
//! success, the failure detail otherwise).

use std::path::PathBuf;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jint, jlong, jobject};
use jni::JNIEnv;
use pa_config::Settings;
use pa_downloader::{
    download, download_update_pausable, fetch_text, DlError, Outcome, UreqTransport,
};
use pa_model_store::by_file_name;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::update_info::{error_json, update_info_json};

/// Report download progress to a Java `ProgressCallback` by
/// calling its `onProgress(long, long)` method.
///
/// # Safety
///
/// `env_ptr` must be the native interface pointer of the JNI
/// environment on the calling thread, and `cb_raw` the callback
/// object the current native call received. Both are only used
/// on this thread, for the duration of the call.
unsafe fn emit_progress(env_ptr: *mut jni::sys::JNIEnv, cb_raw: jobject, done: u64, total: u64) {
    if cb_raw.is_null() {
        return;
    }
    // SAFETY: see the function docs. The reconstructed env is a
    // second handle on the calling thread's own environment.
    let Ok(mut env) = (unsafe { JNIEnv::from_raw(env_ptr) }) else {
        return;
    };
    // SAFETY: `cb_raw` is the live callback object for this call.
    let cb = unsafe { JObject::from_raw(cb_raw) };
    let _ = env.call_method(
        &cb,
        "onProgress",
        "(JJ)V",
        &[JValue::Long(done as jlong), JValue::Long(total as jlong)],
    );
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

/// The (files dir, settings) pair the download exports need, or
/// None when setup has not run.
fn snapshot() -> Option<(PathBuf, Settings)> {
    state::with_state(|s| (s.files_dir.clone(), s.settings.clone()))
}

/// `nativeDownload(String url, String fileName, long
/// expectedBytes, ProgressCallback cb)`: blocking model
/// download. Returns "" on success, else the failure detail.
/// An empty URL means the shipped default model entry.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDownload<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    url: JString<'local>,
    file_name: JString<'local>,
    expected_bytes: jlong,
    progress_cb: JObject<'local>,
) -> JString<'local> {
    let url_text = jstring_to_string(&mut env, &url);
    let file_name_text = jstring_to_string(&mut env, &file_name);
    let result = run_model_download(
        &mut env,
        url_text,
        file_name_text,
        expected_bytes,
        &progress_cb,
    );
    string_to_jstring(&mut env, &result)
}

/// The body of `nativeDownload`, split out so the JNI export
/// stays a thin wire.
fn run_model_download(
    env: &mut JNIEnv<'_>,
    mut url: String,
    mut file_name: String,
    expected_bytes: jlong,
    progress_cb: &JObject<'_>,
) -> String {
    let Some((files_dir, settings)) = snapshot() else {
        return "app core not set up".to_string();
    };
    let mut expected = expected_bytes.max(0) as u64;
    if url.is_empty() {
        match by_file_name("model-q4_k_m.gguf") {
            Some(entry) => {
                url = entry.url.to_string();
                file_name = entry.file_name.to_string();
                expected = entry.bytes;
            }
            None => return "default model entry missing".to_string(),
        }
    }
    let final_path = files_dir.join(&file_name);
    let part_path = files_dir.join(format!("{file_name}.part"));
    let env_ptr = env.get_native_interface();
    let cb_raw = progress_cb.as_raw();
    let mut progress = |done: u64, total: u64| {
        // SAFETY: this call's own env and callback, this thread.
        unsafe { emit_progress(env_ptr, cb_raw, done, total) };
    };
    let log = |line: &str| state::diag_log(line);
    let transport = UreqTransport::new(&settings);
    match download(
        &transport,
        &settings,
        &url,
        &part_path,
        &final_path,
        expected,
        &log,
        &mut progress,
    ) {
        Ok(Outcome::Done) => String::new(),
        Ok(Outcome::Incomplete) => "download incomplete".to_string(),
        Err(e) => e.to_string(),
    }
}

/// `nativeFetchUpdateInfo(int currentVersionCode)`: fetch the
/// release feed and report whether a newer build exists, as
/// JSON. Fetch failures come back as `{"error": ..}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFetchUpdateInfo<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    current_version_code: jint,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let transport = UreqTransport::new_update(&settings);
    let result = match fetch_text(&transport, &settings, &settings.feed_url) {
        Ok(body) => update_info_json(&body, current_version_code),
        Err(e) => error_json(&e.to_string()),
    };
    string_to_jstring(&mut env, &result)
}

/// `nativeUpdateDownloadServiceJson()`: the background
/// update download service configuration (0.36.112) as one
/// JSON object, from core/29-update-download over the
/// named `update_download_*` settings. Read by
/// UpdateDownloadService when it starts.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeUpdateDownloadServiceJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &pa_update_download::config_json(&settings))
}

/// `nativeUpdateDownloadNotification(String phase, String
/// versionName, long doneBytes, long totalBytes)`: the
/// foreground notification text for one progress reading,
/// worded by core/29-update-download so the service
/// notification and the updater card format progress the
/// same way.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeUpdateDownloadNotification<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    phase: JString<'local>,
    version_name: JString<'local>,
    done_bytes: jlong,
    total_bytes: jlong,
) -> JString<'local> {
    let phase_text = jstring_to_string(&mut env, &phase);
    let name_text = jstring_to_string(&mut env, &version_name);
    let text = pa_update_download::notification_text(
        pa_update_download::Phase::parse(&phase_text),
        &name_text,
        done_bytes as i64,
        total_bytes as i64,
    );
    string_to_jstring(&mut env, &text)
}

/// `nativeFeedUrl()`: the configured update feed URL (the
/// `feed_url` setting), so the Java side can name the door
/// the update check goes to instead of assuming one.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFeedUrl<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &settings.feed_url)
}

/// `nativeDownloadUpdate(String apkUrl, long expectedBytes,
/// int versionCode, ProgressCallback cb)`: blocking update APK
/// download into `files_dir/updates/update.apk`. Returns "" on
/// success, else the failure detail.
///
/// The `.part` file is bound to the one update it belongs to:
/// its name carries the target version code and the expected
/// byte count, so bytes left over from an earlier update can
/// never be resumed into a later one. (That mix is what shipped
/// a corrupt 0.31.0 update file on 2026-12-21: a partial 0.29.0
/// download was resumed with 0.31.0's tail, the total length
/// matched exactly, and Android refused the mixed file at
/// install.) Part files from any other update, including the
/// old unversioned `update.apk.part`, are deleted before the
/// download starts, each with a diagnostics line.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDownloadUpdate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    apk_url: JString<'local>,
    expected_bytes: jlong,
    version_code: jint,
    progress_cb: JObject<'local>,
) -> JString<'local> {
    let apk_url_text = jstring_to_string(&mut env, &apk_url);
    let result = run_update_download(
        &mut env,
        apk_url_text,
        expected_bytes,
        version_code,
        &progress_cb,
    );
    string_to_jstring(&mut env, &result)
}

/// The user pause flag for the update download (0.36.111).
/// The shell sets it through `nativeUpdateRequestPause` from
/// the update card's Pause action; the running
/// `nativeDownloadUpdate` consults it per buffer of bytes
/// through pa-downloader's pausable seam and ends paused,
/// part file preserved. Every fresh `nativeDownloadUpdate`
/// entry clears it first, so a resume (a fresh call that
/// Range-resumes the part file) never inherits a stale
/// pause, and a pause pressed with no download running is
/// forgotten at the next start instead of pausing it.
static UPDATE_PAUSE_REQUESTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The return string `nativeDownloadUpdate` hands the shell
/// when the download ended because the user paused it. The
/// shell maps exactly this string to the paused phase; every
/// other non-empty return is a failure detail.
pub const UPDATE_PAUSED_SENTINEL: &str = "update download paused";

/// `nativeUpdateRequestPause()`: ask the in-flight update
/// download to pause at the next buffer boundary. A no-op
/// when nothing is downloading; the shell only offers the
/// action while a download runs, and the state machine on
/// the shell side is what records the pause.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeUpdateRequestPause(
    _env: JNIEnv,
    _class: JClass,
) {
    UPDATE_PAUSE_REQUESTED.store(true, std::sync::atomic::Ordering::SeqCst);
    state::diag_log("update_state_pause_requested count=1");
}

/// The body of `nativeDownloadUpdate`, split out so the JNI
/// export stays a thin wire.
fn run_update_download(
    env: &mut JNIEnv<'_>,
    apk_url: String,
    expected_bytes: jlong,
    version_code: jint,
    progress_cb: &JObject<'_>,
) -> String {
    let Some((files_dir, settings)) = snapshot() else {
        return "app core not set up".to_string();
    };
    let dir = files_dir.join("updates");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return e.to_string();
    }
    let expected = expected_bytes.max(0) as u64;
    let part_name = format!("update-{version_code}-{expected}.apk.part");
    let part_path = dir.join(&part_name);
    let final_path = dir.join("update.apk");
    // Provenance sweep: a part file that is not this update's
    // own can only hold another update's bytes. Delete each
    // with a diagnostics line naming what was thrown away.
    // Parallel part files (0.36.146) follow the same rule:
    // this update's own `.seg` files are its resume state
    // and stay; any other update's are stale.
    let own_segments_prefix = format!("{part_name}.seg");
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stale_part = name != part_name
                && name.starts_with("update")
                && name.ends_with(".apk.part");
            let stale_segment = name.starts_with("update")
                && name.contains(".apk.part.seg")
                && !name.starts_with(&own_segments_prefix);
            if stale_part || stale_segment {
                let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(entry.path()).is_ok() {
                    state::diag_log(&format!(
                        "update download: discarded stale part {name} ({len} bytes) from an earlier update"
                    ));
                }
            }
        }
    }
    let env_ptr = env.get_native_interface();
    let cb_raw = progress_cb.as_raw();
    let mut progress = |done: u64, total: u64| {
        // SAFETY: this call's own env and callback, this thread.
        unsafe { emit_progress(env_ptr, cb_raw, done, total) };
    };
    let log = |line: &str| state::diag_log(line);
    let transport = UreqTransport::new_update(&settings);
    // A fresh start (including a resume, which is a fresh
    // call over the preserved part file) never inherits a
    // pause asked for in an earlier run.
    UPDATE_PAUSE_REQUESTED.store(false, std::sync::atomic::Ordering::SeqCst);
    let stop = || UPDATE_PAUSE_REQUESTED.load(std::sync::atomic::Ordering::SeqCst);
    // The parallel road first (0.36.146): ranged parts when
    // the feed honors ranges and the file is big enough to
    // split. Its FallBack answer is a routing answer, not a
    // failure: the single-stream engine below then runs
    // from exactly the bytes on disk. Its progress reports
    // come from this thread, like the engine's own, so the
    // JNI progress wire above stays on its calling thread.
    match pa_downloader::download_update_parallel(
        &transport,
        &settings,
        &apk_url,
        &part_path,
        &final_path,
        expected,
        &log,
        &mut progress,
        &stop,
    ) {
        Ok(pa_downloader::ParallelOutcome::Done) => return String::new(),
        Ok(pa_downloader::ParallelOutcome::FallBack) => {}
        Err(DlError::Paused) => return UPDATE_PAUSED_SENTINEL.to_string(),
        Err(e) => return e.to_string(),
    }
    match download_update_pausable(
        &transport,
        &settings,
        &apk_url,
        &part_path,
        &final_path,
        expected,
        &log,
        &mut progress,
        &stop,
    ) {
        Ok(Outcome::Done) => String::new(),
        Ok(Outcome::Incomplete) => "update download incomplete".to_string(),
        Err(DlError::Paused) => UPDATE_PAUSED_SENTINEL.to_string(),
        Err(e) => e.to_string(),
    }
}
