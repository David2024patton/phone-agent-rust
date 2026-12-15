//! Module 02-model-store: Catalog of downloaded models, the pre-load fit estimator, per-model settings, and device rules as data (docs/hardware feeds this module).
//!
//! Port of the Java model logic: `ModelCatalog.java` (the catalog
//! and its size text), `ModelRef.java` (the shipped model's URL,
//! file name, and byte count, which the catalog's Powerful entry
//! reuses), and the fit, chooser, and selection logic in
//! `MainActivity.java` (the comfort and tight fit checks, the
//! recommended pick, and `resolveSelection`). Fit thresholds come
//! from pa-config, never from literals here.

use pa_config::Settings;

/// One model the first-run chooser offers. Sizes are exact bytes,
/// verified against the hosts on 2026-12-15 (per the Java catalog).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Stable short id: "light", "balanced", or "powerful".
    pub id: &'static str,
    /// Display title shown on the chooser card.
    pub title: &'static str,
    /// One-line description shown on the chooser card.
    pub blurb: &'static str,
    /// Download URL of the GGUF file.
    pub url: &'static str,
    /// File name the model is stored under on the phone.
    pub file_name: &'static str,
    /// Exact size of the download, in bytes. A file on disk counts
    /// as complete only when its length equals this.
    pub bytes: u64,
}

impl Entry {
    /// Size label as the Java `Entry.sizeText()` formats it.
    pub fn size_text(&self) -> String {
        size_text(self.bytes)
    }

    /// Name of the partial-download file for this entry: the file
    /// name plus ".part", as the Java code builds it.
    pub fn part_file_name(&self) -> String {
        format!("{}.part", self.file_name)
    }
}

/// The catalog, in chooser order (smallest first), matching
/// `ModelCatalog.ALL` in the Java code.
pub fn catalog() -> [Entry; 3] {
    [
        Entry {
            id: "light",
            title: "Lightweight",
            blurb: "For quick responses and simple tasks.",
            url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf",
            file_name: "model-0.8b-q4_k_m.gguf",
            bytes: 532_517_120,
        },
        Entry {
            id: "balanced",
            title: "Balanced",
            blurb: "For a balance of speed and accuracy.",
            url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
            file_name: "model-2b-q4_k_m.gguf",
            bytes: 1_280_835_840,
        },
        Entry {
            id: "powerful",
            title: "Powerful",
            blurb: "Heavier model for the best accuracy.",
            url: "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf",
            file_name: "model-q4_k_m.gguf",
            bytes: 2_708_804_288,
        },
    ]
}

/// Format a byte count the way the Java `sizeText()` does:
/// decimal gigabytes with two places, for example "2.71 GB".
pub fn size_text(bytes: u64) -> String {
    format!("{:.2} GB", bytes as f64 / 1_000_000_000.0)
}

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

/// Find a catalog entry by its on-disk file name, as the Java
/// `ModelCatalog.byFileName` does.
pub fn by_file_name(file_name: &str) -> Option<Entry> {
    catalog().into_iter().find(|e| e.file_name == file_name)
}

/// Pick the model to use from what is already on the phone,
/// replicating `MainActivity.resolveSelection` step for step:
///
/// 1. The saved choice first, when its complete file (length
///    exactly `bytes`) or a `.part` file with length over 0 exists.
/// 2. Else any complete file, scanning the catalog in REVERSE
///    order (biggest first).
/// 3. Else any entry with a `.part` file of length over 0, in
///    catalog order.
/// 4. Else None.
///
/// `files` is the phone's file listing as (name, length) pairs;
/// a name absent from the list does not exist on disk.
pub fn resolve_selection(saved_file: Option<&str>, files: &[(String, u64)]) -> Option<Entry> {
    let len_of = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, len)| *len);
    let is_complete = |e: &Entry| len_of(e.file_name) == Some(e.bytes);
    let has_part = |e: &Entry| len_of(&e.part_file_name()).is_some_and(|len| len > 0);

    if let Some(saved) = saved_file {
        if let Some(entry) = by_file_name(saved) {
            if is_complete(&entry) || has_part(&entry) {
                return Some(entry);
            }
        }
    }
    if let Some(entry) = catalog().into_iter().rev().find(|e| is_complete(e)) {
        return Some(entry);
    }
    catalog().into_iter().find(|e| has_part(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn catalog_matches_java_exactly() {
        let c = catalog();
        assert_eq!(c.len(), 3);

        assert_eq!(c[0].id, "light");
        assert_eq!(c[0].title, "Lightweight");
        assert_eq!(c[0].blurb, "For quick responses and simple tasks.");
        assert_eq!(
            c[0].url,
            "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf"
        );
        assert_eq!(c[0].file_name, "model-0.8b-q4_k_m.gguf");
        assert_eq!(c[0].bytes, 532_517_120);

        assert_eq!(c[1].id, "balanced");
        assert_eq!(c[1].title, "Balanced");
        assert_eq!(c[1].blurb, "For a balance of speed and accuracy.");
        assert_eq!(
            c[1].url,
            "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf"
        );
        assert_eq!(c[1].file_name, "model-2b-q4_k_m.gguf");
        assert_eq!(c[1].bytes, 1_280_835_840);

        assert_eq!(c[2].id, "powerful");
        assert_eq!(c[2].title, "Powerful");
        assert_eq!(c[2].blurb, "Heavier model for the best accuracy.");
        assert_eq!(
            c[2].url,
            "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf"
        );
        assert_eq!(c[2].file_name, "model-q4_k_m.gguf");
        assert_eq!(c[2].bytes, 2_708_804_288);
    }

    #[test]
    fn size_text_matches_java_format() {
        assert_eq!(size_text(532_517_120), "0.53 GB");
        assert_eq!(size_text(1_280_835_840), "1.28 GB");
        assert_eq!(size_text(2_708_804_288), "2.71 GB");
        let c = catalog();
        assert_eq!(c[0].size_text(), "0.53 GB");
        assert_eq!(c[2].size_text(), "2.71 GB");
    }

    #[test]
    fn by_file_name_finds_and_misses() {
        assert_eq!(
            by_file_name("model-2b-q4_k_m.gguf").map(|e| e.id),
            Some("balanced")
        );
        assert_eq!(
            by_file_name("model-q4_k_m.gguf").map(|e| e.id),
            Some("powerful")
        );
        assert_eq!(by_file_name("nope.gguf"), None);
        assert_eq!(by_file_name("model-q4_k_m.gguf.part"), None);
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

    fn files(pairs: &[(&str, u64)]) -> Vec<(String, u64)> {
        pairs.iter().map(|(n, l)| (n.to_string(), *l)).collect()
    }

    #[test]
    fn resolve_saved_complete_wins_over_bigger_complete() {
        let c = catalog();
        let f = files(&[(c[0].file_name, c[0].bytes), (c[2].file_name, c[2].bytes)]);
        let pick = resolve_selection(Some(c[0].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_saved_partial_wins() {
        let c = catalog();
        let f = files(&[("model-2b-q4_k_m.gguf.part", 123)]);
        let pick = resolve_selection(Some(c[1].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_saved_incomplete_falls_through_to_biggest_complete() {
        let c = catalog();
        // Saved is Light but its file is the wrong length and it
        // has no .part; Powerful is complete on disk.
        let f = files(&[
            (c[0].file_name, c[0].bytes - 1),
            (c[2].file_name, c[2].bytes),
        ]);
        let pick = resolve_selection(Some(c[0].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("powerful"));
    }

    #[test]
    fn resolve_saved_unknown_name_is_ignored() {
        let c = catalog();
        let f = files(&[(c[1].file_name, c[1].bytes)]);
        let pick = resolve_selection(Some("ghost.gguf"), &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_complete_scans_biggest_first() {
        let c = catalog();
        let f = files(&[(c[0].file_name, c[0].bytes), (c[1].file_name, c[1].bytes)]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_complete_beats_partial() {
        let c = catalog();
        let f = files(&[
            ("model-q4_k_m.gguf.part", 999),
            (c[0].file_name, c[0].bytes),
        ]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_partial_scans_in_catalog_order() {
        let f = files(&[
            ("model-q4_k_m.gguf.part", 10),
            ("model-0.8b-q4_k_m.gguf.part", 10),
        ]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_empty_part_does_not_count() {
        let f = files(&[("model-0.8b-q4_k_m.gguf.part", 0)]);
        assert_eq!(resolve_selection(None, &f), None);
        assert_eq!(resolve_selection(Some("model-0.8b-q4_k_m.gguf"), &f), None);
    }

    #[test]
    fn resolve_nothing_on_disk_is_none() {
        assert_eq!(resolve_selection(None, &[]), None);
        assert_eq!(resolve_selection(Some("model-q4_k_m.gguf"), &[]), None);
    }

    #[test]
    fn part_file_name_appends_part() {
        let c = catalog();
        assert_eq!(c[2].part_file_name(), "model-q4_k_m.gguf.part");
    }
}
