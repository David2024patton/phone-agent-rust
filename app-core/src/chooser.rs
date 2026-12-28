//! Building the model chooser JSON for `Core.nativeChooserJson`.
//!
//! The top level is an object with two keys. `models` holds one
//! object per catalog entry, in catalog order, with the keys the
//! Java shell reads: `id`, `title`, `blurb`, `speedLine`, `url`,
//! `fileName`, `bytes`, `sizeText`, `fit`, and `recommended`.
//! `chipClasses` carries the SoC-to-chip-class mapping from
//! pa-config (`Settings::chip_class_by_soc`) so the shell can
//! phrase the "Suggested for your phone" subtitle's chip fact
//! from the phone's real `Build.SOC_MODEL` without hard-coding
//! the mapping in the view.
//! The fit verdict comes from pa-model-store's `classify` and
//! the recommended flag from its `recommended`, so the rules
//! live in exactly one place.

use pa_config::Settings;
use pa_model_store::{catalog, classify, recommended, Fit};
use serde_json::{json, Value};

/// The JSON word for a fit verdict.
fn fit_text(fit: Fit) -> &'static str {
    match fit {
        Fit::Comfort => "comfort",
        Fit::Tight => "tight",
        Fit::TooBig => "toobig",
    }
}

/// The chooser JSON object as a string, for a phone with
/// `total_ram_bytes` of total RAM.
pub fn chooser_json(total_ram_bytes: u64, settings: &Settings) -> String {
    let recommended_name = recommended(total_ram_bytes, settings).map(|e| e.file_name);
    let entries: Vec<Value> = catalog()
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "title": e.title,
                "blurb": e.blurb,
                "speedLine": e.speed_line,
                "url": e.url,
                "fileName": e.file_name,
                "bytes": e.bytes,
                "sizeText": e.size_text(),
                "fit": fit_text(classify(e.bytes, total_ram_bytes, settings)),
                "recommended": Some(e.file_name) == recommended_name,
            })
        })
        .collect();
    let chip_classes: serde_json::Map<String, Value> = settings
        .chip_class_by_soc
        .iter()
        .map(|(soc, class)| (soc.clone(), Value::String(class.clone())))
        .collect();
    json!({
        "models": entries,
        "chipClasses": chip_classes,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Value> {
        let root: Value = serde_json::from_str(text).expect("chooser output is valid JSON");
        root["models"]
            .as_array()
            .expect("chooser output carries a models array")
            .clone()
    }

    #[test]
    fn chooser_carries_the_chip_class_map_from_config() {
        let root: Value = serde_json::from_str(&chooser_json(8_000_000_000, &Settings::default()))
            .expect("chooser output is valid JSON");
        assert_eq!(root["chipClasses"]["SM8650"], "flagship chip");
        assert_eq!(root["chipClasses"]["SM6225"], "entry-level chip");
        // Unlisted SoCs are absent, never guessed.
        assert!(root["chipClasses"].get("ranchu").is_none());
    }

    #[test]
    fn chooser_lists_the_whole_catalog_in_order() {
        let out = parse(&chooser_json(8_000_000_000, &Settings::default()));
        assert_eq!(out.len(), 3);
        assert_eq!(out[0]["id"], "light");
        assert_eq!(out[1]["id"], "balanced");
        assert_eq!(out[2]["id"], "powerful");
        assert_eq!(out[2]["fileName"], "model-q4_k_m.gguf");
        assert_eq!(out[2]["bytes"], 2_708_804_288u64);
        assert_eq!(out[2]["sizeText"], "2.71 GB");
        assert_eq!(out[0]["speedLine"], "Fastest typing on this phone");
        assert_eq!(out[1]["speedLine"], "Slower, thinks a bit more");
        assert_eq!(out[2]["speedLine"], "Slowest, best answers");
        assert_eq!(
            out[0]["url"],
            "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf"
        );
    }

    #[test]
    fn chooser_on_8gb_marks_all_comfort_and_light_recommended() {
        // Fit is the safety line: all three fit Comfort on 8 GB.
        // The badge is speed-first: only Light clears the speed
        // fraction of 8 GB, so Light is the recommended pick.
        let out = parse(&chooser_json(8_000_000_000, &Settings::default()));
        for entry in &out {
            assert_eq!(entry["fit"], "comfort");
        }
        assert_eq!(out[0]["recommended"], true);
        assert_eq!(out[1]["recommended"], false);
        assert_eq!(out[2]["recommended"], false);
    }

    #[test]
    fn chooser_on_2gb_spreads_the_fit_verdicts() {
        // Comfort line 0.55 * 2e9 = 1.1e9, tight line 1.5e9:
        // Light fits comfort, Balanced is tight, Powerful is
        // too big, and Light is the recommended pick.
        let out = parse(&chooser_json(2_000_000_000, &Settings::default()));
        assert_eq!(out[0]["fit"], "comfort");
        assert_eq!(out[1]["fit"], "tight");
        assert_eq!(out[2]["fit"], "toobig");
        assert_eq!(out[0]["recommended"], true);
        assert_eq!(out[1]["recommended"], false);
        assert_eq!(out[2]["recommended"], false);
    }

    #[test]
    fn chooser_on_tiny_ram_recommends_nothing() {
        let out = parse(&chooser_json(900_000_000, &Settings::default()));
        for entry in &out {
            assert_eq!(entry["recommended"], false);
        }
    }
}
