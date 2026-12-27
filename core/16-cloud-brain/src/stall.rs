//! The stream stall guard (KG18): the original's stream
//! stall timeout, ported to the streaming path.
//!
//! The original's shape (StreamRetrier.stallGuard in the
//! study clone): the SSE client's read timeout is infinite
//! by design, so a dead gateway that keeps the socket open
//! would hang a request forever. A watchdog watches proof
//! of life: every line read on the wire resets the window,
//! keep-alive comments and silent thinking included, so a
//! provider that is still working but quiet is never
//! mistaken for a dead one. Only when no bytes at all have
//! arrived for the whole window does the guard fire, and
//! it fires as a failure with a plain-words cause, never a
//! bare marker.
//!
//! This is not a run time limit. David's no-time-limits
//! law says a run is never killed by the clock while it
//! is working; the guard never fires on a slow but living
//! stream, because every arriving byte resets it. It fires
//! only on a stream that has stopped arriving at all.
//!
//! The guard is pure logic over caller-supplied clock
//! readings (milliseconds, any monotonic base), so tests
//! pin its behavior without sleeping. The shell owns the
//! watchdog thread and the socket; this module owns the
//! decision and the wording. Every window is a named
//! setting in pa-config (`provider_stream_stall_*`),
//! resolved through [`StallWindows::from_settings`].

use pa_config::Settings;

use crate::thinking_spec_table::is_local_host;

/// Saved value meaning "never cut a silent stream": the
/// original's Never picker choice.
pub const STALL_NEVER_SECONDS: u64 = 0;

/// The window used for Never: small enough that adding to
/// it cannot overflow, large enough that no real stream
/// reaches it.
pub const NO_STALL_LIMIT_MS: u64 = u64::MAX / 4;

/// The resolved windows for one stream, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StallWindows {
    /// False when the guard is switched off or the saved
    /// timeout is Never: the guard then never fires.
    pub enabled: bool,
    /// The silence window once output has started.
    pub timeout_ms: u64,
    /// The silence window before the first output. A
    /// reasoning request gets the longer of the plain
    /// window and the first-output setting, and a
    /// self-hosted door gets the longer still, exactly as
    /// the original resolves it.
    pub first_output_ms: u64,
}

impl StallWindows {
    /// Resolve the windows from the named settings for one
    /// door: `local` is the door's base URL being on this
    /// device or the local network, and `thinking` is the
    /// request actually asking the model to reason (the
    /// resolved level, not the stored pick).
    pub fn resolve(
        enabled: bool,
        timeout_seconds: u64,
        local_timeout_seconds: u64,
        first_output_seconds: u64,
        self_hosted_first_output_seconds: u64,
        min_seconds: u64,
        max_seconds: u64,
        local: bool,
        thinking: bool,
    ) -> Self {
        if !enabled || timeout_seconds == STALL_NEVER_SECONDS {
            return StallWindows {
                enabled: false,
                timeout_ms: NO_STALL_LIMIT_MS,
                first_output_ms: NO_STALL_LIMIT_MS,
            };
        }
        let base_seconds = if local {
            local_timeout_seconds
        } else {
            timeout_seconds
        };
        let timeout_ms = clamp_seconds(base_seconds, min_seconds, max_seconds) * 1000;
        let mut first_output_ms = timeout_ms;
        if thinking {
            first_output_ms = first_output_ms
                .max(clamp_seconds(first_output_seconds, min_seconds, max_seconds) * 1000);
        }
        if local {
            first_output_ms = first_output_ms.max(
                clamp_seconds(self_hosted_first_output_seconds, min_seconds, max_seconds) * 1000,
            );
        }
        StallWindows {
            enabled: true,
            timeout_ms,
            first_output_ms,
        }
    }

    /// Resolve from the app settings for one door URL.
    pub fn from_settings(settings: &Settings, base_url: &str, thinking: bool) -> Self {
        Self::resolve(
            settings.provider_stream_stall_enabled,
            settings.provider_stream_stall_timeout_seconds,
            settings.provider_stream_stall_local_timeout_seconds,
            settings.provider_stream_stall_first_output_seconds,
            settings.provider_stream_stall_self_hosted_first_output_seconds,
            settings.provider_stream_stall_min_seconds,
            settings.provider_stream_stall_max_seconds,
            is_local_host(base_url),
            thinking,
        )
    }
}

fn clamp_seconds(seconds: u64, min_seconds: u64, max_seconds: u64) -> u64 {
    if max_seconds == 0 || min_seconds > max_seconds {
        return seconds;
    }
    seconds.clamp(min_seconds, max_seconds)
}

/// "90s", "5 min" or "2 min 30s": the same wording the
/// original's Settings picker uses.
pub fn format_stall(ms: u64) -> String {
    let seconds = ms / 1000;
    let minutes = seconds / 60;
    let rest = seconds % 60;
    if seconds < 60 || (seconds < 120 && rest != 0) {
        format!("{seconds}s")
    } else if rest == 0 {
        format!("{minutes} min")
    } else {
        format!("{minutes} min {rest}s")
    }
}

/// The raw stall sentence, in the original's shape. This
/// is the machine-readable form the thread, the diag
/// channel, and [`is_stall_failure`] all recognize; the
/// words a person reads come from [`describe_stall`].
pub fn stalled_message(silent_ms: u64) -> String {
    format!(
        "Stream stalled - no data received for {} (timed out)",
        format_stall(silent_ms)
    )
}

/// The plain-words cause for a stall, in the original's
/// shape: it names who went quiet and says that running
/// tools never counts toward the window. `who` is the
/// model or provider name the status line names, or empty
/// for the plain "The model" lead.
pub fn describe_stall(who: &str, silent_ms: u64) -> String {
    let who = if who.trim().is_empty() {
        "The model"
    } else {
        who.trim()
    };
    format!(
        "{who} sent nothing for {} mid-reply, so the connection looked dead. \
         Running tools, commands and subagents never counts toward this.",
        format_stall(silent_ms)
    )
}

/// The short status-line form of the same cause.
pub fn describe_stall_for_status(who: &str, silent_ms: u64) -> String {
    let who = if who.trim().is_empty() {
        "The model"
    } else {
        who.trim()
    };
    format!(
        "{who} sent nothing for {}. Slow model? Raise the stall timeout in Settings.",
        format_stall(silent_ms)
    )
}

/// True for a failure text the stall guard produced, in
/// either the raw or the plain-words shape.
pub fn is_stall_failure(reason: Option<&str>) -> bool {
    match reason {
        Some(text) => {
            text.to_ascii_lowercase()
                .contains("stalled - no data received")
                || text.to_ascii_lowercase().contains("generation stalled")
                || text.to_ascii_lowercase().contains("sent nothing for")
        }
        None => false,
    }
}

/// A fired stall: how long the stream was silent and the
/// window that was in force, with both wordings ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stall {
    /// The window that ran out, in milliseconds.
    pub silent_ms: u64,
    /// The raw stall sentence ([`stalled_message`]).
    pub message: String,
    /// The plain-words cause for the thread.
    pub plain: String,
}

/// One stream's stall guard state.
///
/// The caller feeds it clock readings: [`StallGuard::touch`]
/// on every read from the wire (any bytes at all, a
/// keep-alive line included), [`StallGuard::note_output`]
/// when the stream produces real output (which also ends
/// the longer first-output window), and
/// [`StallGuard::check`] from a watchdog. Time is the
/// caller's monotonic milliseconds; the guard never reads
/// a clock itself.
#[derive(Debug, Clone)]
pub struct StallGuard {
    windows: StallWindows,
    last_activity_ms: u64,
    output_seen: bool,
    fired: bool,
    who: String,
}

impl StallGuard {
    /// A guard for one stream, starting its first window
    /// at `now_ms`.
    pub fn new(windows: StallWindows, who: &str, now_ms: u64) -> Self {
        StallGuard {
            windows,
            last_activity_ms: now_ms,
            output_seen: false,
            fired: false,
            who: who.to_owned(),
        }
    }

    /// Proof of life: bytes arrived on the wire. Any bytes
    /// count, a keep-alive comment included, exactly as
    /// the original's StreamActivity.touch.
    pub fn touch(&mut self, now_ms: u64) {
        if now_ms > self.last_activity_ms {
            self.last_activity_ms = now_ms;
        }
    }

    /// Real output arrived: the first-output window ends
    /// and the plain window governs from here.
    pub fn note_output(&mut self, now_ms: u64) {
        self.touch(now_ms);
        self.output_seen = true;
    }

    /// The window in force right now.
    pub fn current_window_ms(&self) -> u64 {
        if self.output_seen {
            self.windows.timeout_ms
        } else {
            self.windows.first_output_ms.max(self.windows.timeout_ms)
        }
    }

    /// Whether the guard has already fired.
    pub fn fired(&self) -> bool {
        self.fired
    }

    /// Ask whether the stream has been silent for the
    /// whole window in force. Returns the fired stall
    /// once; later checks return None, so a watchdog can
    /// poll freely.
    pub fn check(&mut self, now_ms: u64) -> Option<Stall> {
        if !self.windows.enabled || self.fired {
            return None;
        }
        let window = self.current_window_ms();
        if window >= NO_STALL_LIMIT_MS {
            return None;
        }
        let silent = now_ms.saturating_sub(self.last_activity_ms);
        if silent < window {
            return None;
        }
        self.fired = true;
        Some(Stall {
            silent_ms: window,
            message: stalled_message(window),
            plain: describe_stall(&self.who, window),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> StallWindows {
        // The shipped defaults: 15 minutes plain, 10 local,
        // 5 reasoning first output, 10 self-hosted first.
        StallWindows::resolve(true, 900, 600, 300, 600, 30, 3600, false, false)
    }

    #[test]
    fn defaults_match_the_original() {
        let s = Settings::default();
        let w = StallWindows::from_settings(&s, "https://api.example.com/v1", false);
        assert!(w.enabled);
        assert_eq!(w.timeout_ms, 900_000);
        assert_eq!(w.first_output_ms, 900_000);
        let local = StallWindows::from_settings(&s, "http://localhost:11434/v1", false);
        assert_eq!(local.timeout_ms, 600_000);
        assert_eq!(local.first_output_ms, 600_000);
        let thinking = StallWindows::from_settings(&s, "https://api.example.com/v1", true);
        assert_eq!(thinking.first_output_ms, 900_000);
    }

    #[test]
    fn reasoning_first_output_window_applies_when_it_is_longer() {
        // A short picked window with thinking on: the
        // first-output window is the 5 minute reasoning
        // window, not the picked 90 seconds.
        let w = StallWindows::resolve(true, 90, 600, 300, 600, 30, 3600, false, true);
        assert_eq!(w.timeout_ms, 90_000);
        assert_eq!(w.first_output_ms, 300_000);
    }

    #[test]
    fn never_and_disabled_never_fire() {
        for w in [
            StallWindows::resolve(false, 900, 600, 300, 600, 30, 3600, false, false),
            StallWindows::resolve(true, 0, 600, 300, 600, 30, 3600, false, false),
        ] {
            assert!(!w.enabled);
            let mut g = StallGuard::new(w, "The model", 0);
            assert!(g.check(u64::MAX / 2).is_none());
        }
    }

    #[test]
    fn windows_clamp_to_the_picker_range() {
        let w = StallWindows::resolve(true, 10, 600, 300, 600, 30, 3600, false, false);
        assert_eq!(w.timeout_ms, 30_000);
        let w = StallWindows::resolve(true, 7200, 600, 300, 600, 30, 3600, false, false);
        assert_eq!(w.timeout_ms, 3_600_000);
    }

    #[test]
    fn silent_stream_fires_with_the_plain_words_cause() {
        let mut g = StallGuard::new(windows(), "The model", 0);
        assert!(g.check(899_999).is_none());
        let stall = g.check(900_000).expect("the guard fires");
        assert_eq!(stall.silent_ms, 900_000);
        assert_eq!(
            stall.message,
            "Stream stalled - no data received for 15 min (timed out)"
        );
        assert!(stall.plain.contains("sent nothing for 15 min mid-reply"));
        assert!(stall.plain.contains("never counts toward this"));
        assert!(!stall.plain.contains("[generation failed]"));
        assert!(is_stall_failure(Some(&stall.message)));
        assert!(is_stall_failure(Some(&stall.plain)));
        // It fires once.
        assert!(g.check(1_800_000).is_none());
        assert!(g.fired());
    }

    #[test]
    fn slow_stream_that_keeps_arriving_never_fires() {
        // One keep-alive line every 60 seconds for an hour:
        // far past the window in total, never silent for it.
        let mut g = StallGuard::new(windows(), "The model", 0);
        let mut now = 0u64;
        for _ in 0..60 {
            now += 60_000;
            g.touch(now);
            assert!(g.check(now).is_none(), "fired at {now}");
        }
        assert!(!g.fired());
    }

    #[test]
    fn first_output_window_protects_a_reasoning_stream() {
        let w = StallWindows::resolve(true, 90, 600, 300, 600, 30, 3600, false, true);
        let mut g = StallGuard::new(w, "The model", 0);
        // Silent past the plain 90s window but inside the
        // 5 minute first-output window: no fire.
        assert!(g.check(120_000).is_none());
        // Once output lands, the plain window governs.
        g.note_output(200_000);
        assert!(g.check(289_999).is_none());
        assert!(g.check(290_000).is_some());
    }

    #[test]
    fn keep_alive_after_output_resets_the_plain_window() {
        let mut g = StallGuard::new(windows(), "The model", 0);
        g.note_output(10_000);
        g.touch(800_000);
        assert!(g.check(1_699_999).is_none());
        assert!(g.check(1_700_000).is_some());
    }

    #[test]
    fn format_stall_matches_the_picker_wording() {
        assert_eq!(format_stall(90_000), "90s");
        assert_eq!(format_stall(300_000), "5 min");
        assert_eq!(format_stall(150_000), "2 min 30s");
        assert_eq!(format_stall(45_000), "45s");
    }

    #[test]
    fn describe_stall_names_who_went_quiet() {
        let text = describe_stall("Stub Door", 90_000);
        assert!(text.starts_with("Stub Door sent nothing for 90s"));
        let text = describe_stall("", 90_000);
        assert!(text.starts_with("The model sent nothing for 90s"));
        let status = describe_stall_for_status("", 90_000);
        assert!(status.contains("Raise the stall timeout in Settings"));
    }
}
