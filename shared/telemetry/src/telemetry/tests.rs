use super::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pa_diagnostics::{DIAG_LOG_FILE, STEP_FILE};
use serde_json::Value;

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
