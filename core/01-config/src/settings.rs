//! The [`Settings`] struct and its defaults: every named value
//! in the app, with the Java default for each one.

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
    /// Speed-first recommendation rule for the model chooser:
    /// the biggest model badged Recommended is the largest
    /// comfortable model whose file is at most this fraction of
    /// the phone's total memory. This rule is about typing
    /// speed, not memory fit: on a phone processor, typing slows
    /// down as the model grows, long before memory runs out
    /// (David's finding, 2026-12-20: the Balanced 2B typed too
    /// slow on his 8 GB phone even though it used only about a
    /// sixth of its memory). The fit fractions above stay the
    /// safety line for what gets offered at all; this one only
    /// moves the badge. If no comfortable model is this small a
    /// share of memory (a small phone), the smallest comfortable
    /// model is still the pick.
    pub recommend_speed_fraction: f64,
    /// Chip class by SoC name, for the Local models "Suggested for
    /// your phone" subtitle. Keys are the exact strings Android
    /// reports as `Build.SOC_MODEL` (API 31+); values are the
    /// plain-words class phrase the subtitle prints, for example
    /// "entry-level chip". A SoC with no entry here gets no chip
    /// fact in the subtitle at all: the class is never guessed
    /// from a marketing model name. The chooser JSON carries this
    /// mapping to the shell (see app-core's chooser module).
    pub chip_class_by_soc: Vec<(String, String)>,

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

    /// Cloud provider: HTTP connect timeout for a chat or probe
    /// request to an OpenAI-compatible endpoint, in milliseconds.
    /// Java: read through `Core.nativeProviderConfigJson` by the
    /// provider client in the shell.
    pub provider_connect_timeout_ms: u64,
    /// Cloud provider: HTTP read timeout for a chat request, in
    /// milliseconds. Long on purpose: a slow first token on a
    /// free door is normal, not a hang.
    /// Java: read through `Core.nativeProviderConfigJson`.
    pub provider_read_timeout_ms: u64,
    /// Cloud provider: HTTP timeout for a connection probe (the
    /// short test request that checks a door answers), in
    /// milliseconds. Java: read through
    /// `Core.nativeProviderConfigJson`.
    pub provider_probe_timeout_ms: u64,
    /// Cloud provider: token cap on a connection probe reply, so
    /// a probe costs almost nothing.
    /// Java: read through `Core.nativeProviderConfigJson`.
    pub provider_probe_max_tokens: u32,
    /// Cloud provider: how long a streaming reply may sit silent
    /// (no chunk at all) before the stream counts as stalled, in
    /// milliseconds. Java: read through
    /// `Core.nativeProviderConfigJson`.
    pub provider_stream_idle_timeout_ms: u64,
    /// Provider router: how long a door may take to produce its
    /// first reply token before the router treats it as slow and
    /// moves on, in milliseconds. From the Jarvis study: their
    /// first-token line is 6 seconds. Java: read through the
    /// router config JSON (`pa_provider_router::config_json`);
    /// the dashboard router surface shows it as the first-token
    /// timeout.
    pub router_first_token_timeout_ms: u64,
    /// Provider router: how long a slow door, or a door that
    /// failed mid-stream, is skipped before the router tries it
    /// again, in milliseconds. From the Jarvis study: their
    /// backoff is 30 seconds. Java: read through the router
    /// config JSON; the dashboard router surface shows it as
    /// the slow-door backoff.
    pub router_slow_backoff_ms: u64,
    /// Provider router: bounded retries of the same door on an
    /// ordinary rate limit before the router switches doors.
    /// Quota exhaustion never retries; it switches at once.
    /// Java: read through the router config JSON; the dashboard
    /// router surface shows it as the rate-limit retry count.
    pub router_rate_limit_retries: u32,
    /// Provider router: delay between same-door retries on an
    /// ordinary rate limit, in milliseconds. Java: read through
    /// the router config JSON; the dashboard router surface
    /// shows it as the rate-limit retry delay.
    pub router_rate_limit_retry_delay_ms: u64,
    /// Provider router: cap on door switches inside one turn,
    /// so a bad day on the free shelf cannot bounce a reply
    /// forever before the local fallback takes over. Java:
    /// read through the router config JSON; the dashboard
    /// router surface shows it as the max switches per turn.
    pub router_max_switches_per_turn: u32,
    /// Model catalog: the models.dev feed the cloud brain
    /// reads for real context windows, prices, and capability
    /// flags across providers. Java: read through the catalog
    /// config surface.
    pub catalog_url: String,
    /// Model catalog: how often a cached catalog is refreshed
    /// from the feed, in hours. Java: read through the catalog
    /// config surface.
    pub catalog_refresh_interval_hours: u64,
    /// Model catalog: fetch timeout for one catalog download,
    /// in milliseconds. Java: read through the catalog config
    /// surface.
    pub catalog_fetch_timeout_ms: u64,
    /// Model catalog: sanity ceiling on a published context
    /// window or output limit, in tokens. A published value
    /// above this is refused down to 0 (unknown) by the
    /// catalog parser, never handed on. Java: read through
    /// the catalog config surface.
    pub catalog_window_sanity_max: u64,
    /// Model catalog: the date the snapshot bundled with the
    /// cloud brain was taken from the feed, ISO format. The
    /// snapshot is a fallback for before the first refresh;
    /// this date says how stale that fallback can be.
    /// Java: read through the catalog config surface.
    pub catalog_snapshot_date: String,
    /// Data classes that must never leave the phone for a cloud
    /// provider. Named data only this phase: nothing reads this
    /// list yet, and enforcement lands with the later phases
    /// that route work off the device. Java: the provider
    /// settings surface reads the class names from here.
    pub never_offload_classes: Vec<String>,
    /// Pals (Phase 4): the master switch for the Pal presets
    /// feature, with `pals_enabled = false` in the settings file
    /// as its named opt-out. When off, the Pals core exports
    /// answer an empty state and refuse saves, and the shell
    /// shows no Pals. Java: read through `Core.nativePalsData`
    /// by the Pals store face.
    pub pals_enabled: bool,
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
            recommend_speed_fraction: 0.10,
            chip_class_by_soc: vec![
                // Flagship tier SoCs.
                ("SM8750".to_owned(), "flagship chip".to_owned()),
                ("SM8650".to_owned(), "flagship chip".to_owned()),
                ("SM8550".to_owned(), "flagship chip".to_owned()),
                ("SM8475".to_owned(), "flagship chip".to_owned()),
                ("MT6989".to_owned(), "flagship chip".to_owned()),
                ("MT6985".to_owned(), "flagship chip".to_owned()),
                ("S5E9945".to_owned(), "flagship chip".to_owned()),
                // Mid-range SoCs.
                ("SM7550".to_owned(), "mid-range chip".to_owned()),
                ("SM7435".to_owned(), "mid-range chip".to_owned()),
                ("SM7325".to_owned(), "mid-range chip".to_owned()),
                ("SM6375".to_owned(), "mid-range chip".to_owned()),
                ("MT6897".to_owned(), "mid-range chip".to_owned()),
                ("MT6878".to_owned(), "mid-range chip".to_owned()),
                ("S5E8835".to_owned(), "mid-range chip".to_owned()),
                // Entry-level SoCs.
                ("SM6225".to_owned(), "entry-level chip".to_owned()),
                ("SM4450".to_owned(), "entry-level chip".to_owned()),
                ("SM4350".to_owned(), "entry-level chip".to_owned()),
                ("MT6789".to_owned(), "entry-level chip".to_owned()),
            ],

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

            provider_connect_timeout_ms: 20_000,
            provider_read_timeout_ms: 120_000,
            provider_probe_timeout_ms: 20_000,
            provider_probe_max_tokens: 16,
            provider_stream_idle_timeout_ms: 120_000,
            router_first_token_timeout_ms: 6000,
            router_slow_backoff_ms: 30_000,
            router_rate_limit_retries: 2,
            router_rate_limit_retry_delay_ms: 3000,
            router_max_switches_per_turn: 4,
            catalog_url: "https://models.dev/api.json".to_owned(),
            catalog_refresh_interval_hours: 24,
            catalog_fetch_timeout_ms: 15_000,
            catalog_window_sanity_max: 10_000_000,
            catalog_snapshot_date: "2026-12-20".to_owned(),
            never_offload_classes: vec!["private".to_owned()],
            pals_enabled: true,
        }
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
    fn recommend_speed_fraction_default() {
        // Speed-first badge rule (David, 2026-12-20): on an 8 GB
        // phone the speed line is 0.10 * 8e9 = 800,000,000 bytes,
        // which the Light file (532,517,120) clears and the
        // Balanced file (1,280,835,840) does not.
        let s = Settings::default();
        assert_eq!(s.recommend_speed_fraction, 0.10);
    }

    #[test]
    fn chip_class_map_names_real_socs_and_classes() {
        let s = Settings::default();
        let class_of = |soc: &str| {
            s.chip_class_by_soc
                .iter()
                .find(|(k, _)| k == soc)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(class_of("SM8650"), Some("flagship chip"));
        assert_eq!(class_of("SM7325"), Some("mid-range chip"));
        assert_eq!(class_of("SM6225"), Some("entry-level chip"));
        // An unlisted SoC has no class: the subtitle omits the
        // fact rather than guessing one.
        assert_eq!(class_of("ranchu"), None);
        for (_, class) in &s.chip_class_by_soc {
            assert!(class.ends_with(" chip"), "class phrase: {class}");
        }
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

    #[test]
    fn provider_defaults_match_phase1_spec() {
        let s = Settings::default();
        assert_eq!(s.provider_connect_timeout_ms, 20_000);
        assert_eq!(s.provider_read_timeout_ms, 120_000);
        assert_eq!(s.provider_probe_timeout_ms, 20_000);
        assert_eq!(s.provider_probe_max_tokens, 16);
        assert_eq!(s.provider_stream_idle_timeout_ms, 120_000);
        assert_eq!(s.never_offload_classes, vec!["private".to_owned()]);
    }

    #[test]
    fn catalog_defaults_match_phase3_spec() {
        let s = Settings::default();
        assert_eq!(s.catalog_url, "https://models.dev/api.json");
        assert_eq!(s.catalog_refresh_interval_hours, 24);
        assert_eq!(s.catalog_fetch_timeout_ms, 15_000);
        assert_eq!(s.catalog_window_sanity_max, 10_000_000);
        assert_eq!(s.catalog_snapshot_date, "2026-12-20");
    }

    #[test]
    fn pals_switch_defaults_on() {
        // Phase 4: Pals ship on; the named opt-out is
        // pals_enabled = false in the settings file.
        let s = Settings::default();
        assert!(s.pals_enabled);
    }

    #[test]
    fn router_defaults_match_phase2_spec() {
        let s = Settings::default();
        assert_eq!(s.router_first_token_timeout_ms, 6000);
        assert_eq!(s.router_slow_backoff_ms, 30_000);
        assert_eq!(s.router_rate_limit_retries, 2);
        assert_eq!(s.router_rate_limit_retry_delay_ms, 3000);
        assert_eq!(s.router_max_switches_per_turn, 4);
    }
}
