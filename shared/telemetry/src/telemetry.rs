//! The `Telemetry` struct: switch, install id, payload, queue,
//! flush, and send.

use std::path::PathBuf;

use pa_config::Settings;
use uuid::Uuid;

use crate::payload;
use crate::poster::Poster;
use crate::queue::{self, QUEUE_FILE};

/// File name of the persisted on/off switch inside the files dir.
/// Content is exactly `"1"` (on) or `"0"` (off).
pub const PULSE_ON_FILE: &str = "pulse-on.txt";
/// File name of the persisted install id inside the files dir.
pub const INSTALL_ID_FILE: &str = "install-id.txt";

/// Character cap on the step marker inside a payload. The Java
/// passed 300 to its `readText` for `last-step.txt`.
pub const STEP_CAP_CHARS: usize = 300;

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
        payload::build_payload(
            &self.files_dir,
            &self.settings,
            &self.install_id(),
            event,
            app_version,
            device,
            android,
        )
    }

    /// Append one payload to `pulse-queue.txt`, dropping the
    /// OLDEST lines so at most `queue_cap` remain, exactly like
    /// the Java's `appendQueue`. IO errors are swallowed, like the
    /// Java's empty catch around its send body.
    pub fn enqueue(&self, payload: &str) {
        queue::append_capped(
            &self.path(QUEUE_FILE),
            payload,
            self.settings.queue_cap as usize,
        );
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
        queue::read_queue_file(&self.path(QUEUE_FILE))
    }

    fn write_queue(&self, lines: &[String]) {
        queue::write_queue_file(&self.path(QUEUE_FILE), lines);
    }
}

#[cfg(test)]
mod tests;
