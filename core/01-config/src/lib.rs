//! Module 01-config: Every named value in the app: limits, defaults, switches. Nothing hard coded anywhere else; every other module reads its settings from here.
//!
//! Port of the Java settings surface. The defaults match, value for
//! value, the constants that were spread across the Java sources:
//! `AppConfig.java` (pulse, heartbeat, generation caps, fit rules),
//! `DownloadService.java` (model download retry and timeout values),
//! `Updater.java` (self-update feed, retry and timeout values),
//! `MainActivity.java` plus `jni/bridge.cpp` (context size, threads,
//! batch, sampler, system prompt, step pulse cadence), and
//! `Telemetry.java` (pulse timeouts).
//!
//! This struct is the dashboard-ready settings surface: a JSON file
//! of overrides can replace any subset of the values at load time,
//! and [`Settings::save`] writes the full set back out as pretty
//! JSON so a settings screen can show exactly what is in effect.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Every named setting in the app, with the Java defaults.
///
/// The container-level `#[serde(default)]` means a JSON override
/// file only has to name the values it changes; every field it
/// leaves out falls back to the `Default` value below.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Our own collector on our own server. Never a vendor cloud.
    /// Java: `AppConfig.PULSE_URL`.
    pub pulse_url: String,
    /// Label that keeps random internet noise out of the collector.
    /// It is a knock, not a lock: pulses carry no chat content and
    /// no secrets, by design. Java: `AppConfig.PULSE_KEY`.
    pub pulse_key: String,
    /// Delay between telemetry heartbeat pulses, in milliseconds.
    /// Java: `AppConfig.HEARTBEAT_MS`.
    pub heartbeat_ms: u64,
    /// Cap on tokens generated per reply.
    /// Java: `AppConfig.MAX_TOKENS`.
    pub max_tokens: u32,
    /// How many diagnostic log lines ride along in a pulse.
    /// Java: `AppConfig.DIAG_TAIL_LINES`.
    pub diag_tail_lines: u32,
    /// Character cap on the diagnostic tail in a pulse.
    /// Java: `AppConfig.DIAG_TAIL_CHARS`.
    pub diag_tail_chars: u32,
    /// Cap on queued outbound pulses.
    /// Java: `AppConfig.QUEUE_CAP`.
    pub queue_cap: u32,
    /// Device fit rule for the model chooser: a model whose file is
    /// at most this fraction of the phone's total memory runs well.
    /// Java: `AppConfig.FIT_COMFORT`.
    pub fit_comfort: f64,
    /// Device fit rule for the model chooser: up to this fraction
    /// of total memory the model runs but crowds the phone; past
    /// that it does not get offered. Java: `AppConfig.FIT_TIGHT`.
    pub fit_tight: f64,

    /// Model download: total attempts before giving up.
    /// Java: the `attempt <= 30` loop bound in `DownloadService`.
    pub download_max_attempts: u32,
    /// Model download: sleep between attempts, in milliseconds.
    /// Java: `Thread.sleep(5000)` in `DownloadService`.
    pub download_retry_sleep_ms: u64,
    /// Model download: HTTP connect timeout, in milliseconds.
    /// Java: `setConnectTimeout(30000)` in `DownloadService`.
    pub connect_timeout_ms: u64,
    /// Model download: HTTP read timeout, in milliseconds.
    /// Java: `setReadTimeout(60000)` in `DownloadService`.
    pub read_timeout_ms: u64,
    /// Model download: read buffer size, in bytes.
    /// Java: `new byte[1 << 16]` in `DownloadService`.
    pub download_buffer_bytes: usize,
    /// Model download: maximum manual redirect hops followed.
    /// Java: the `hop < 6` loop bound in `DownloadService`.
    pub max_redirects: u32,
    /// Model download: minimum gap between progress notifications,
    /// in milliseconds. Java: `now - lastNotify > 1000` in
    /// `DownloadService`.
    pub progress_notify_ms: u64,

    /// Self-update: the public releases feed the app polls.
    /// Java: `Updater.FEED_URL`.
    pub feed_url: String,
    /// Self-update: total download attempts before giving up.
    /// Java: the `attempt <= 30` loop bound in `Updater`.
    pub update_max_attempts: u32,
    /// Self-update: sleep between attempts, in milliseconds.
    /// Java: `Thread.sleep(4000)` in `Updater`.
    pub update_retry_sleep_ms: u64,
    /// Self-update: feed fetch connect timeout, in milliseconds.
    /// Java: `setConnectTimeout(20000)` in `Updater.fetchText`.
    pub update_connect_timeout_ms: u64,
    /// Self-update: feed fetch read timeout, in milliseconds.
    /// Java: `setReadTimeout(30000)` in `Updater.fetchText`.
    pub update_read_timeout_ms: u64,

    /// Inference context size, in tokens.
    /// Java: `nativeLoad(path, 4096, 4)` in `MainActivity`.
    pub n_ctx: u32,
    /// Inference thread count.
    /// Java: `nativeLoad(path, 4096, 4)` in `MainActivity`.
    pub n_threads: u32,
    /// Inference batch size.
    /// Java: `cp.n_batch = 512` in `jni/bridge.cpp`.
    pub n_batch: u32,
    /// Sampler top-k cutoff.
    /// Java: `llama_sampler_init_top_k(40)` in `jni/bridge.cpp`.
    pub sampler_top_k: u32,
    /// Sampler top-p cutoff.
    /// Java: `llama_sampler_init_top_p(0.9f, 1)` in `jni/bridge.cpp`.
    pub sampler_top_p: f64,
    /// Sampler temperature.
    /// Java: `llama_sampler_init_temp(0.7f)` in `jni/bridge.cpp`.
    pub sampler_temp: f64,
    /// Sampler distribution seed.
    /// Java: `llama_sampler_init_dist(1234)` in `jni/bridge.cpp`.
    pub sampler_seed: u32,
    /// The system prompt sent with every chat.
    /// Java: the system message literal in `jni/bridge.cpp`.
    pub system_prompt: String,
    /// How many generated tokens pass between step marker pulses.
    /// Java: the `k % 32` step cadence in `jni/bridge.cpp`.
    pub step_pulse_tokens: u32,

    /// Telemetry pulse connect timeout, in milliseconds.
    /// Java: `setConnectTimeout(5000)` in `Telemetry`.
    pub pulse_connect_timeout_ms: u64,
    /// Telemetry pulse read timeout, in milliseconds.
    /// Java: `setReadTimeout(5000)` in `Telemetry`.
    pub pulse_read_timeout_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pulse_url: "https://pulse.itak.live/pulse".to_owned(),
            pulse_key: "phone-agent-pulse-v1".to_owned(),
            heartbeat_ms: 60_000,
            max_tokens: 1024,
            diag_tail_lines: 10,
            diag_tail_chars: 1500,
            queue_cap: 100,
            fit_comfort: 0.55,
            fit_tight: 0.75,

            download_max_attempts: 30,
            download_retry_sleep_ms: 5000,
            connect_timeout_ms: 30_000,
            read_timeout_ms: 60_000,
            download_buffer_bytes: 65_536,
            max_redirects: 6,
            progress_notify_ms: 1000,

            feed_url:
                "https://raw.githubusercontent.com/David2024patton/phone-agent-releases/main/version.json"
                    .to_owned(),
            update_max_attempts: 30,
            update_retry_sleep_ms: 4000,
            update_connect_timeout_ms: 20_000,
            update_read_timeout_ms: 30_000,

            n_ctx: 4096,
            n_threads: 4,
            n_batch: 512,
            sampler_top_k: 40,
            sampler_top_p: 0.9,
            sampler_temp: 0.7,
            sampler_seed: 1234,
            system_prompt:
                "You are a helpful assistant. Be expressive and natural; emojis are welcome when they fit the moment."
                    .to_owned(),
            step_pulse_tokens: 32,

            pulse_connect_timeout_ms: 5000,
            pulse_read_timeout_ms: 5000,
        }
    }
}

impl Settings {
    /// Load settings from a JSON override file at `path`.
    ///
    /// A missing file, an unreadable file, or bad JSON all mean
    /// plain defaults; this never panics, matching the Java app,
    /// which always ran on its compiled-in values. Fields the file
    /// does name override the matching defaults; fields it leaves
    /// out keep their defaults.
    pub fn load_or_default(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Settings::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Write the full settings set to `path` as pretty JSON, so a
    /// dashboard or settings screen can read and edit it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .expect("Settings always serializes: it is plain data");
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_config_defaults_match_java() {
        let s = Settings::default();
        assert_eq!(s.pulse_url, "https://pulse.itak.live/pulse");
        assert_eq!(s.pulse_key, "phone-agent-pulse-v1");
        assert_eq!(s.heartbeat_ms, 60_000);
        assert_eq!(s.max_tokens, 1024);
        assert_eq!(s.diag_tail_lines, 10);
        assert_eq!(s.diag_tail_chars, 1500);
        assert_eq!(s.queue_cap, 100);
        assert_eq!(s.fit_comfort, 0.55);
        assert_eq!(s.fit_tight, 0.75);
    }

    #[test]
    fn download_defaults_match_java() {
        let s = Settings::default();
        assert_eq!(s.download_max_attempts, 30);
        assert_eq!(s.download_retry_sleep_ms, 5000);
        assert_eq!(s.connect_timeout_ms, 30_000);
        assert_eq!(s.read_timeout_ms, 60_000);
        assert_eq!(s.download_buffer_bytes, 65_536);
        assert_eq!(s.max_redirects, 6);
        assert_eq!(s.progress_notify_ms, 1000);
    }

    #[test]
    fn updater_defaults_match_java() {
        let s = Settings::default();
        assert_eq!(
            s.feed_url,
            "https://raw.githubusercontent.com/David2024patton/phone-agent-releases/main/version.json"
        );
        assert_eq!(s.update_max_attempts, 30);
        assert_eq!(s.update_retry_sleep_ms, 4000);
        assert_eq!(s.update_connect_timeout_ms, 20_000);
        assert_eq!(s.update_read_timeout_ms, 30_000);
    }

    #[test]
    fn inference_defaults_match_java_and_bridge() {
        let s = Settings::default();
        assert_eq!(s.n_ctx, 4096);
        assert_eq!(s.n_threads, 4);
        assert_eq!(s.n_batch, 512);
        assert_eq!(s.sampler_top_k, 40);
        assert_eq!(s.sampler_top_p, 0.9);
        assert_eq!(s.sampler_temp, 0.7);
        assert_eq!(s.sampler_seed, 1234);
        assert_eq!(
            s.system_prompt,
            "You are a helpful assistant. Be expressive and natural; emojis are welcome when they fit the moment."
        );
        assert_eq!(s.step_pulse_tokens, 32);
    }

    #[test]
    fn telemetry_defaults_match_java() {
        let s = Settings::default();
        assert_eq!(s.pulse_connect_timeout_ms, 5000);
        assert_eq!(s.pulse_read_timeout_ms, 5000);
    }

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "pa-config-test-{}-{}.json",
            std::process::id(),
            tag
        ))
    }

    #[test]
    fn load_missing_file_gives_defaults() {
        let path = temp_path("missing");
        let _ = std::fs::remove_file(&path);
        assert_eq!(Settings::load_or_default(&path), Settings::default());
    }

    #[test]
    fn load_bad_json_gives_defaults() {
        let path = temp_path("bad");
        std::fs::write(&path, "{not json").unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, Settings::default());
    }

    #[test]
    fn load_partial_overrides_keep_other_defaults() {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"max_tokens": 2048, "sampler_temp": 0.2}"#).unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.max_tokens, 2048);
        assert_eq!(loaded.sampler_temp, 0.2);
        assert_eq!(loaded.n_ctx, Settings::default().n_ctx);
        assert_eq!(loaded.pulse_url, Settings::default().pulse_url);
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");
        let s = Settings {
            queue_cap: 7,
            system_prompt: "changed".to_owned(),
            ..Settings::default()
        };
        s.save(&path).unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, s);
    }

    #[test]
    fn save_writes_pretty_json() {
        let path = temp_path("pretty");
        Settings::default().save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(text.contains("\n  \"pulse_url\": \"https://pulse.itak.live/pulse\""));
        assert!(text.contains("\"fit_comfort\": 0.55"));
    }
}
