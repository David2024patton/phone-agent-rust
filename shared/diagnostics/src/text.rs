//! Plain text file helpers for the diagnostic log and step
//! marker: writing the step file and reading files back with
//! line and character caps.

use std::path::Path;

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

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
