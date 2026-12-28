//! The router's named settings, rendered as the JSON the
//! shell reads at startup (the first token notice
//! threshold it watches while it waits on a door, delays
//! it must honor on a retry). The first token value is a
//! notice threshold only: the shell writes a diag line
//! when an attempt passes it, and no clock cancels the
//! attempt (David's ruling, 2026-12-22).

use pa_config::Settings;
use serde::Serialize;

/// The router slice of [`Settings`] as wire JSON:
/// `{"firstTokenNoticeMs":..,"slowBackoffMs":..,
/// "rateLimitRetries":..,"rateLimitRetryDelayMs":..,
/// "maxSwitchesPerTurn":..}`.
pub fn config_json(settings: &Settings) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Wire {
        first_token_notice_ms: u64,
        slow_backoff_ms: u64,
        rate_limit_retries: u32,
        rate_limit_retry_delay_ms: u64,
        max_switches_per_turn: u32,
    }
    let wire = Wire {
        first_token_notice_ms: settings.router_first_token_notice_ms,
        slow_backoff_ms: settings.router_slow_backoff_ms,
        rate_limit_retries: settings.router_rate_limit_retries,
        rate_limit_retry_delay_ms: settings.router_rate_limit_retry_delay_ms,
        max_switches_per_turn: settings.router_max_switches_per_turn,
    };
    serde_json::to_string(&wire).unwrap_or_else(|_| "{}".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_json_carries_the_named_settings() {
        let v: serde_json::Value =
            serde_json::from_str(&config_json(&Settings::default())).unwrap();
        assert_eq!(v["firstTokenNoticeMs"], 6000);
        assert_eq!(v["slowBackoffMs"], 30_000);
        assert_eq!(v["rateLimitRetries"], 2);
        assert_eq!(v["rateLimitRetryDelayMs"], 3000);
        assert_eq!(v["maxSwitchesPerTurn"], 4);
    }

    #[test]
    fn config_json_follows_overrides_not_literals() {
        let s = Settings {
            router_first_token_notice_ms: 1234,
            router_max_switches_per_turn: 9,
            ..Default::default()
        };
        let v: serde_json::Value = serde_json::from_str(&config_json(&s)).unwrap();
        assert_eq!(v["firstTokenNoticeMs"], 1234);
        assert_eq!(v["maxSwitchesPerTurn"], 9);
    }
}
