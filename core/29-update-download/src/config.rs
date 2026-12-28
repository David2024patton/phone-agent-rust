//! The foreground service configuration shape, read
//! from the named settings in core/01-config
//! (`update_download_*`). The shell reads this JSON once
//! when the service starts; the fallback constants in
//! the shell are these same defaults, used only when
//! the JSON cannot be read at all.

use pa_config::Settings;
use serde::Serialize;

/// Telemetry event names for the hand-off. Names and
/// counts only: an event never carries a URL, a
/// fingerprint, or file contents.
pub const EVENT_STARTED: &str = "update_download_started";
pub const EVENT_DONE: &str = "update_download_done";
pub const EVENT_FAILED: &str = "update_download_failed";
pub const EVENT_REFUSED: &str = "update_download_refused";

/// The service configuration the shell consumes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServiceConfig {
    pub enabled: bool,
    pub channel_id: String,
    pub notification_id: i64,
    pub progress_notify_ms: u64,
    pub wake_lock_max_ms: u64,
    pub event_started: &'static str,
    pub event_done: &'static str,
    pub event_failed: &'static str,
    pub event_refused: &'static str,
}

impl ServiceConfig {
    pub fn from_settings(settings: &Settings) -> ServiceConfig {
        ServiceConfig {
            enabled: settings.update_download_enabled,
            channel_id: settings.update_download_channel_id.clone(),
            notification_id: settings.update_download_notification_id,
            progress_notify_ms: settings.update_download_progress_notify_ms,
            wake_lock_max_ms: settings.update_download_wake_lock_max_ms,
            event_started: EVENT_STARTED,
            event_done: EVENT_DONE,
            event_failed: EVENT_FAILED,
            event_refused: EVENT_REFUSED,
        }
    }
}

/// The configuration as one JSON object, the shape the
/// JNI export hands the shell.
pub fn config_json(settings: &Settings) -> String {
    serde_json::to_string(&ServiceConfig::from_settings(settings))
        .unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_comes_from_the_named_settings() {
        let s = Settings::default();
        let c = ServiceConfig::from_settings(&s);
        assert!(c.enabled);
        assert_eq!(c.channel_id, "update_download");
        assert_eq!(c.notification_id, 2);
        assert_eq!(c.progress_notify_ms, 1_000);
        assert_eq!(c.wake_lock_max_ms, 3_600_000);
    }

    #[test]
    fn config_json_carries_every_field() {
        let j = config_json(&Settings::default());
        let v: serde_json::Value = serde_json::from_str(&j).unwrap();
        // serde keeps the Rust field names; the shell reads
        // those exact keys.
        assert_eq!(v["channel_id"].as_str(), Some("update_download"));
        assert_eq!(v["notification_id"].as_i64(), Some(2));
        assert_eq!(v["event_started"].as_str(), Some(EVENT_STARTED));
    }
}
