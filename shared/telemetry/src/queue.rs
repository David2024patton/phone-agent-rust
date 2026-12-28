//! The store-and-forward pulse queue file: read, append with a
//! cap, and rewrite.

use std::path::Path;

/// File name of the store-and-forward queue inside the files dir.
/// One JSON payload per line, oldest first.
pub const QUEUE_FILE: &str = "pulse-queue.txt";

/// Queue lines, oldest first. Empty lines are skipped, like
/// the Java's `readQueue`. A missing file means an empty queue.
pub(crate) fn read_queue_file(path: &Path) -> Vec<String> {
    match std::fs::read_to_string(path) {
        Ok(content) => content
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Rewrite the queue file with exactly `lines`, one per line.
pub(crate) fn write_queue_file(path: &Path, lines: &[String]) {
    let mut out = String::new();
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
    let _ = std::fs::write(path, out);
}

/// Append one payload to the queue at `path`, dropping the
/// OLDEST lines so at most `cap` remain, exactly like the Java's
/// `appendQueue`. IO errors are swallowed, like the Java's empty
/// catch around its send body.
pub(crate) fn append_capped(path: &Path, payload: &str, cap: usize) {
    let mut lines = read_queue_file(path);
    lines.push(payload.to_string());
    while lines.len() > cap {
        lines.remove(0);
    }
    write_queue_file(path, &lines);
}
