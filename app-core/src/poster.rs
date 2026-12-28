//! The production telemetry poster, built on ureq.
//!
//! Mirrors the Java `Telemetry.post`: POST the payload as
//! `application/json` with the pulse key in the `X-Pulse-Key`
//! header, and report success only on HTTP 200. The connect and
//! read timeouts come from settings (`pulse_connect_timeout_ms`,
//! `pulse_read_timeout_ms`), never literals here.

use std::time::Duration;

use pa_config::Settings;
use pa_telemetry::Poster;

/// A `Poster` that really sends pulses to our own collector.
pub struct UreqPoster {
    agent: ureq::Agent,
}

impl UreqPoster {
    /// Build a poster with the pulse timeouts from `settings`.
    pub fn new(settings: &Settings) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(settings.pulse_connect_timeout_ms))
            .timeout_read(Duration::from_millis(settings.pulse_read_timeout_ms))
            .build();
        Self { agent }
    }
}

impl Poster for UreqPoster {
    fn post(&self, url: &str, key: &str, body: &str) -> bool {
        match self
            .agent
            .post(url)
            .set("Content-Type", "application/json")
            .set("X-Pulse-Key", key)
            .send_string(body)
        {
            Ok(resp) => resp.status() == 200,
            // ureq hands error statuses back as Err; only 200 is
            // a success, and it never arrives here as an Err.
            Err(ureq::Error::Status(code, _)) => code == 200,
            Err(ureq::Error::Transport(_)) => false,
        }
    }
}
