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

/// Classify one catalog entry against a phone's total RAM.
/// The library judges an entry by its total bytes (main file
/// plus companion when it has one): a multimodal pair takes
/// the room of both files, not just the main one. The chooser
/// tiers carry no companion, so for them this is exactly
/// `classify(entry.bytes, ..)`.
pub fn classify_entry(entry: &Entry, ram_bytes: u64, settings: &Settings) -> Fit {
    classify(entry.total_bytes(), ram_bytes, settings)
}

/// The recommended pick for a phone, speed-first.
///
/// The fit verdicts above are the safety line and do not move:
/// a model past `fit_tight` is never offered, and the pick is
/// always a Comfort model. The badge answers a different
/// question: which offered model types fast enough to be the
/// pleasant default? Typing speed on a phone processor falls
/// off as the model grows, long before memory runs out, so the
/// pick is the largest Comfort model whose file is at most
/// `recommend_speed_fraction` of total RAM. On an 8 GB phone
/// that is Lightweight; the badge only climbs to a bigger
/// model on a much stronger phone. If no Comfort model is
/// that small a share (a small phone), the smallest Comfort
/// model is still the pick. None when nothing fits Comfort.
pub fn recommended(ram_bytes: u64, settings: &Settings) -> Option<Entry> {
    let ram = ram_bytes as f64;
    let mut smallest_comfort: Option<Entry> = None;
    let mut pick = None;
    for entry in catalog() {
        if classify(entry.bytes, ram_bytes, settings) != Fit::Comfort {
            continue;
        }
        if smallest_comfort.is_none() {
            smallest_comfort = Some(entry);
        }
        if (entry.bytes as f64) <= ram * settings.recommend_speed_fraction {
            pick = Some(entry);
        }
    }
    pick.or(smallest_comfort)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::library_extras;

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
    fn classify_entry_judges_the_omni_pair_by_its_total() {
        let s = settings();
        let omni = library_extras()[0];
        // On 2.5 GB the main file alone (1,099,630,048) sits
        // under the comfort line (0.55 * 2.5e9 = 1.375e9), but
        // the pair total (1,606,472,480) passes it and lands
        // under the tight line (0.75 * 2.5e9 = 1.875e9): the
        // library verdict is Tight, judged by the total.
        let ram = 2_500_000_000u64;
        assert_eq!(classify(omni.bytes, ram, &s), Fit::Comfort);
        assert_eq!(classify_entry(&omni, ram, &s), Fit::Tight);
        // For a tier entry the two verdicts always agree.
        for e in catalog() {
            assert_eq!(
                classify_entry(&e, ram, &s),
                classify(e.bytes, ram, &s),
                "{}",
                e.id
            );
        }
    }

    #[test]
    fn recommended_on_8gb_is_light() {
        // All three fit Comfort on 8 GB, but the speed line is
        // 0.10 * 8e9 = 800,000,000 bytes: only the Light file
        // (532,517,120) clears it, so the badge stays on the
        // fastest model. David's finding, 2026-12-20: Balanced
        // typed too slow on his 8 GB TCL.
        let pick = recommended(8_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn recommended_on_4gb_is_light() {
        // Comfort line is 0.55 * 4e9 = 2.2e9: Light and Balanced
        // fit, Powerful (2,708,804,288) does not. The speed line
        // is 0.10 * 4e9 = 400,000,000, which even the Light file
        // misses, so the fallback pick is the smallest Comfort
        // model: Light.
        let pick = recommended(4_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn recommended_climbs_only_on_much_stronger_phones() {
        // 16 GB: speed line 1.6e9 clears Balanced (1,280,835,840)
        // but not Powerful (2,708,804,288), so Balanced wins.
        let pick = recommended(16_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
        // 32 GB: speed line 3.2e9 clears even Powerful, so the
        // biggest model finally earns the badge.
        let pick = recommended(32_000_000_000, &settings());
        assert_eq!(pick.map(|e| e.id), Some("powerful"));
    }

    #[test]
    fn recommended_none_when_nothing_fits_comfortably() {
        // Comfort line is 0.55 * 0.9e9 = 495,000,000, below even
        // the Light file at 532,517,120 bytes.
        assert_eq!(recommended(900_000_000, &settings()), None);
    }
}
