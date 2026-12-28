//! Building the model library JSON for
//! `Core.nativeLibraryJson`.
//!
//! The library is the wider shelf the model screens browse:
//! the three chooser tiers plus the library-only extras from
//! pa-model-store (`library_extras`), in that order. Each row
//! carries the same keys a chooser row carries (`id`, `title`,
//! `blurb`, `speedLine`, `url`, `fileName`, `bytes`,
//! `sizeText`, `fit`, `recommended`) with the same values the
//! chooser would give them, plus the multimodal keys:
//! `companionUrl`, `companionFileName`, `companionBytes`,
//! `senses`, and `supportsAudio`, which are empty, 0, or false
//! for a text-only tier. One difference from the chooser: the
//! fit verdict here comes from pa-model-store's
//! `classify_entry`, which judges an entry by its total bytes
//! (main file plus companion), because the library is where a
//! pair is picked up whole. The tiers have no companion, so
//! their verdicts match the chooser's exactly.
//!
//! The first-run chooser is untouched by this: it still reads
//! `crate::chooser` and shows exactly the three tiers.

use pa_config::Settings;
use pa_model_store::{catalog, classify_entry, library_extras, recommended, Entry, Fit};
use serde_json::{json, Value};

/// The JSON word for a fit verdict, the same words the
/// chooser uses.
fn fit_text(fit: Fit) -> &'static str {
    match fit {
        Fit::Comfort => "comfort",
        Fit::Tight => "tight",
        Fit::TooBig => "toobig",
    }
}

/// One library row for `entry`, in the chooser row shape plus
/// the multimodal keys.
fn library_row(entry: &Entry, total_ram_bytes: u64, settings: &Settings) -> Value {
    let (companion_url, companion_file_name, companion_bytes) = match entry.companion {
        Some(c) => (c.url, c.file_name, c.bytes),
        None => ("", "", 0),
    };
    json!({
        "id": entry.id,
        "title": entry.title,
        "blurb": entry.blurb,
        "speedLine": entry.speed_line,
        "url": entry.url,
        "fileName": entry.file_name,
        "bytes": entry.bytes,
        "sizeText": entry.size_text(),
        "fit": fit_text(classify_entry(entry, total_ram_bytes, settings)),
        "recommended": false,
        "companionUrl": companion_url,
        "companionFileName": companion_file_name,
        "companionBytes": companion_bytes,
        "senses": entry.senses,
        "supportsAudio": entry.supports_audio(),
    })
}

/// The library JSON object as a string, for a phone with
/// `total_ram_bytes` of total RAM: `{"models":[..rows..]}`
/// with the tiers first, in catalog order, then the extras.
pub fn library_json(total_ram_bytes: u64, settings: &Settings) -> String {
    let recommended_name = recommended(total_ram_bytes, settings).map(|e| e.file_name);
    let mut rows: Vec<Value> = Vec::new();
    for entry in catalog().iter().chain(library_extras().iter()) {
        let mut row = library_row(entry, total_ram_bytes, settings);
        row["recommended"] = Value::Bool(Some(entry.file_name) == recommended_name);
        rows.push(row);
    }
    json!({ "models": rows }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Value> {
        let root: Value = serde_json::from_str(text).expect("library output is valid JSON");
        root["models"]
            .as_array()
            .expect("library output carries a models array")
            .clone()
    }

    #[test]
    fn library_lists_tiers_then_the_omni_extra() {
        let out = parse(&library_json(8_000_000_000, &Settings::default()));
        assert_eq!(out.len(), 4);
        assert_eq!(out[0]["id"], "light");
        assert_eq!(out[1]["id"], "balanced");
        assert_eq!(out[2]["id"], "powerful");
        assert_eq!(out[3]["id"], "lfm3-omni");
    }

    #[test]
    fn library_tier_rows_match_the_chooser_values() {
        // Every pre-existing key keeps the chooser's value for
        // the tiers; the multimodal keys ride along at their
        // empty defaults.
        let settings = Settings::default();
        let chooser_root: Value =
            serde_json::from_str(&crate::chooser::chooser_json(8_000_000_000, &settings))
                .expect("chooser output is valid JSON");
        let chooser_rows = chooser_root["models"].as_array().expect("chooser rows");
        let library_rows = parse(&library_json(8_000_000_000, &settings));
        for (tier, library) in chooser_rows.iter().zip(library_rows.iter()) {
            for key in [
                "id",
                "title",
                "blurb",
                "speedLine",
                "url",
                "fileName",
                "bytes",
                "sizeText",
                "fit",
                "recommended",
            ] {
                assert_eq!(library[key], tier[key], "key {key}");
            }
            assert_eq!(library["companionUrl"], "");
            assert_eq!(library["companionFileName"], "");
            assert_eq!(library["companionBytes"], 0);
            assert_eq!(library["senses"], "");
            assert_eq!(library["supportsAudio"], false);
        }
    }

    #[test]
    fn library_omni_row_carries_the_pair_and_senses() {
        let out = parse(&library_json(8_000_000_000, &Settings::default()));
        let omni = &out[3];
        assert_eq!(omni["title"], "LFM3-Omni");
        assert_eq!(
            omni["url"],
            "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/LFM3-Omni-2B-Q4_K_M.gguf"
        );
        assert_eq!(omni["fileName"], "LFM3-Omni-2B-Q4_K_M.gguf");
        assert_eq!(omni["bytes"], 1_099_630_048u64);
        assert_eq!(
            omni["companionUrl"],
            "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/mmproj-LFM3-Omni-2B-Q8_0.gguf"
        );
        assert_eq!(omni["companionFileName"], "mmproj-LFM3-Omni-2B-Q8_0.gguf");
        assert_eq!(omni["companionBytes"], 506_842_432u64);
        assert_eq!(omni["senses"], "Sees photos, hears audio");
        assert_eq!(omni["supportsAudio"], true);
        assert_eq!(omni["fit"], "comfort");
        // The recommended badge is a chooser tier rule; the
        // library-only entry never carries it.
        assert_eq!(omni["recommended"], false);
    }

    #[test]
    fn library_omni_fit_is_judged_by_the_pair_total() {
        // On 2.5 GB the pair total (1,606,472,480) passes the
        // comfort line while the main file alone would clear
        // it, so the library verdict is tight (see the
        // pa-model-store fit test for the arithmetic).
        let out = parse(&library_json(2_500_000_000, &Settings::default()));
        assert_eq!(out[3]["fit"], "tight");
    }
}
