//! State machine tests for the update download phases
//! (0.36.111): the seam where a surface decides whether a
//! Resume label or action may appear.
//!
//! The defect these tests pin: a fresh download used to
//! render the paused shape (Resume included) on its first
//! frame, because paused was guessed from "phase is
//! downloading and nothing is running at this instant".
//! Paused is now an explicit phase, and these tests hold
//! the transitions that keep Resume honest.

use std::cell::RefCell;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use pa_config::Settings;
use pa_downloader::{
    download_update_pausable, DlError, Response, Transport, UpdatePhase, UpdateStateMachine,
};

fn no_log(_: &str) {}

#[test]
fn fresh_start_enters_downloading_and_never_yields_resume() {
    let mut m = UpdateStateMachine::new();
    assert_eq!(m.phase(), UpdatePhase::Idle);
    assert!(!m.resume_visible());

    m.offer(&no_log);
    assert_eq!(m.phase(), UpdatePhase::Offering);
    assert!(!m.resume_visible());

    // The first transition a fresh download takes. There is
    // no intermediate state: the first rendered phase is
    // Downloading, and Resume is not visible in it.
    m.start_fresh(&no_log);
    assert_eq!(m.phase(), UpdatePhase::Downloading);
    assert!(!m.resume_visible());
    assert_eq!(m.pause_count(), 0);
    assert_eq!(m.phase().as_record(), "downloading");
}

#[test]
fn fresh_start_from_idle_also_never_yields_resume() {
    // A caller that skips the offer (the Settings row path)
    // still lands in Downloading first, never Paused.
    let mut m = UpdateStateMachine::new();
    m.start_fresh(&no_log);
    assert_eq!(m.phase(), UpdatePhase::Downloading);
    assert!(!m.resume_visible());
}

#[test]
fn pause_yields_resume_only_after_a_real_pause() {
    let mut m = UpdateStateMachine::new();
    m.start_fresh(&no_log);
    assert!(!m.resume_visible());

    assert!(m.pause(&no_log));
    assert_eq!(m.phase(), UpdatePhase::Paused);
    assert!(m.resume_visible());
    assert_eq!(m.pause_count(), 1);
    assert_eq!(m.phase().as_record(), "paused");
}

#[test]
fn resume_returns_to_downloading_and_hides_resume() {
    let mut m = UpdateStateMachine::new();
    m.start_fresh(&no_log);
    assert!(m.pause(&no_log));
    assert!(m.resume_visible());

    assert!(m.resume(&no_log));
    assert_eq!(m.phase(), UpdatePhase::Downloading);
    assert!(!m.resume_visible());
}

#[test]
fn pause_refuses_every_phase_except_downloading() {
    for start in [
        UpdatePhase::Idle,
        UpdatePhase::Offering,
        UpdatePhase::Paused,
        UpdatePhase::Verifying,
        UpdatePhase::Ready,
        UpdatePhase::Installing,
        UpdatePhase::Refused,
        UpdatePhase::Failed,
    ] {
        let mut m = UpdateStateMachine::restored(start);
        let before = m.phase();
        if start == UpdatePhase::Paused {
            // Restored paused carries its pause; a second
            // pause still refuses and changes nothing.
            assert!(!m.pause(&no_log));
        } else {
            assert!(!m.pause(&no_log), "pause from {start:?} must refuse");
        }
        assert_eq!(m.phase(), before);
    }
}

#[test]
fn resume_refuses_every_phase_except_paused() {
    for start in [
        UpdatePhase::Idle,
        UpdatePhase::Offering,
        UpdatePhase::Downloading,
        UpdatePhase::Verifying,
        UpdatePhase::Ready,
    ] {
        let mut m = UpdateStateMachine::restored(start);
        assert!(!m.resume(&no_log), "resume from {start:?} must refuse");
        assert_eq!(m.phase(), start);
        assert!(!m.resume_visible());
    }
}

#[test]
fn a_still_downloading_record_is_not_a_pause() {
    // Process death shape: the record says downloading and
    // nothing is running. The machine restored from that
    // record is in Downloading, not Paused, so Resume stays
    // hidden; the shell renders this as stopped, with a
    // Continue action, never Resume.
    let m = UpdateStateMachine::restored(UpdatePhase::Downloading);
    assert_eq!(m.phase(), UpdatePhase::Downloading);
    assert!(!m.resume_visible());
    assert_eq!(m.pause_count(), 0);
}

#[test]
fn verify_and_terminal_phases_hide_resume() {
    let mut m = UpdateStateMachine::new();
    m.start_fresh(&no_log);
    assert!(m.begin_verify(&no_log));
    assert_eq!(m.phase(), UpdatePhase::Verifying);
    assert!(!m.resume_visible());
    m.mark_ready(&no_log);
    assert_eq!(m.phase(), UpdatePhase::Ready);
    assert!(!m.resume_visible());
}

#[test]
fn transitions_emit_event_names_only() {
    let lines = RefCell::new(Vec::new());
    let log = |line: &str| lines.borrow_mut().push(line.to_string());
    let mut m = UpdateStateMachine::new();
    m.start_fresh(&log);
    assert!(m.pause(&log));
    assert!(m.resume(&log));
    let seen = lines.borrow().clone();
    assert_eq!(
        seen,
        vec![
            "update_state_fresh_start count=1".to_string(),
            "update_state_pause count=1".to_string(),
            "update_state_resume count=1".to_string(),
        ]
    );
}

// ---- The pausable engine: a stop ends the transfer paused --

struct OneShot {
    body: Vec<u8>,
}

impl Transport for OneShot {
    fn get(&self, _url: &str, _range_from: Option<u64>) -> Result<Response, DlError> {
        Ok(Response {
            status: 200,
            location: None,
            content_length: Some(self.body.len() as u64),
            content_range: None,
            body: Box::new(Cursor::new(self.body.clone())),
        })
    }

    fn get_range(&self, url: &str, start: u64, _end: u64) -> Result<Response, DlError> {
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

#[test]
fn pausable_update_download_stops_paused_and_keeps_the_part_file() {
    let dir = test_dir("pausable");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    // One payload far larger than the 64 KiB transfer
    // buffer, so the stop flag is consulted mid-transfer.
    let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let fake = OneShot { body: body.clone() };
    // The user pauses after the first progress report.
    let stop = AtomicBool::new(false);
    let settings = Settings {
        update_retry_sleep_ms: 0,
        ..Settings::default()
    };
    let err = download_update_pausable(
        &fake,
        &settings,
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut |_, _| stop.store(true, Ordering::SeqCst),
        &|| stop.load(Ordering::SeqCst),
    )
    .expect_err("a paused download ends in the paused error");
    assert!(matches!(err, DlError::Paused), "got {err}");
    // The part file is the resume point: some bytes landed,
    // fewer than the whole file, and nothing was renamed.
    let kept = std::fs::metadata(&part).expect("part file kept").len();
    assert!(kept > 0 && kept < body.len() as u64, "kept {kept}");
    assert!(!fin.exists());
}

#[test]
fn surface_poll_continues_through_paused_so_a_resume_is_seen() {
    // Regression test for the 0.36.111 proof findings. The
    // shell's poll is the only refresh a live update card
    // gets. A poll started by a Resume tap can land while
    // the record still says Paused (the resume worker has
    // not claimed the download yet); if the poll ended on
    // that tick, the card froze in the paused shape for the
    // whole resumed download (finding 1), and a poll that
    // landed in the same claim window on a fresh start
    // froze the downloading shape's progress text at its
    // first frame (finding 2). The continuation rule is
    // part of this seam: the Java shell mirrors it in
    // UpdatePrompt.pollContinues.
    assert!(UpdatePhase::Paused.surface_poll_continues());
    assert!(UpdatePhase::Downloading.surface_poll_continues());
    assert!(UpdatePhase::Verifying.surface_poll_continues());
}

#[test]
fn surface_poll_stops_on_standing_and_terminal_phases() {
    // Standing and terminal shapes are static, or another
    // surface owns them: the poll ends there. A surface
    // that opens in the paused shape never starts a poll,
    // so including Paused above does not poll a standing
    // pause forever; it only keeps a poll that a user
    // action or an in-flight phase already started.
    for phase in [
        UpdatePhase::Idle,
        UpdatePhase::Offering,
        UpdatePhase::Ready,
        UpdatePhase::Installing,
        UpdatePhase::Refused,
        UpdatePhase::Failed,
    ] {
        assert!(
            !phase.surface_poll_continues(),
            "{} must end the poll",
            phase.as_record()
        );
    }
}

#[test]
fn pausable_update_download_without_a_pause_completes() {
    let dir = test_dir("pausable-done");
    let part = dir.join("update.apk.part");
    let fin = dir.join("update.apk");
    let body: Vec<u8> = (0..250u32).map(|i| (i % 251) as u8).collect();
    let fake = OneShot { body: body.clone() };
    let settings = Settings {
        update_retry_sleep_ms: 0,
        ..Settings::default()
    };
    let outcome = download_update_pausable(
        &fake,
        &settings,
        "https://example.test/update.apk",
        &part,
        &fin,
        body.len() as u64,
        &no_log,
        &mut |_, _| {},
        &|| false,
    )
    .expect("an unpaused download completes");
    assert_eq!(format!("{outcome:?}"), "Done");
    assert_eq!(std::fs::read(&fin).expect("final file"), body);
}
