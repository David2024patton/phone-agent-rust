//! The guards and the watchdog: the hands pause
//! before they act when the phone cannot afford the
//! work, and they stop for the run when actions
//! keep failing to change the screen.
//!
//! The battery floor and the heat point are named
//! settings carried in `ActionsConfig`. The guards
//! read the device state best-effort: a value the
//! host could not read skips its check rather than
//! blocking on a guess.

use crate::config::ActionsConfig;
use crate::host::DeviceState;

/// Whether the hands may act on this device state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardVerdict {
    /// Nothing pauses the hands.
    Go,
    /// The hands pause; the string is the plain
    /// sentence that says why.
    Pause(String),
}

/// Evaluate the battery and heat guards against one
/// device state.
pub fn evaluate(device: &DeviceState, config: &ActionsConfig) -> GuardVerdict {
    if !device.charging {
        if let Some(percent) = device.battery_percent {
            if percent <= config.battery_floor_percent {
                return GuardVerdict::Pause(format!(
                    "The battery is at {percent} percent, at or below the {} percent floor, so the hands paused. Charge the phone to keep them going.",
                    config.battery_floor_percent
                ));
            }
        }
    }
    if let Some(tenths) = device.battery_temp_tenths {
        if tenths >= config.heat_pause_tenths_celsius {
            return GuardVerdict::Pause(format!(
                "The battery temperature is at {:.1} degrees, at or above the {:.1} degree pause point, so the hands paused. Let the phone cool down to keep them going.",
                f64::from(tenths) / 10.0,
                f64::from(config.heat_pause_tenths_celsius) / 10.0
            ));
        }
    }
    GuardVerdict::Go
}

/// The run watchdog: counts failed verifications in
/// a row and latches a halt the hands cannot act
/// past until the run ends. A guard pause and the
/// emergency stop also latch here, through `trip`,
/// so one halted state serves every stop.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watchdog {
    /// Failed verifications in a row, reset by any
    /// success.
    pub failed_verifications: u32,
    /// The latched halt sentence, once halted.
    pub halted: Option<String>,
}

impl Watchdog {
    /// A fresh watchdog for one run.
    pub fn new() -> Watchdog {
        Watchdog::default()
    }

    /// The latched halt sentence, when halted.
    pub fn halted(&self) -> Option<&str> {
        self.halted.as_deref()
    }

    /// Record a verified success: the failure count
    /// resets.
    pub fn note_success(&mut self) {
        self.failed_verifications = 0;
    }

    /// Record a failed verification. When the count
    /// reaches `max`, the halt latches and its
    /// sentence is returned; the sentence is also
    /// returned on later failures while halted.
    pub fn note_failure(&mut self, max: u32) -> Option<String> {
        if let Some(reason) = &self.halted {
            return Some(reason.clone());
        }
        self.failed_verifications += 1;
        if self.failed_verifications >= max {
            let reason = format!(
                "The last {max} actions in a row did not change the screen the way they were meant to, so the hands stopped for this run rather than keep tapping blind."
            );
            self.halted = Some(reason.clone());
            return Some(reason);
        }
        None
    }

    /// Latch a halt from outside the failure count:
    /// a guard pause or the emergency stop.
    pub fn trip(&mut self, reason: String) {
        if self.halted.is_none() {
            self.halted = Some(reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ActionsConfig {
        ActionsConfig::default()
    }

    fn device(percent: Option<u32>, charging: bool, tenths: Option<i32>) -> DeviceState {
        DeviceState {
            battery_percent: percent,
            charging,
            battery_temp_tenths: tenths,
        }
    }

    #[test]
    fn battery_at_or_below_the_floor_pauses() {
        let verdict = evaluate(&device(Some(20), false, Some(300)), &config());
        match verdict {
            GuardVerdict::Pause(text) => {
                assert!(text.contains("at 20 percent"), "{text}");
                assert!(text.contains("20 percent floor"), "{text}");
            }
            GuardVerdict::Go => panic!("expected a pause"),
        }
        // Above the floor goes, and charging goes at
        // any level.
        assert_eq!(
            evaluate(&device(Some(21), false, Some(300)), &config()),
            GuardVerdict::Go
        );
        assert_eq!(
            evaluate(&device(Some(5), true, Some(300)), &config()),
            GuardVerdict::Go
        );
    }

    #[test]
    fn heat_at_or_above_the_point_pauses() {
        let verdict = evaluate(&device(Some(80), false, Some(450)), &config());
        match verdict {
            GuardVerdict::Pause(text) => {
                assert!(text.contains("45.0 degrees"), "{text}");
            }
            GuardVerdict::Go => panic!("expected a pause"),
        }
        assert_eq!(
            evaluate(&device(Some(80), false, Some(449)), &config()),
            GuardVerdict::Go
        );
    }

    #[test]
    fn missing_data_skips_its_check() {
        assert_eq!(
            evaluate(&device(None, false, None), &config()),
            GuardVerdict::Go
        );
        // No battery reading, hot: the heat check
        // still runs on its own data.
        match evaluate(&device(None, false, Some(500)), &config()) {
            GuardVerdict::Pause(text) => assert!(text.contains("50.0 degrees"), "{text}"),
            GuardVerdict::Go => panic!("expected a pause"),
        }
    }

    #[test]
    fn watchdog_latches_at_the_max_and_stays_latched() {
        let mut dog = Watchdog::new();
        assert_eq!(dog.note_failure(3), None);
        assert_eq!(dog.note_failure(3), None);
        assert!(dog.halted().is_none());
        let reason = dog.note_failure(3).expect("third failure latches");
        assert!(reason.contains("last 3 actions in a row"), "{reason}");
        assert_eq!(dog.halted(), Some(reason.as_str()));
        // Later failures return the same latched
        // sentence, and a success never unlatches.
        assert_eq!(dog.note_failure(3), Some(reason.clone()));
        dog.note_success();
        assert_eq!(dog.halted(), Some(reason.as_str()));
    }

    #[test]
    fn success_resets_the_failure_count() {
        let mut dog = Watchdog::new();
        assert_eq!(dog.note_failure(3), None);
        assert_eq!(dog.note_failure(3), None);
        dog.note_success();
        assert_eq!(dog.failed_verifications, 0);
        assert_eq!(dog.note_failure(3), None);
        assert_eq!(dog.note_failure(3), None);
        assert!(dog.halted().is_none());
    }

    #[test]
    fn trip_latches_a_halt_with_its_reason() {
        let mut dog = Watchdog::new();
        dog.trip("The hands were stopped by the emergency stop.".to_string());
        assert_eq!(
            dog.halted(),
            Some("The hands were stopped by the emergency stop.")
        );
        // A second trip never rewrites the first
        // reason.
        dog.trip("some later reason".to_string());
        assert_eq!(
            dog.halted(),
            Some("The hands were stopped by the emergency stop.")
        );
    }
}
