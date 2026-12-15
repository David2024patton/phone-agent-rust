//! Shared module diagnostics: per-module debug channel. Every refusal
//! and decision emits its reason here in plain words.
//!
//! This is the Rust port of the Java shell diagnostics in
//! `MainActivity.diag()` plus the step marker file kept current by
//! the native bridge (`jni/bridge.cpp`):
//!
//! - `diag.log` in the app files dir gets one appended line per
//!   event, formatted `HH:mm:ss <msg>`, in local time.
//! - `last-step.txt` in the same dir holds the current step as
//!   plain text, truncated and rewritten on every step change. The
//!   bridge's signal handler writes `CRASH signal <n> during:
//!   <step>` into it when the native side dies, so the next launch
//!   can say where it stopped. Writers only have to keep the file
//!   current; the CRASH wording itself is the writer's choice,
//!   exactly as in the bridge.
//!
//! Every IO error is swallowed, matching the Java, which wrapped
//! all of this in `catch (Exception ignored)`. Diagnostics must
//! never take the app down.
//!
//! Standard library only, no external dependencies.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// File name of the appended diagnostic log inside the files dir.
pub const DIAG_LOG_FILE: &str = "diag.log";
/// File name of the current-step marker inside the files dir.
pub const STEP_FILE: &str = "last-step.txt";

const SECS_PER_DAY: i64 = 86_400;

/// Truncate `path` and write `text` into it, with no trailing
/// newline. This is the free-standing form of the bridge's
/// `write_step_file`, for callers (like a native bridge shim) that
/// hold a full path rather than a files dir. IO errors are ignored.
pub fn write_step_file(path: &Path, text: &str) {
    // fs::write creates or truncates, matching fopen(path, "w").
    let _ = std::fs::write(path, text);
}

/// Keep only the last `max_chars` characters of `s` when it is
/// longer than that. The Java originals measured and cut by
/// character count; this does the same on char boundaries so a
/// multi-byte character is never split.
fn keep_last_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    s.chars().skip(count - max_chars).collect()
}

/// Port of `Telemetry.tail()`: read every line of the file at
/// `path`, take the last `max_lines`, join them with `'\n'`, then
/// keep only the last `max_chars` characters when the joined text
/// is longer. A missing or unreadable file gives `""`.
pub fn tail_text(path: &Path, max_lines: usize, max_chars: usize) -> String {
    let Ok(content) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let from = lines.len().saturating_sub(max_lines);
    let joined = lines[from..].join("\n");
    keep_last_chars(&joined, max_chars)
}

/// Port of `Telemetry.readText()`: read the whole file at `path`
/// as text, trim it, then keep only the last `cap` characters when
/// it is longer. A missing or unreadable file gives `""`.
pub fn read_text_capped(path: &Path, cap: usize) -> String {
    let Ok(content) = std::fs::read_to_string(path) else {
        return String::new();
    };
    keep_last_chars(content.trim(), cap)
}

/// The on-device diagnostic log and step marker, rooted at one
/// files dir. Cheap to hold; every method does its own file IO and
/// swallows errors, exactly like the Java.
pub struct DiagLog {
    files_dir: PathBuf,
    utc_offset_secs: i64,
}

impl DiagLog {
    /// Create a log rooted at `files_dir`. `utc_offset_secs` is the
    /// device's local offset from UTC in seconds (for example
    /// -5 * 3600 for EST). The Java formatted the phone's local
    /// time; local time is a platform fact, so the caller supplies
    /// the offset rather than this crate guessing a timezone.
    pub fn new(files_dir: PathBuf, utc_offset_secs: i64) -> Self {
        Self {
            files_dir,
            utc_offset_secs,
        }
    }

    /// Path of the `diag.log` file.
    pub fn diag_path(&self) -> PathBuf {
        self.files_dir.join(DIAG_LOG_FILE)
    }

    /// Path of the `last-step.txt` file.
    pub fn step_path(&self) -> PathBuf {
        self.files_dir.join(STEP_FILE)
    }

    /// Append one line, `HH:mm:ss <msg>`, to `diag.log`, where the
    /// time is local time: the current UTC time shifted by the
    /// offset given at construction. Never panics; IO errors are
    /// swallowed like the Java's empty catch block.
    pub fn log(&self, msg: &str) {
        let line = format!("{} {}\n", self.local_time_hms(), msg);
        let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.diag_path())
        else {
            return;
        };
        let _ = file.write_all(line.as_bytes());
    }

    /// Truncate `last-step.txt` and write `text` as the current
    /// step, with no trailing newline, matching the bridge's
    /// `fopen(path, "w")` plus `fputs`. IO errors are swallowed.
    pub fn set_step(&self, text: &str) {
        write_step_file(&self.step_path(), text);
    }

    /// The trimmed content of `last-step.txt`, or `""` when the
    /// file is missing or unreadable, matching the Java `readFile`
    /// used on the step file.
    pub fn read_step(&self) -> String {
        match std::fs::read_to_string(self.step_path()) {
            Ok(content) => content.trim().to_string(),
            Err(_) => String::new(),
        }
    }

    /// Current local time as `HH:mm:ss`, computed from
    /// `SystemTime::now()` shifted by the configured UTC offset.
    fn local_time_hms(&self) -> String {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let day_secs = (now_secs + self.utc_offset_secs).rem_euclid(SECS_PER_DAY);
        let hours = day_secs / 3_600;
        let minutes = (day_secs % 3_600) / 60;
        let seconds = day_secs % 60;
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A unique empty subdirectory of the system temp dir, made
    /// with std only. Each test gets its own so they can run in
    /// parallel without stepping on each other.
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pa-diagnostics-test-{}-{tag}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create unique temp dir");
        dir
    }

    #[test]
    fn log_appends_timestamped_lines() {
        let dir = unique_temp_dir("log");
        let diag = DiagLog::new(dir.clone(), 0);
        diag.log("first event");
        diag.log("second event");

        let content = std::fs::read_to_string(dir.join(DIAG_LOG_FILE)).expect("diag.log written");
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "two appends, two lines: {content:?}");
        for (line, msg) in lines.iter().zip(["first event", "second event"]) {
            // Shape: two digits, colon, two digits, colon, two
            // digits, one space, then the message, as the Java's
            // SimpleDateFormat("HH:mm:ss") produced.
            let bytes = line.as_bytes();
            assert_eq!(bytes.len(), 8 + 1 + msg.len(), "line shape: {line:?}");
            assert!(bytes[0].is_ascii_digit() && bytes[1].is_ascii_digit());
            assert_eq!(bytes[2], b':');
            assert!(bytes[3].is_ascii_digit() && bytes[4].is_ascii_digit());
            assert_eq!(bytes[5], b':');
            assert!(bytes[6].is_ascii_digit() && bytes[7].is_ascii_digit());
            assert_eq!(bytes[8], b' ');
            assert_eq!(&line[9..], msg);
            let hour: u32 = line[0..2].parse().expect("hour parses");
            assert!(hour < 24, "hour in range: {line:?}");
        }
        assert!(content.ends_with('\n'), "each line newline terminated");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn log_never_panics_on_missing_dir() {
        // The Java swallowed IO errors; a files dir that does not
        // exist must be a silent no-op, not a panic.
        let dir = std::env::temp_dir().join("pa-diagnostics-test-no-such-dir-xyz");
        let diag = DiagLog::new(dir, 0);
        diag.log("goes nowhere");
        diag.set_step("also nowhere");
        assert_eq!(diag.read_step(), "");
    }

    #[test]
    fn step_round_trip_and_truncation() {
        let dir = unique_temp_dir("step");
        let diag = DiagLog::new(dir.clone(), 0);

        assert_eq!(diag.read_step(), "", "missing step file reads as empty");

        diag.set_step("loading model");
        assert_eq!(diag.read_step(), "loading model");

        // A second write truncates rather than appending, and the
        // CRASH note convention from the bridge round trips as
        // plain text the next launch can check with startsWith.
        diag.set_step("CRASH signal 11 during: loading model");
        assert_eq!(diag.read_step(), "CRASH signal 11 during: loading model");
        let raw = std::fs::read_to_string(dir.join(STEP_FILE)).expect("step file written");
        assert_eq!(raw, "CRASH signal 11 during: loading model");

        // read_step trims, like the Java readFile.
        diag.set_step("  padded step \n");
        assert_eq!(diag.read_step(), "padded step");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn write_step_file_free_function() {
        let dir = unique_temp_dir("freefn");
        let path = dir.join("custom-step.txt");
        write_step_file(&path, "bridge ready");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "bridge ready");
        write_step_file(&path, "idle");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "idle");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tail_takes_last_lines_then_last_chars() {
        let dir = unique_temp_dir("tail");
        let path = dir.join("diag.log");
        std::fs::write(&path, "one\ntwo\nthree\nfour\nfive\n").unwrap();

        assert_eq!(tail_text(&path, 10, 1500), "one\ntwo\nthree\nfour\nfive");
        assert_eq!(tail_text(&path, 2, 1500), "four\nfive");
        // Char cap keeps the LAST characters of the joined text.
        assert_eq!(tail_text(&path, 2, 4), "five");
        assert_eq!(tail_text(&path, 2, 6), "r\nfive");
        assert_eq!(tail_text(&path, 0, 1500), "");
        assert_eq!(tail_text(&path, 2, 0), "");

        // Missing file means "".
        assert_eq!(tail_text(&dir.join("nope.log"), 10, 1500), "");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn read_text_capped_trims_then_keeps_last_chars() {
        let dir = unique_temp_dir("capped");
        let path = dir.join("last-step.txt");
        std::fs::write(&path, "  hello world  \n").unwrap();

        assert_eq!(read_text_capped(&path, 300), "hello world");
        assert_eq!(read_text_capped(&path, 5), "world");
        assert_eq!(read_text_capped(&path, 0), "");

        assert_eq!(read_text_capped(&dir.join("nope.txt"), 300), "");
        std::fs::remove_dir_all(&dir).ok();
    }
}
