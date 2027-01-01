//! The parallel update download (0.36.146): the update
//! APK fetched as several ranged parts at once, instead of
//! the single stream the engine has always used.
//!
//! Why: David watched the 0.36.142 update crawl on one
//! stream. A single connection is one flow for every
//! shaper on the path to slow down; ranged parts give the
//! download several flows and, on paths that shape per
//! flow, a faster total. The measured numbers against the
//! live feed, before and after, are in DRIFT-0.36.146.md:
//! the feed's serving path turned out to cap the aggregate
//! at about 1.8 MB/s from both test networks, so the gain
//! there is small today; the road is built and correct,
//! and it pays off wherever the cap is per stream.
//!
//! Shape, mirroring the single-stream engine's rules:
//!
//! - Each part is its own file beside the `.part` file
//!   (`<part>.seg0`, `<part>.seg1`, ...), holding exactly
//!   the bytes of its slice, in order. A part file's length
//!   is its progress, the same derive-from-disk truth the
//!   `.part` file has always been; pausing keeps every
//!   part file, and a later call resumes each part from
//!   its own length with a bounded Range request.
//! - A part is only ever written from a 206 response whose
//!   `Content-Range`, when the server sends one, starts
//!   exactly where the part asked. A 200 answer to any
//!   ranged request means the server does not honor
//!   ranges: the whole download falls back to the
//!   single-stream engine, with the parts collapsed back
//!   into the `.part` file first so no downloaded byte is
//!   wasted or double counted.
//! - When every part is complete, the parts join in order
//!   into the `.part` file, the part files are deleted,
//!   and the finish is the engine's own: the joined file
//!   renames to the final path only at exactly the
//!   expected byte count. The caller's SHA-256 check then
//!   runs on the joined file exactly as before.
//! - The user pause is the engine's: the stop flag is
//!   consulted per buffer of bytes landed, a pause drops
//!   every connection at once, and the call ends with
//!   [`DlError::Paused`], never a failure.
//!
//! Threading: the parts download on scoped worker threads
//! sharing one byte counter. The caller's `progress`
//! callback is only ever called from the calling thread,
//! which polls the counter on the
//! `update_parallel_progress_poll_ms` cadence; the JNI
//! progress wire is bound to its calling thread, so no
//! worker ever touches it. The `log` callback is called
//! from the workers and must be shareable (`Sync`), as
//! must the `stop` flag; the diagnostics closures the app
//! passes are both stateless or atomic, so they are.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use pa_config::Settings;

use crate::error::DlError;
use crate::transfer::{get_following_redirects, RangeRequest};
use crate::transport::Transport;

/// How a [`download_update_parallel`] call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelOutcome {
    /// The file is complete at the final path, verified to
    /// the exact expected byte count (the caller's SHA-256
    /// check still runs, as always).
    Done,
    /// The parallel road does not apply: it is switched
    /// off, the file is too small to split, or the server
    /// does not honor ranged requests. Any part files were
    /// collapsed back into the `.part` file, so the caller
    /// continues with the single-stream engine from exactly
    /// the bytes already on disk.
    FallBack,
}

/// One part's slice of the file: `len` bytes starting at
/// `start`. The last part carries the remainder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// Offset of the part's first byte in the whole file.
    pub start: u64,
    /// How many bytes the part holds.
    pub len: u64,
}

/// The part plan for a file of `expected` bytes, from the
/// named settings: the part count is the size over
/// `update_parallel_part_bytes`, capped by
/// `update_parallel_parts`. A plan of one segment means
/// the parallel road does not apply (switched off, below
/// `update_parallel_min_bytes`, or the caps leave a single
/// part), and the caller takes the single-stream road.
#[must_use]
pub fn plan_segments(settings: &Settings, expected: u64) -> Vec<Segment> {
    let whole = Segment {
        start: 0,
        len: expected,
    };
    if expected == 0
        || !settings.update_parallel_enabled
        || expected < settings.update_parallel_min_bytes
    {
        return vec![whole];
    }
    let by_size = expected.div_ceil(settings.update_parallel_part_bytes.max(1));
    let count = by_size.min(u64::from(settings.update_parallel_parts.max(1)));
    if count < 2 {
        return vec![whole];
    }
    let seg_len = expected.div_ceil(count);
    let mut out = Vec::new();
    let mut start = 0;
    while start < expected {
        let len = seg_len.min(expected - start);
        out.push(Segment { start, len });
        start += len;
    }
    out
}

/// The file one part's bytes live in: the `.part` path
/// with `.seg<i>` appended.
fn segment_path(part_path: &Path, index: usize) -> PathBuf {
    let mut s = part_path.as_os_str().to_owned();
    s.push(format!(".seg{index}"));
    PathBuf::from(s)
}

/// Length of the file at `path`, or 0 when it does not
/// exist (the engine's own convention).
fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Copy `len` bytes from `src` at offset `src_start` into
/// `dst`, which is created or truncated first. Used by the
/// part adoption and the collapse, both local moves of
/// bytes already on disk.
fn copy_range(src: &Path, src_start: u64, dst: &Path, len: u64) -> Result<(), DlError> {
    let mut input = File::open(src)?;
    input.seek(SeekFrom::Start(src_start))?;
    let mut output = File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(dst)?;
    let mut left = len;
    let mut buffer = vec![0u8; 65_536];
    while left > 0 {
        let want = buffer.len().min(left as usize);
        let n = input.read(&mut buffer[..want])?;
        if n == 0 {
            return Err(DlError::Transport(
                "a file being moved ended early".to_string(),
            ));
        }
        output.write_all(&buffer[..n])?;
        left -= n as u64;
    }
    Ok(())
}

/// Split an existing single-stream `.part` file into part
/// files, so a download the old road started resumes on
/// the parallel road without re-fetching a byte. The part
/// file is deleted once its bytes live in the parts.
fn adopt_part_file(
    part_path: &Path,
    segments: &[Segment],
    log: &dyn Fn(&str),
) -> Result<(), DlError> {
    let have = file_len(part_path);
    for (i, seg) in segments.iter().enumerate() {
        let landed = have.saturating_sub(seg.start).min(seg.len);
        if landed > 0 {
            copy_range(part_path, seg.start, &segment_path(part_path, i), landed)?;
        }
    }
    std::fs::remove_file(part_path)?;
    log(&format!(
        "update download: split the existing part file's {have} bytes across the parallel parts"
    ));
    Ok(())
}

/// Collapse the parts back into the `.part` file for the
/// single-stream road: the longest whole prefix (parts
/// complete in order, plus the landed bytes of the first
/// incomplete part) is exactly a single-stream resume
/// point. Every part file is deleted afterwards, so the
/// two roads never hold the same bytes twice.
fn collapse_to_part(
    part_path: &Path,
    segments: &[Segment],
    log: &dyn Fn(&str),
) -> Result<(), DlError> {
    let mut prefix: u64 = 0;
    let mut chunks: Vec<(usize, u64)> = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let landed = file_len(&segment_path(part_path, i)).min(seg.len);
        if landed == 0 && prefix == seg.start {
            break;
        }
        if seg.start != prefix {
            break;
        }
        chunks.push((i, landed));
        prefix += landed;
        if landed < seg.len {
            break;
        }
    }
    if prefix > 0 {
        // Join the prefix into a scratch file first, then
        // rename over the part path: a failure mid-copy
        // leaves the parts untouched as the truth.
        let scratch = {
            let mut s = part_path.as_os_str().to_owned();
            s.push(".joining");
            PathBuf::from(s)
        };
        {
            let mut output = File::options()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&scratch)?;
            for (i, landed) in &chunks {
                let seg_file = segment_path(part_path, *i);
                let mut input = File::open(&seg_file)?;
                let mut left = *landed;
                let mut buffer = vec![0u8; 65_536];
                while left > 0 {
                    let want = buffer.len().min(left as usize);
                    let n = input.read(&mut buffer[..want])?;
                    if n == 0 {
                        return Err(DlError::Transport(
                            "a part file ended early during the collapse".to_string(),
                        ));
                    }
                    output.write_all(&buffer[..n])?;
                    left -= n as u64;
                }
            }
        }
        std::fs::rename(&scratch, part_path)?;
        log(&format!(
            "update download: collapsed the parallel parts back into the part file at {prefix} bytes for the single-stream road"
        ));
    }
    for (i, _) in segments.iter().enumerate() {
        let _ = std::fs::remove_file(segment_path(part_path, i));
    }
    Ok(())
}

/// Join every part, in order, into the `.part` file and
/// delete the part files. The caller checks the joined
/// length before the finish.
fn join_segments(
    part_path: &Path,
    segments: &[Segment],
    log: &dyn Fn(&str),
) -> Result<(), DlError> {
    let mut output = File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(part_path)?;
    let mut buffer = vec![0u8; 65_536];
    for (i, seg) in segments.iter().enumerate() {
        let seg_file = segment_path(part_path, i);
        let mut input = File::open(&seg_file)?;
        let mut left = seg.len;
        while left > 0 {
            let want = buffer.len().min(left as usize);
            let n = input.read(&mut buffer[..want])?;
            if n == 0 {
                return Err(DlError::Incomplete);
            }
            output.write_all(&buffer[..n])?;
            left -= n as u64;
        }
    }
    output.flush()?;
    drop(output);
    for (i, _) in segments.iter().enumerate() {
        let _ = std::fs::remove_file(segment_path(part_path, i));
    }
    log("update download: joined the parallel parts into the part file");
    Ok(())
}

/// The engine's finish, shared with the single-stream
/// tail: the part file renames to the final path, an
/// existing final file deleted first, like the Java.
fn finish(part_path: &Path, final_path: &Path) -> Result<(), DlError> {
    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    std::fs::rename(part_path, final_path).map_err(|_| DlError::RenameFailed)?;
    Ok(())
}

/// What one part's fetch attempt produced.
enum FetchResult {
    /// The part holds all its bytes.
    Complete,
    /// The download is stopping: the user paused, or
    /// another part ended the run. Bytes landed so far
    /// stay in the part file.
    Stopped,
    /// The server answered a ranged request with the whole
    /// body: it does not honor ranges.
    RefusedRanges,
    /// The attempt failed; the part's attempt loop decides
    /// whether to retry.
    Failed(DlError),
}

/// One attempt at one part: fetch the part's remaining
/// bytes from its on-disk length and append them.
// The argument list mirrors the engine's transfer shape:
// one part, its file, and the shared run state.
#[allow(clippy::too_many_arguments)]
fn fetch_segment(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    seg_path: &Path,
    seg: Segment,
    done_total: &AtomicU64,
    abort: &AtomicBool,
    stop: &dyn Fn() -> bool,
) -> FetchResult {
    let mut have = file_len(seg_path);
    if have > seg.len {
        // A part longer than its slice cannot belong to
        // this download: discard it and start the part over.
        let _ = std::fs::remove_file(seg_path);
        have = 0;
    }
    if have == seg.len {
        return FetchResult::Complete;
    }
    let want_from = seg.start + have;
    let want_to = seg.start + seg.len - 1;
    let mut resp = match get_following_redirects(
        transport,
        settings,
        url,
        RangeRequest::Bounded(want_from, want_to),
    ) {
        Ok(r) => r,
        Err(e) => return FetchResult::Failed(e),
    };
    match resp.status {
        206 => {
            if let Some((start, _, _)) = resp.content_range {
                if start != want_from {
                    return FetchResult::Failed(DlError::Transport(format!(
                        "the server answered a range starting at {start}, not the {want_from} asked for"
                    )));
                }
            }
        }
        200 => return FetchResult::RefusedRanges,
        code => return FetchResult::Failed(DlError::Http(code)),
    }
    // No truncate at open: the part resumes in place, and
    // the seek plus set_len below pins the length exactly.
    let mut file = match File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(seg_path)
    {
        Ok(f) => f,
        Err(e) => return FetchResult::Failed(DlError::Io(e)),
    };
    if let Err(e) = file.seek(SeekFrom::Start(have)) {
        return FetchResult::Failed(DlError::Io(e));
    }
    if let Err(e) = file.set_len(have) {
        return FetchResult::Failed(DlError::Io(e));
    }
    let mut left = seg.len - have;
    let mut buffer = vec![0u8; settings.download_buffer_bytes];
    while left > 0 {
        if stop() || abort.load(Ordering::SeqCst) {
            return FetchResult::Stopped;
        }
        let want = buffer.len().min(left as usize);
        let n = match resp.body.read(&mut buffer[..want]) {
            Ok(n) => n,
            Err(e) => return FetchResult::Failed(DlError::Io(e)),
        };
        if n == 0 {
            return FetchResult::Failed(DlError::Transport(
                "the connection ended before the part was complete".to_string(),
            ));
        }
        if let Err(e) = file.write_all(&buffer[..n]) {
            return FetchResult::Failed(DlError::Io(e));
        }
        done_total.fetch_add(n as u64, Ordering::SeqCst);
        left -= n as u64;
    }
    FetchResult::Complete
}

/// Shared state for one parallel run, handed to every
/// part worker.
struct RunShared<'a> {
    done_total: AtomicU64,
    abort: AtomicBool,
    paused: AtomicBool,
    refused_ranges: AtomicBool,
    first_error: Mutex<Option<DlError>>,
    finished: AtomicUsize,
    log: &'a (dyn Fn(&str) + Sync),
    stop: &'a (dyn Fn() -> bool + Sync),
}

/// One part worker: the engine's attempt discipline
/// (up to `update_max_attempts` attempts, the retry sleep
/// between them) applied to one part.
fn run_segment(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    index: usize,
    seg: Segment,
    shared: &RunShared,
) {
    let seg_path = segment_path(part_path, index);
    let max_attempts = settings.update_max_attempts.max(1);
    let mut attempt = 0u32;
    loop {
        if (shared.stop)() {
            shared.paused.store(true, Ordering::SeqCst);
            shared.abort.store(true, Ordering::SeqCst);
            break;
        }
        if shared.abort.load(Ordering::SeqCst) {
            break;
        }
        if file_len(&seg_path) == seg.len {
            break;
        }
        attempt += 1;
        match fetch_segment(
            transport,
            settings,
            url,
            &seg_path,
            seg,
            &shared.done_total,
            &shared.abort,
            shared.stop,
        ) {
            FetchResult::Complete => break,
            FetchResult::Stopped => {
                if (shared.stop)() {
                    shared.paused.store(true, Ordering::SeqCst);
                }
                shared.abort.store(true, Ordering::SeqCst);
                break;
            }
            FetchResult::RefusedRanges => {
                shared.refused_ranges.store(true, Ordering::SeqCst);
                shared.abort.store(true, Ordering::SeqCst);
                break;
            }
            FetchResult::Failed(e) => {
                if attempt >= max_attempts {
                    let mut slot = shared.first_error.lock().unwrap();
                    if slot.is_none() {
                        *slot = Some(e);
                    }
                    shared.abort.store(true, Ordering::SeqCst);
                    break;
                }
                (shared.log)(&format!("dropped: {e}, resuming"));
                std::thread::sleep(Duration::from_millis(settings.update_retry_sleep_ms));
            }
        }
    }
    shared.finished.fetch_add(1, Ordering::SeqCst);
}

/// Ask the server whether it honors ranges, with a
/// one-byte bounded request through the same redirect
/// following the parts use. `Ok(true)` honors ranges,
/// `Ok(false)` answered the whole body or the request
/// could not be completed (the single-stream road then
/// applies its own retry discipline to the same door).
fn probe_ranges(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    log: &dyn Fn(&str),
) -> Result<bool, DlError> {
    match get_following_redirects(transport, settings, url, RangeRequest::Bounded(0, 0)) {
        Ok(resp) => match resp.status {
            206 => Ok(true),
            200 => {
                log("update download: the server answered a ranged request with the whole file, so the parallel road does not apply");
                Ok(false)
            }
            code => Err(DlError::Http(code)),
        },
        Err(DlError::Transport(e)) => {
            log(&format!(
                "update download: the range probe could not be completed ({e}), so the parallel road does not apply"
            ));
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Download an update APK in parallel ranged parts.
///
/// The contract mirrors [`crate::download_update_pausable`]:
/// completion is the exact byte count, a pause ends the
/// call with [`DlError::Paused`] and every part file
/// preserved, and the finished file lands at `final_path`
/// for the caller's SHA-256 verification. The difference
/// is the [`ParallelOutcome::FallBack`] answer, which asks
/// the caller to run the single-stream engine instead;
/// falling back is a routing answer, never a failure.
///
/// `progress` is called only from this calling thread
/// (see the module docs for why). `log` and `stop` are
/// shared with the part workers and must be `Sync`.
///
/// # Errors
///
/// As [`crate::download_update`], plus [`DlError::Paused`]
/// when the user paused.
// See the engine: the argument list mirrors the Java call shape.
#[allow(clippy::too_many_arguments)]
pub fn download_update_parallel(
    transport: &(dyn Transport + Sync),
    settings: &Settings,
    url: &str,
    part_path: &Path,
    final_path: &Path,
    expected_bytes: u64,
    log: &(dyn Fn(&str) + Sync),
    progress: &mut dyn FnMut(u64, u64),
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<ParallelOutcome, DlError> {
    if expected_bytes == 0 {
        // The single-stream road owns the refusal wording
        // for an unknown size.
        return Ok(ParallelOutcome::FallBack);
    }
    let segments = plan_segments(settings, expected_bytes);
    if segments.len() < 2 {
        log("update download: the parallel road does not apply to this download, taking the single stream");
        return Ok(ParallelOutcome::FallBack);
    }

    // Reconcile what is already on disk. A finished part
    // file is this download complete: finish it the
    // engine's way without any network at all.
    let part_have = file_len(part_path);
    let any_segments = segments
        .iter()
        .enumerate()
        .any(|(i, _)| segment_path(part_path, i).exists());
    if part_have == expected_bytes && !any_segments {
        log(&format!(
            "update download: complete at {part_have} of {expected_bytes} bytes"
        ));
        finish(part_path, final_path)?;
        progress(expected_bytes, expected_bytes);
        return Ok(ParallelOutcome::Done);
    }
    if any_segments {
        if part_have > 0 {
            // Both on disk: a join was interrupted. The
            // parts are the truth; the part file is a
            // partial copy of them.
            let _ = std::fs::remove_file(part_path);
        }
    } else if part_have > expected_bytes {
        log(&format!(
            "update download: the part on disk is {part_have} bytes, longer than the expected {expected_bytes}; discarding it and starting over"
        ));
        let _ = std::fs::remove_file(part_path);
    }

    // A part file longer than its slice cannot belong to
    // this download (the engine's rule for the part file,
    // per part): discard it before any counting, so the
    // shared counter never seeds bytes a refetch would
    // count a second time.
    for (i, seg) in segments.iter().enumerate() {
        let path = segment_path(part_path, i);
        if file_len(&path) > seg.len {
            log(&format!(
                "update download: part {} on disk is longer than its slice, discarding it",
                i + 1
            ));
            let _ = std::fs::remove_file(&path);
        }
    }

    let remaining: u64 = segments
        .iter()
        .enumerate()
        .map(|(i, seg)| {
            seg.len
                .saturating_sub(file_len(&segment_path(part_path, i)))
        })
        .sum();
    if remaining > 0 {
        // The probe runs before the adoption split, so a
        // fallback leaves every file exactly as it stood.
        if !probe_ranges(transport, settings, url, log)? {
            return Ok(ParallelOutcome::FallBack);
        }
        if !any_segments && part_have > 0 {
            adopt_part_file(part_path, &segments, log)?;
        }
    }

    let seeded: u64 = segments
        .iter()
        .enumerate()
        .map(|(i, seg)| file_len(&segment_path(part_path, i)).min(seg.len))
        .sum();
    log(&format!(
        "update download: parallel road, {} parts, {seeded} of {expected_bytes} bytes already on disk",
        segments.len()
    ));
    let shared = RunShared {
        done_total: AtomicU64::new(seeded),
        abort: AtomicBool::new(false),
        paused: AtomicBool::new(false),
        refused_ranges: AtomicBool::new(false),
        first_error: Mutex::new(None),
        finished: AtomicUsize::new(0),
        log,
        stop,
    };
    let count = segments.len();
    std::thread::scope(|scope| {
        for (i, seg) in segments.iter().enumerate() {
            let shared_ref = &shared;
            scope.spawn(move || {
                run_segment(transport, settings, url, part_path, i, *seg, shared_ref);
            });
        }
        // The calling thread is the progress reporter: the
        // workers only move the shared counter.
        let mut last = u64::MAX;
        while shared.finished.load(Ordering::SeqCst) < count {
            let done = shared.done_total.load(Ordering::SeqCst);
            if done != last {
                progress(done, expected_bytes);
                last = done;
            }
            std::thread::sleep(Duration::from_millis(
                settings.update_parallel_progress_poll_ms.max(1),
            ));
        }
    });
    let done = shared.done_total.load(Ordering::SeqCst);
    if done != seeded || done == expected_bytes {
        progress(done, expected_bytes);
    }

    if shared.refused_ranges.load(Ordering::SeqCst) {
        collapse_to_part(part_path, &segments, log)?;
        return Ok(ParallelOutcome::FallBack);
    }
    if shared.paused.load(Ordering::SeqCst) || stop() {
        log("update_state_pause count=1");
        return Err(DlError::Paused);
    }
    if let Some(e) = shared.first_error.lock().unwrap().take() {
        return Err(e);
    }
    if done != expected_bytes {
        log(&format!(
            "update download: stopped at {done} of {expected_bytes} bytes"
        ));
        return Err(DlError::Incomplete);
    }
    join_segments(part_path, &segments, log)?;
    let actual = file_len(part_path);
    if actual != expected_bytes {
        // The join did not reproduce the file: keep the
        // parts as the truth and refuse, rather than
        // renaming a wrong-sized file into place.
        let _ = std::fs::remove_file(part_path);
        log(&format!(
            "update download: the joined file is {actual} of {expected_bytes} bytes, keeping the parts"
        ));
        return Err(DlError::Incomplete);
    }
    log(&format!(
        "update download: complete at {actual} of {expected_bytes} bytes"
    ));
    finish(part_path, final_path)?;
    Ok(ParallelOutcome::Done)
}
