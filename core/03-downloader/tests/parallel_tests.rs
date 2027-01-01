//! Parallel download tests driven by a fake transport
//! that serves one payload and honors bounded ranges the
//! way the live feed's nginx does. No network.
//!
//! The shapes pinned: the part plan from the named
//! settings; a parallel download landing byte for byte;
//! resume from part files already on disk; adoption of a
//! single-stream `.part` file without re-fetching a byte;
//! a pause preserving every part; a server that refuses
//! ranges falling back with the disk state untouched; a
//! 206 for the wrong range never landing; a dropped
//! connection retried per part.

use std::collections::HashSet;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pa_config::Settings;
use pa_downloader::{
    download_update_parallel, plan_segments, DlError, ParallelOutcome, Response, Transport,
    UreqTransport,
};

/// A reader that flips the shared stop flag once the
/// server has served its byte budget, so the pause test
/// stops the download deterministically mid-flight.
struct GatedReader {
    inner: Cursor<Vec<u8>>,
    served: Arc<AtomicU64>,
    budget: u64,
    flag: Arc<AtomicBool>,
}

impl std::io::Read for GatedReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if self.served.fetch_add(n as u64, Ordering::SeqCst) + n as u64 >= self.budget {
            self.flag.store(true, Ordering::SeqCst);
        }
        Ok(n)
    }
}

/// A payload server: serves `body`, honoring ranges unless
/// told not to, and records every bounded range it was
/// asked for.
struct RangeServer {
    body: Vec<u8>,
    honor_ranges: bool,
    wrong_range: bool,
    fail_once_starts: Mutex<HashSet<u64>>,
    bounded_asks: Mutex<Vec<(u64, u64)>>,
    gate: Option<(Arc<AtomicU64>, u64, Arc<AtomicBool>)>,
}

impl RangeServer {
    fn new(body: Vec<u8>) -> Self {
        RangeServer {
            body,
            honor_ranges: true,
            wrong_range: false,
            fail_once_starts: Mutex::new(HashSet::new()),
            bounded_asks: Mutex::new(Vec::new()),
            gate: None,
        }
    }

    fn asks(&self) -> Vec<(u64, u64)> {
        self.bounded_asks.lock().unwrap().clone()
    }
}

impl Transport for RangeServer {
    fn get(&self, _url: &str, range_from: Option<u64>) -> Result<Response, DlError> {
        let total = self.body.len() as u64;
        match range_from {
            Some(n) if n > 0 && self.honor_ranges => Ok(Response {
                status: 206,
                location: None,
                content_length: Some(total - n),
                content_range: Some((n, total - 1, total)),
                body: Box::new(Cursor::new(self.body[n as usize..].to_vec())),
            }),
            _ => Ok(Response {
                status: 200,
                location: None,
                content_length: Some(total),
                content_range: None,
                body: Box::new(Cursor::new(self.body.clone())),
            }),
        }
    }

    fn get_range(&self, _url: &str, start: u64, end: u64) -> Result<Response, DlError> {
        self.bounded_asks.lock().unwrap().push((start, end));
        {
            let mut fails = self.fail_once_starts.lock().unwrap();
            if fails.remove(&start) {
                return Err(DlError::Transport("connection dropped".to_string()));
            }
        }
        let total = self.body.len() as u64;
        if !self.honor_ranges {
            return Ok(Response {
                status: 200,
                location: None,
                content_length: Some(total),
                content_range: None,
                body: Box::new(Cursor::new(self.body.clone())),
            });
        }
        let served_start = if self.wrong_range { start + 1 } else { start };
        let slice = if served_start > end {
            Vec::new()
        } else {
            self.body[served_start as usize..=end as usize].to_vec()
        };
        let slice_len = slice.len() as u64;
        let body: Box<dyn std::io::Read> = match &self.gate {
            Some((served, budget, flag)) => Box::new(GatedReader {
                inner: Cursor::new(slice),
                served: served.clone(),
                budget: *budget,
                flag: flag.clone(),
            }),
            None => Box::new(Cursor::new(slice)),
        };
        Ok(Response {
            status: 206,
            location: None,
            content_length: Some(slice_len),
            content_range: Some((served_start, end, total)),
            body,
        })
    }
}

static DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

fn test_dir(name: &str) -> PathBuf {
    let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "pa-parallel-test-{}-{name}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create test dir");
    dir
}

/// Settings that split a 1 MB payload into four parts,
/// with the retry sleeps at zero so tests run instantly.
fn settings() -> Settings {
    Settings {
        update_parallel_enabled: true,
        update_parallel_parts: 4,
        update_parallel_part_bytes: 250_000,
        update_parallel_min_bytes: 1,
        update_parallel_progress_poll_ms: 1,
        update_retry_sleep_ms: 0,
        update_max_attempts: 3,
        ..Settings::default()
    }
}

/// A deterministic 1,000,000 byte payload.
fn payload() -> Vec<u8> {
    (0..1_000_000u32).map(|i| (i % 251) as u8).collect()
}

fn no_log(_: &str) {}
fn never_stop() -> bool {
    false
}

#[test]
fn ureq_transport_is_sync() {
    fn is_sync<T: Sync>() {}
    is_sync::<UreqTransport>();
}

#[test]
fn plan_honors_the_named_caps() {
    let s = settings();
    // Too small to split under the default minimum.
    let mut small = settings();
    small.update_parallel_min_bytes = 8_388_608;
    assert_eq!(plan_segments(&small, 1_000_000).len(), 1);
    // Switched off.
    let mut off = settings();
    off.update_parallel_enabled = false;
    assert_eq!(plan_segments(&off, 1_000_000).len(), 1);
    // Four parts of 250,000 cover the payload exactly.
    let plan = plan_segments(&s, 1_000_000);
    assert_eq!(plan.len(), 4);
    assert_eq!(plan[0].start, 0);
    assert_eq!(plan[3].start, 750_000);
    assert_eq!(plan.iter().map(|p| p.len).sum::<u64>(), 1_000_000);
    // The part count cap wins over the part size.
    let mut capped = settings();
    capped.update_parallel_parts = 2;
    assert_eq!(plan_segments(&capped, 1_000_000).len(), 2);
}

#[test]
fn parallel_download_lands_byte_for_byte() {
    let dir = test_dir("complete");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    let server = RangeServer::new(body.clone());
    let mut progress = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    )
    .expect("parallel download");
    assert_eq!(outcome, ParallelOutcome::Done);
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
    assert!(!part.exists(), "the part file renamed away");
    for i in 0..4 {
        assert!(
            !dir.join(format!("update.apk.part.seg{i}")).exists(),
            "part file {i} deleted after the join"
        );
    }
    // Apart from the one-byte probe at 0, each part was
    // asked for exactly once, at its own slice.
    let mut covered: Vec<(u64, u64)> = server
        .asks()
        .into_iter()
        .filter(|(s, e)| !(*s == 0 && *e == 0))
        .collect();
    covered.sort();
    assert_eq!(
        covered,
        vec![
            (0, 249_999),
            (250_000, 499_999),
            (500_000, 749_999),
            (750_000, 999_999)
        ]
    );
}

#[test]
fn resume_continues_from_part_files_on_disk() {
    let dir = test_dir("resume");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    // Part 0 complete, part 1 half landed, parts 2 and 3
    // absent: the resume must only fetch what is missing.
    std::fs::write(dir.join("update.apk.part.seg0"), &body[0..250_000]).unwrap();
    std::fs::write(dir.join("update.apk.part.seg1"), &body[250_000..375_000]).unwrap();
    let server = RangeServer::new(body.clone());
    let mut progress = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    )
    .expect("parallel resume");
    assert_eq!(outcome, ParallelOutcome::Done);
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
    let asks = server.asks();
    assert!(
        asks.iter().all(|(s, _)| *s >= 375_000 || *s == 0),
        "no already-landed byte was fetched again: {asks:?}"
    );
    assert!(asks.contains(&(375_000, 499_999)));
}

#[test]
fn adoption_splits_a_single_stream_part_without_refetching() {
    let dir = test_dir("adopt");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    // The old road left 400,000 bytes in the part file.
    std::fs::write(&part, &body[..400_000]).unwrap();
    let server = RangeServer::new(body.clone());
    let mut progress = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    )
    .expect("parallel adoption");
    assert_eq!(outcome, ParallelOutcome::Done);
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
    let asks = server.asks();
    assert!(
        asks.iter().all(|(s, _)| *s >= 400_000 || *s == 0),
        "the adopted bytes were not fetched again: {asks:?}"
    );
}

#[test]
fn refused_ranges_fall_back_with_the_disk_untouched() {
    let dir = test_dir("fallback");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    std::fs::write(&part, &body[..300_000]).unwrap();
    let mut server = RangeServer::new(body.clone());
    server.honor_ranges = false;
    let mut progress = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    )
    .expect("fallback answer");
    assert_eq!(outcome, ParallelOutcome::FallBack);
    // The probe runs before any split: the single-stream
    // part file stands exactly as it was, ready for the
    // single-stream engine to resume.
    assert_eq!(std::fs::read(&part).expect("part file"), body[..300_000]);
    assert!(!fin.exists());
}

#[test]
fn a_wrong_range_answer_never_lands() {
    let dir = test_dir("wrong-range");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    let mut server = RangeServer::new(body.clone());
    server.wrong_range = true;
    let mut progress = |_: u64, _: u64| {};
    let result = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    );
    assert!(
        result.is_err(),
        "a wrong-range server must not complete: {result:?}"
    );
    assert!(!fin.exists(), "no final file from wrong bytes");
}

#[test]
fn a_dropped_connection_retries_per_part() {
    let dir = test_dir("retry");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    let server = RangeServer::new(body.clone());
    // The first fetch of part 2 drops; its retry succeeds.
    server.fail_once_starts.lock().unwrap().insert(500_000);
    let mut progress = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &never_stop,
    )
    .expect("parallel retry");
    assert_eq!(outcome, ParallelOutcome::Done);
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
}

#[test]
fn pause_keeps_every_part_and_resume_finishes() {
    let dir = test_dir("pause");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body = payload();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let served = Arc::new(AtomicU64::new(0));
    // The gate: once 200,000 bytes have been served across
    // all parts, the stop flag flips and every worker
    // pauses at its next buffer.
    let mut server = RangeServer::new(body.clone());
    server.gate = Some((served, 200_000, stop_flag.clone()));
    let flag = stop_flag.clone();
    let stop = move || flag.load(Ordering::SeqCst);
    let mut progress = |_: u64, _: u64| {};
    let result = download_update_parallel(
        &server,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress,
        &stop,
    );
    assert!(
        matches!(result, Err(DlError::Paused)),
        "a pause ends paused, not failed: {result:?}"
    );
    assert!(!fin.exists());
    let landed: u64 = (0..4)
        .map(|i| {
            std::fs::metadata(dir.join(format!("update.apk.part.seg{i}")))
                .map(|m| m.len())
                .unwrap_or(0)
        })
        .sum();
    assert!(
        landed > 0 && landed < 1_000_000,
        "parts hold a partial download: {landed}"
    );

    // Resume with the gate gone: the parts finish the
    // file between them.
    let server2 = RangeServer::new(body.clone());
    let mut progress2 = |_: u64, _: u64| {};
    let outcome = download_update_parallel(
        &server2,
        &settings(),
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut progress2,
        &never_stop,
    )
    .expect("parallel resume after pause");
    assert_eq!(outcome, ParallelOutcome::Done);
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
}
