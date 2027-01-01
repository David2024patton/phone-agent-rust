//! Engine tests driven by a scripted fake transport. No network.
//!
//! Each test mirrors one behavior of the Java download code:
//! resume with Range, restart when the server ignores Range,
//! redirect following with the Range re-sent, retry after dropped
//! connections, incomplete downloads preserving the `.part` file,
//! and the update feed text fetch.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use pa_config::Settings;
use pa_downloader::{download, download_once, download_update, fetch_text, DlError, Outcome};
use pa_downloader::{Response, Transport};

enum Step {
    Respond {
        status: u16,
        location: Option<String>,
        body: Vec<u8>,
    },
    Fail,
}

fn respond(status: u16, body: Vec<u8>) -> Step {
    Step::Respond {
        status,
        location: None,
        body,
    }
}

fn redirect(location: &str) -> Step {
    Step::Respond {
        status: 302,
        location: Some(location.to_string()),
        body: Vec::new(),
    }
}

struct Fake {
    steps: RefCell<VecDeque<Step>>,
    requests: RefCell<Vec<Option<u64>>>,
}

impl Fake {
    fn new(steps: Vec<Step>) -> Self {
        Fake {
            steps: RefCell::new(steps.into()),
            requests: RefCell::new(Vec::new()),
        }
    }

    fn ranges(&self) -> Vec<Option<u64>> {
        self.requests.borrow().clone()
    }
}

impl Transport for Fake {
    fn get(&self, _url: &str, range_from: Option<u64>) -> Result<Response, DlError> {
        self.requests.borrow_mut().push(range_from);
        match self.steps.borrow_mut().pop_front() {
            Some(Step::Respond {
                status,
                location,
                body,
            }) => Ok(Response {
                status,
                location,
                content_length: Some(body.len() as u64),
                content_range: None,
                body: Box::new(Cursor::new(body)),
            }),
            Some(Step::Fail) => Err(DlError::Transport("connection dropped".to_string())),
            None => Err(DlError::Transport("no scripted step left".to_string())),
        }
    }

    fn get_range(&self, url: &str, start: u64, _end: u64) -> Result<Response, DlError> {
        // The single-stream engine tests never drive the
        // bounded road; answering as the open-ended GET
        // keeps the fake total without pretending to slice.
        self.get(url, Some(start))
    }
}

static DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

fn test_dir(name: &str) -> PathBuf {
    let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "pa-downloader-test-{}-{name}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create test dir");
    dir
}

/// Settings with the retry sleeps at zero so tests run instantly.
fn settings() -> Settings {
    Settings {
        download_retry_sleep_ms: 0,
        update_retry_sleep_ms: 0,
        ..Settings::default()
    }
}

/// A deterministic 250 byte payload.
fn payload() -> Vec<u8> {
    (0..250u32).map(|i| (i % 251) as u8).collect()
}

fn no_log(_: &str) {}

#[test]
fn resume_sends_range_and_appends() {
    let dir = test_dir("resume");
    let part = dir.join("model.gguf.part");
    let fin = dir.join("model.gguf");
    let full = payload();
    std::fs::write(&part, &full[..100]).expect("seed part file");

    let fake = Fake::new(vec![respond(206, full[100..].to_vec())]);
    let outcome = download(
        &fake,
        &settings(),
        "https://example.test/model.gguf",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect("download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(fake.ranges(), vec![Some(100)]);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    assert!(!part.exists(), "part file was renamed away");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn server_ignoring_range_restarts_from_zero() {
    let dir = test_dir("ignore-range");
    let part = dir.join("model.gguf.part");
    let fin = dir.join("model.gguf");
    let full = payload();
    // Stale bytes that are not the head of the payload.
    std::fs::write(&part, vec![9u8; 100]).expect("seed part file");

    let fake = Fake::new(vec![respond(200, full.clone())]);
    let outcome = download(
        &fake,
        &settings(),
        "https://example.test/model.gguf",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect("download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn redirect_chain_resends_range() {
    let dir = test_dir("redirect");
    let part = dir.join("model.gguf.part");
    let fin = dir.join("model.gguf");
    let full = payload();
    std::fs::write(&part, &full[..100]).expect("seed part file");

    let fake = Fake::new(vec![
        redirect("https://example.test/real/model.gguf"),
        respond(206, full[100..].to_vec()),
    ]);
    let outcome = download(
        &fake,
        &settings(),
        "https://example.test/model.gguf",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect("download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(fake.ranges(), vec![Some(100), Some(100)]);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn dropped_connections_retry_until_success() {
    let dir = test_dir("retry");
    let part = dir.join("model.gguf.part");
    let fin = dir.join("model.gguf");
    let full = payload();

    let fake = Fake::new(vec![Step::Fail, Step::Fail, respond(200, full.clone())]);
    let outcome = download(
        &fake,
        &settings(),
        "https://example.test/model.gguf",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect("download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn persistent_failure_is_incomplete_and_keeps_part() {
    let dir = test_dir("incomplete");
    let part = dir.join("model.gguf.part");
    let fin = dir.join("model.gguf");
    std::fs::write(&part, vec![7u8; 50]).expect("seed part file");

    let mut s = settings();
    s.download_max_attempts = 3;
    let fake = Fake::new(vec![Step::Fail, Step::Fail, Step::Fail]);
    let outcome = download(
        &fake,
        &s,
        "https://example.test/model.gguf",
        &part,
        &fin,
        250,
        &no_log,
        &mut |_, _| {},
    )
    .expect("download runs");

    assert_eq!(outcome, Outcome::Incomplete);
    assert_eq!(
        std::fs::read(&part).expect("part preserved"),
        vec![7u8; 50],
        "part file is preserved for a later resume"
    );
    assert!(!fin.exists(), "no final file for an incomplete download");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fetch_text_follows_redirect_and_rejects_404() {
    let fake = Fake::new(vec![
        redirect("https://example.test/feed/version.json"),
        respond(200, b"{\"versionCode\": 7}".to_vec()),
    ]);
    let text = fetch_text(&fake, &settings(), "https://example.test/feed/version.json")
        .expect("fetch runs");
    assert_eq!(text, "{\"versionCode\": 7}");

    let fake = Fake::new(vec![respond(404, Vec::new())]);
    let err = fetch_text(&fake, &settings(), "https://example.test/missing")
        .expect_err("404 is an error");
    assert_eq!(err.to_string(), "HTTP 404");
}

#[test]
fn update_with_unknown_size_is_refused() {
    let dir = test_dir("update-unknown");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");

    let fake = Fake::new(vec![]);
    let err = download_update(
        &fake,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        0,
        &no_log,
        &mut |_, _| {},
    )
    .expect_err("an update with an unknown size is refused");

    assert_eq!(err.to_string(), "update download incomplete");
    assert!(!fin.exists(), "no final file for a refused update");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn update_short_stream_resumes_and_completes_at_exact_size() {
    let dir = test_dir("update-resume-exact");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let full = payload();

    let logs: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let log = |line: &str| logs.borrow_mut().push(line.to_string());

    let fake = Fake::new(vec![
        respond(200, full[..100].to_vec()),
        respond(206, full[100..].to_vec()),
    ]);
    let outcome = download_update(
        &fake,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        full.len() as u64,
        &log,
        &mut |_, _| {},
    )
    .expect("update download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    assert_eq!(fake.ranges(), vec![None, Some(100)]);
    assert!(
        logs.borrow()
            .iter()
            .any(|line| line.contains("resuming at 100 of 250")),
        "log lines include the resume line: {:?}",
        logs.borrow()
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn update_short_on_every_attempt_never_completes() {
    let dir = test_dir("update-always-short");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let full = payload();

    let mut s = settings();
    s.update_max_attempts = 2;
    let fake = Fake::new(vec![
        respond(200, full[..100].to_vec()),
        respond(206, full[100..150].to_vec()),
    ]);
    let err = download_update(
        &fake,
        &s,
        "https://example.test/update.apk",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect_err("a short update on every attempt is an error");

    assert!(matches!(err, DlError::Incomplete));
    assert!(!fin.exists(), "no final file for an incomplete update");
    assert_eq!(
        std::fs::read(&part).expect("part preserved"),
        full[..150].to_vec(),
        "part file is preserved at 150 bytes for a later resume"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn update_oversized_part_is_discarded_and_restarted() {
    let dir = test_dir("update-oversized-part");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let full = payload();
    // A stale part from a different, larger download.
    std::fs::write(&part, vec![9u8; 300]).expect("seed part file");

    let fake = Fake::new(vec![respond(200, full.clone())]);
    let outcome = download_update(
        &fake,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        full.len() as u64,
        &no_log,
        &mut |_, _| {},
    )
    .expect("update download runs");

    assert_eq!(outcome, Outcome::Done);
    assert_eq!(std::fs::read(&fin).expect("read final"), full);
    assert_eq!(
        fake.ranges(),
        vec![None],
        "no Range sent, because the oversized part was discarded first"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn update_with_wrong_final_size_errors() {
    let dir = test_dir("update-short");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");

    let mut s = settings();
    s.update_max_attempts = 1;
    let fake = Fake::new(vec![respond(200, vec![1u8; 10])]);
    let err = download_update(
        &fake,
        &s,
        "https://example.test/update.apk",
        &part,
        &fin,
        25,
        &no_log,
        &mut |_, _| {},
    )
    .expect_err("short update is an error");

    assert_eq!(err.to_string(), "update download incomplete");
    assert!(!fin.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn download_once_reports_progress_with_expected_total() {
    let dir = test_dir("progress");
    let part = dir.join("model.gguf.part");
    let full = payload();

    let fake = Fake::new(vec![respond(200, full.clone())]);
    let mut seen: Vec<(u64, u64)> = Vec::new();
    let done = download_once(
        &fake,
        &settings(),
        "https://example.test/model.gguf",
        &part,
        0,
        full.len() as u64,
        &mut |d, t| seen.push((d, t)),
    )
    .expect("download_once runs");

    assert!(done);
    let last = seen.last().copied().expect("progress was reported");
    assert_eq!(last, (full.len() as u64, full.len() as u64));
    std::fs::remove_dir_all(&dir).ok();
}
