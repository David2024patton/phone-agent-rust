//! The pre-load fit estimator: how a model fits a phone, and the
//! recommended pick for a given amount of RAM.

use pa_config::Settings;

use crate::catalog::{catalog, Entry};

/// How a model fits a phone, per the chooser wording in the Java
/// code: Comfort is "Fits this phone well", Tight is "Tight on
/// this phone, may run slow", TooBig is "Too big for this phone".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// File is at most `fit_comfort` of total RAM.
    Comfort,
    /// File is past comfort but at most `fit_tight` of total RAM.
    Tight,
    /// File is past `fit_tight` of total RAM.
    TooBig,
}

/// Classify a model file against a phone's total RAM, using the
/// exact Java comparisons: `bytes <= ram * FIT_COMFORT` is
/// Comfort, else `bytes <= ram * FIT_TIGHT` is Tight, else TooBig.
pub fn classify(entry_bytes: u64, ram_bytes: u64, settings: &Settings) -> Fit {
    let ram = ram_bytes as f64;
    if (entry_bytes as f64) <= ram * settings.fit_comfort {
        Fit::Comfort
    } else if (entry_bytes as f64) <= ram * settings.fit_tight {
        Fit::Tight
    } else {
        Fit::TooBig
    }
}

/// The recommended pick for a phone: the Java chooser iterates the
/// whole catalog and keeps the LAST entry that fits Comfort, so
/// this is the biggest comfortable model, or None when even the
/// smallest model does not fit comfortably.
pub fn recommended(ram_bytes: u64, settings: &Settings) -> Option<Entry> {
    let mut pick = None;
    for entry in catalog() {
        if classify(entry.bytes, ram_bytes, settings) == Fit::Comfort {
            pick = Some(entry);
        }
    }
    pick
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn classify_at_exact_thresholds() {
        let s = settings();
        // RAM of 2 GB (decimal): comfort line is 0.55 * 2e9 and
        // the tight line is exactly 0.75 * 2e9 = 1_500_000_000.
        let ram = 2_000_000_000u64;
        let comfort_line = (ram as f64 * s.fit_comfort) as u64;
        assert_eq!(classify(comfort_line, ram, &s), Fit::Comfort);
        assert_eq!(classify(comfort_line + 1, ram, &s), Fit::Tight);
        assert_eq!(classify(1_500_000_000, ram, &s), Fit::Tight);
        assert_eq!(classify(1_500_000_001, ram, &s), Fit::TooBig);
        assert_eq!(classify(0, ram, &s), Fit::Comfort);
    }

    #[test]
    fn classify_catalog_on_8gb() {
        let s = settings();
        let ram = 8_000_000_000u64;
        for e in catalog() {
            assert_eq!(classify(e.bytes, ram, &s), Fit::Comfort, "{}", e.id);
        }
    }

    #[test]
    fn recommended_on_8gb_is_powerful() {
        // 2708804288 <= 0.55 * 8e9 = 4.4e9, so the biggest model
        // fits comfortably and wins as the last Comfort entry.
        let pick = recommended(8_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("powerful"));
    }

    #[test]
    fn recommended_on_4gb_is_balanced() {
        // Comfort line is 0.55 * 4e9 = 2.2e9: Balanced fits,
        // Powerful (2708804288) does not.
        let pick = recommended(4_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn recommended_none_when_nothing_fits_comfortably() {
        // Comfort line is 0.55 * 0.9e9 = 495,000,000, below even
        // the Light file at 532,517,120 bytes.
        assert_eq!(recommended(900_000_000, &settings()), None);
    }
}
