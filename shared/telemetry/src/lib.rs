//! Shared module telemetry: thin automatic debug pulses to our own
//! collector only, behind a config switch with a named opt-out.
//! Vendor telemetry is never involved.
//!
//! This is the Rust port of the Java `Telemetry` class. A pulse is
//! small on purpose: the event name, the app version, the device,
//! the native step marker, and the tail of the on-device diag log.
//! Never chat content, never anything personal. If the collector is
//! unreachable the pulse waits in a capped on-device queue and
//! rides along with the next successful send (store and forward).
//!
//! Differences forced by the port, all deliberate:
//!
//! - The Java persisted the on/off switch and the install id in
//!   SharedPreferences; here they are plain files in the files dir
//!   (`pulse-on.txt`, `install-id.txt`), the same persistence shape
//!   as the queue and the step marker.
//! - The Java ran `send` on a background executor. This crate is
//!   synchronous; threading is the caller's job.
//! - The Java did the HTTP POST itself. Here the caller supplies a
//!   [`Poster`], so this crate carries no HTTP stack and tests can
//!   drive the queue with a fake. The production poster must return
//!   true only on HTTP 200, send the body as JSON, and pass the
//!   pulse key as the `X-Pulse-Key` header, with the connect and
//!   read timeouts from settings (`pulse_connect_timeout_ms`,
//!   `pulse_read_timeout_ms`), matching the Java's `post`.
//! - Named values (URL, key, caps, timeouts) come from
//!   `pa-config` settings, never literals buried here. The one
//!   exception is the step cap below, which the Java hard coded in
//!   its `send` call; it is named here so a dashboard can find it.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pa_config::Settings;
use pa_diagnostics::{read_text_capped, tail_text, DIAG_LOG_FILE, STEP_FILE};
use serde_json::{Map, Value};
use uuid::Uuid;

/// File name of the persisted on/off switch inside the files dir.
/// Content is exactly `"1"` (on) or `"0"` (off).
pub const PULSE_ON_FILE: &str = "pulse-on.txt";
/// File name of the persisted install id inside the files dir.
pub const INSTALL_ID_FILE: &str = "install-id.txt";
/// File name of the store-and-forward queue inside the files dir.
/// One JSON payload per line, oldest first.
pub const QUEUE_FILE: &str = "pulse-queue.txt";

/// Character cap on the step marker inside a payload. The Java
/// passed 300 to its `readText` for `last-step.txt`.
pub const STEP_CAP_CHARS: usize = 300;

/// The HTTP seam. A production implementation POSTs `body` to
/// `url` as `application/json` with the header
/// `X-Pulse-Key: <key>` and returns true only when the collector
/// answers HTTP 200, exactly like the Java's `post`. Any failure
/// (unreachable, timeout, non-200) returns false so the payload
/// stays queued.
pub trait Poster {
    fn post(&self, url: &str, key: &str, body: &str) -> bool;
}

/// Telemetry rooted at one files dir, driven by named settings.
pub struct Telemetry {
    files_dir: PathBuf,
    settings: Settings,
}

impl Telemetry {
    pub fn new(files_dir: PathBuf, settings: Settings) -> Self {
        Self {
            files_dir,
            settings,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.files_dir.join(name)
    }

    /// The pulse switch. Persisted as `"1"` or `"0"` in
    /// `pulse-on.txt`; a missing or unreadable file means ON,
    /// matching the Java's `getBoolean("pulse_on", true)`.
    pub fn is_on(&self) -> bool {
        match std::fs::read_to_string(self.path(PULSE_ON_FILE)) {
            Ok(content) => content.trim() != "0",
            Err(_) => true,
        }
    }

    /// Persist the pulse switch as `"1"` or `"0"`. IO errors are
    /// swallowed, like the Java's fire-and-forget `apply()`.
    pub fn set_on(&self, on: bool) {
        let _ = std::fs::write(self.path(PULSE_ON_FILE), if on { "1" } else { "0" });
    }

    /// The install id: read from `install-id.txt` when present,
    /// otherwise generate a UUID v4, save it, and return it. The
    /// same id then rides on every pulse from this install, like
    /// the Java's SharedPreferences entry.
    pub fn install_id(&self) -> String {
        if let Ok(content) = std::fs::read_to_string(self.path(INSTALL_ID_FILE)) {
            let id = content.trim();
            if !id.is_empty() {
                return id.to_string();
            }
        }
        let id = Uuid::new_v4().to_string();
        let _ = std::fs::write(self.path(INSTALL_ID_FILE), &id);
        id
    }

    /// Build one pulse payload as a JSON string with exactly the
    /// Java's keys and no others: `id` (install id), `ts` (millis
    /// since the epoch), `event`, `app` (app version), `device`,
    /// `android`, `step` (step marker capped at
    /// [`STEP_CAP_CHARS`]), and `diag` (diag log tail per the
    /// settings tail limits). Never any chat content.
    pub fn build_payload(
        &self,
        event: &str,
        app_version: &str,
        device: &str,
        android: &str,
    ) -> String {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let mut obj = Map::new();
        obj.insert("id".to_string(), Value::String(self.install_id()));
        obj.insert("ts".to_string(), Value::Number(ts.into()));
        obj.insert("event".to_string(), Value::String(event.to_string()));
        obj.insert("app".to_string(), Value::String(app_version.to_string()));
        obj.insert("device".to_string(), Value::String(device.to_string()));
        obj.insert("android".to_string(), Value::String(android.to_string()));
        obj.insert(
            "step".to_string(),
            Value::String(read_text_capped(&self.path(STEP_FILE), STEP_CAP_CHARS)),
        );
        obj.insert(
            "diag".to_string(),
            Value::String(tail_text(
                &self.path(DIAG_LOG_FILE),
                self.settings.diag_tail_lines as usize,
                self.settings.diag_tail_chars as usize,
            )),
        );
        Value::Object(obj).to_string()
    }

    /// Append one payload to `pulse-queue.txt`, dropping the
    /// OLDEST lines so at most `queue_cap` remain, exactly like
    /// the Java's `appendQueue`. IO errors are swallowed, like the
    /// Java's empty catch around its send body.
    pub fn enqueue(&self, payload: &str) {
        let mut lines = self.read_queue();
        lines.push(payload.to_string());
        while lines.len() > self.settings.queue_cap as usize {
            lines.remove(0);
        }
        self.write_queue(&lines);
    }

    /// Post queued payloads in order to the settings pulse URL,
    /// passing the settings pulse key to the poster with each one.
    /// Stops at the first failure, rewrites the queue file with
    /// only the unsent remainder, and returns how many were sent.
    /// When nothing was sent the file is left as it was, matching
    /// the Java's `flush`.
    pub fn flush(&self, poster: &dyn Poster) -> usize {
        let lines = self.read_queue();
        let mut sent = 0;
        for line in &lines {
            if poster.post(&self.settings.pulse_url, &self.settings.pulse_key, line) {
                sent += 1;
            } else {
                break;
            }
        }
        if sent > 0 {
            self.write_queue(&lines[sent..]);
        }
        sent
    }

    /// Queue one event and try to flush the queue. A no-op when
    /// the switch is off: no payload is built and the queue file
    /// is not touched. Synchronous; the caller owns any threading.
    pub fn send(
        &self,
        event: &str,
        app_version: &str,
        device: &str,
        android: &str,
        poster: &dyn Poster,
    ) {
        if !self.is_on() {
            return;
        }
        let payload = self.build_payload(event, app_version, device, android);
        self.enqueue(&payload);
        self.flush(poster);
    }

    /// Queue lines, oldest first. Empty lines are skipped, like
    /// the Java's `readQueue`. A missing file means an empty queue.
    fn read_queue(&self) -> Vec<String> {
        read_queue_file(&self.path(QUEUE_FILE))
    }

    fn write_queue(&self, lines: &[String]) {
        write_queue_file(&self.path(QUEUE_FILE), lines);
    }
}

fn read_queue_file(path: &Path) -> Vec<String> {
    match std::fs::read_to_string(path) {
        Ok(content) => content
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn write_queue_file(path: &Path, lines: &[String]) {
    let mut out = String::new();
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
    let _ = std::fs::write(path, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pa-telemetry-test-{}-{tag}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create unique temp dir");
        dir
    }

    fn test_settings() -> Settings {
        Settings {
            pulse_url: "https://collector.example/pulse".to_string(),
            pulse_key: "test-key".to_string(),
            queue_cap: 3,
            diag_tail_lines: 2,
            diag_tail_chars: 1500,
            ..Settings::default()
        }
    }

    /// A poster that records every call and succeeds for the first
    /// `succeed` posts, then fails, like a collector going away
    /// mid-flush.
    struct FakePoster {
        calls: RefCell<Vec<(String, String, String)>>,
        succeed: usize,
    }

    impl FakePoster {
        fn new(succeed: usize) -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                succeed,
            }
        }
    }

    impl Poster for FakePoster {
        fn post(&self, url: &str, key: &str, body: &str) -> bool {
            let mut calls = self.calls.borrow_mut();
            calls.push((url.to_string(), key.to_string(), body.to_string()));
            calls.len() <= self.succeed
        }
    }

    #[test]
    fn payload_has_exactly_the_java_keys_and_no_chat_field() {
        let dir = unique_temp_dir("payload");
        std::fs::write(dir.join(STEP_FILE), "idle, last generate finished").unwrap();
        std::fs::write(
            dir.join(DIAG_LOG_FILE),
            "09:00:00 one\n09:00:01 two\n09:00:02 three\n",
        )
        .unwrap();
        let telemetry = Telemetry::new(dir.clone(), test_settings());

        let payload = telemetry.build_payload("app_start", "0.1.0", "Pixel", "14");
        let value: Value = serde_json::from_str(&payload).expect("payload is JSON");
        let obj = value.as_object().expect("payload is an object");

        let keys: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
        let expected: BTreeSet<&str> = [
            "id", "ts", "event", "app", "device", "android", "step", "diag",
        ]
        .into_iter()
        .collect();
        assert_eq!(keys, expected, "exactly the 8 Java keys");
        for forbidden in ["chat", "message", "content", "text", "prompt"] {
            assert!(!obj.contains_key(forbidden), "no {forbidden} field");
        }

        assert_eq!(obj["event"], "app_start");
        assert_eq!(obj["app"], "0.1.0");
        assert_eq!(obj["device"], "Pixel");
        assert_eq!(obj["android"], "14");
        assert_eq!(obj["step"], "idle, last generate finished");
        // Settings tail: last 2 lines of diag.log.
        assert_eq!(obj["diag"], "09:00:01 two\n09:00:02 three");
        assert_eq!(obj["id"], telemetry.install_id());
        assert!(obj["ts"].as_u64().expect("ts is a number") > 0);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn install_id_is_generated_once_and_persisted() {
        let dir = unique_temp_dir("installid");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        let first = telemetry.install_id();
        assert!(!first.is_empty());
        assert_eq!(telemetry.install_id(), first, "stable within a run");
        let saved = std::fs::read_to_string(dir.join(INSTALL_ID_FILE)).unwrap();
        assert_eq!(saved.trim(), first, "persisted to install-id.txt");
        let again = Telemetry::new(dir.clone(), test_settings());
        assert_eq!(again.install_id(), first, "read back by a new instance");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn switch_defaults_on_and_persists() {
        let dir = unique_temp_dir("switch");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        assert!(telemetry.is_on(), "missing pulse-on.txt means ON");
        telemetry.set_on(false);
        assert!(!telemetry.is_on());
        assert_eq!(
            std::fs::read_to_string(dir.join(PULSE_ON_FILE)).unwrap(),
            "0"
        );
        telemetry.set_on(true);
        assert!(telemetry.is_on());
        assert_eq!(
            std::fs::read_to_string(dir.join(PULSE_ON_FILE)).unwrap(),
            "1"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn queue_cap_drops_oldest() {
        let dir = unique_temp_dir("queuecap");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        for i in 1..=5 {
            telemetry.enqueue(&format!("{{\"n\":{i}}}"));
        }
        let content = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(
            lines,
            ["{\"n\":3}", "{\"n\":4}", "{\"n\":5}"],
            "cap 3 keeps the newest 3, oldest dropped"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn flush_stops_at_first_failure_and_keeps_remainder_in_order() {
        let dir = unique_temp_dir("flushfail");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        telemetry.enqueue("payload-1");
        telemetry.enqueue("payload-2");
        telemetry.enqueue("payload-3");

        let poster = FakePoster::new(1);
        let sent = telemetry.flush(&poster);
        assert_eq!(sent, 1, "only the first post succeeded");

        let calls = poster.calls.borrow();
        assert_eq!(calls.len(), 2, "flush stopped right after the failure");
        assert_eq!(calls[0].0, "https://collector.example/pulse");
        assert_eq!(calls[0].1, "test-key");
        assert_eq!(calls[0].2, "payload-1");
        assert_eq!(calls[1].2, "payload-2");
        drop(calls);

        let content = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(
            lines,
            ["payload-2", "payload-3"],
            "unsent remainder kept, in order"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn flush_all_sent_empties_queue() {
        let dir = unique_temp_dir("flushall");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        telemetry.enqueue("a");
        telemetry.enqueue("b");
        let poster = FakePoster::new(usize::MAX);
        assert_eq!(telemetry.flush(&poster), 2);
        let content = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
        assert_eq!(content, "", "queue file rewritten empty");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn send_when_off_is_a_noop_and_leaves_queue_untouched() {
        let dir = unique_temp_dir("sendoff");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        telemetry.set_on(false);
        let poster = FakePoster::new(usize::MAX);
        telemetry.send("app_start", "0.1.0", "Pixel", "14", &poster);
        assert!(poster.calls.borrow().is_empty(), "nothing posted");
        assert!(
            !dir.join(QUEUE_FILE).exists(),
            "queue file was never created"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn send_when_on_enqueues_and_flushes() {
        let dir = unique_temp_dir("sendon");
        let telemetry = Telemetry::new(dir.clone(), test_settings());
        let poster = FakePoster::new(usize::MAX);
        telemetry.send("heartbeat", "0.1.0", "Pixel", "14", &poster);
        let calls = poster.calls.borrow();
        assert_eq!(calls.len(), 1, "one pulse posted");
        let body: Value = serde_json::from_str(&calls[0].2).expect("posted body is JSON");
        assert_eq!(body["event"], "heartbeat");
        drop(calls);
        let content = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
        assert_eq!(content, "", "sent pulse left the queue empty");
        std::fs::remove_dir_all(&dir).ok();
    }
}
