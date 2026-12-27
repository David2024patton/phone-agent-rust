//! Building the local limits JSON for
//! `Core.nativeLocalLimitsJson` and parsing the sheet's save
//! back into a record (U5).
//!
//! One object carrying everything the local model settings
//! sheet renders for one model: the effective record (the
//! saved one, or the default record for the device), the
//! memory presets for the model's max context, the active
//! preset when the numbers match one, the memory estimate
//! and its fit verdict, the warnings, and the experimental
//! flag that gates the processor section. Every value comes
//! from pa-config and pa-model-store, so the JSON is a wire
//! shape only, never a second home for a value.

use pa_config::local_limits::{
    active_preset, presets_for, LocalBackend, LocalLimits, LocalSpeculativeMode,
    LocalThinkingMode,
};
use pa_config::Settings;
use serde_json::json;

/// Find one local model entry by catalog id, across the
/// chooser tiers and the library extras. `None` for an id
/// the catalog does not carry: callers refuse it.
fn entry_for(model_id: &str) -> Option<pa_model_store::Entry> {
    pa_model_store::catalog()
        .into_iter()
        .chain(pa_model_store::library_extras())
        .find(|entry| entry.id == model_id)
}

/// The local limits JSON object as a string for one model,
/// read from the live settings and the device facts the
/// shell passes in (core count, total RAM). An unknown model
/// id yields an object with an `error` field and nothing
/// else, so the sheet can say so plainly.
pub fn local_limits_json(
    settings: &Settings,
    model_id: &str,
    cores: u32,
    total_ram_bytes: u64,
) -> String {
    let Some(entry) = entry_for(model_id) else {
        return json!({ "error": "Unknown local model." }).to_string();
    };
    let limits = settings.local_limits_for(model_id, cores);
    let defaults = LocalLimits::defaults_for(
        settings.local_limits_default_context,
        settings.local_limits_model_max_context,
        cores,
        settings.local_limits_default_threads_max,
    );
    let max_context = settings.local_limits_model_max_context;
    let presets = presets_for(&settings.local_limits_presets, max_context);
    let companion_bytes = entry.companion.map(|c| c.bytes).unwrap_or(0);
    let estimated = limits.estimated_memory(
        entry.bytes,
        companion_bytes,
        settings.local_limits_runtime_overhead_bytes,
        settings.local_limits_kv_bytes_per_token,
    );
    // The fit verdict judges the estimate the same way the
    // library judges a model file: past the tight fraction
    // of total RAM does not fit, anything else does. With no
    // RAM figure the verdict is fits, and the sheet shows no
    // warning pill from a guess.
    let fits = total_ram_bytes == 0
        || (estimated as f64) <= total_ram_bytes as f64 * settings.fit_tight;
    json!({
        "modelId": entry.id,
        "title": entry.title,
        "fileName": entry.fileName,
        "maxContext": max_context,
        "cores": cores,
        "experimental": settings.local_limits_experimental_enabled,
        "presets": presets,
        "activePreset": active_preset(&limits, &presets),
        "estimatedMemoryBytes": estimated,
        "fits": fits,
        "warnings": limits.warnings(max_context, cores),
        "context": limits.context,
        "input": limits.input,
        "output": limits.output,
        "threads": limits.threads,
        "backend": limits.backend.name(),
        "promptThreads": limits.prompt_threads,
        "promptThreadsEffective": limits.prompt_threads_or_threads(),
        "thinkingMode": limits.thinking_mode.name(),
        "speculative": limits.speculative.name(),
        "defaults": {
            "context": defaults.context,
            "input": defaults.input,
            "output": defaults.output,
            "threads": defaults.threads,
            "backend": defaults.backend.name(),
            "promptThreads": defaults.prompt_threads,
            "thinkingMode": defaults.thinking_mode.name(),
            "speculative": defaults.speculative.name(),
        },
    })
    .to_string()
}

/// Parse one save from the sheet into a record. The wire
/// shape is the record's own JSON (the stored names for the
/// enums, `promptThreads` null for none). A parse failure is
/// the error text; a parsed record still has to pass
/// `LocalLimits::validate` at the store seam.
pub fn parse_local_limits(text: &str) -> Result<LocalLimits, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Limits did not parse: {e}"))?;
    let get_u32 = |key: &str| -> Result<u32, String> {
        value
            .get(key)
            .and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| format!("Limits are missing a valid {key}."))
    };
    let backend_name = value
        .get("backend")
        .and_then(|v| v.as_str())
        .ok_or("Limits are missing a valid backend.")?;
    let backend = LocalBackend::from_name(backend_name)
        .ok_or_else(|| format!("Unknown backend {backend_name}."))?;
    let thinking_name = value
        .get("thinkingMode")
        .and_then(|v| v.as_str())
        .ok_or("Limits are missing a valid thinkingMode.")?;
    let thinking_mode = LocalThinkingMode::from_name(thinking_name)
        .ok_or_else(|| format!("Unknown thinking mode {thinking_name}."))?;
    let speculative_name = value
        .get("speculative")
        .and_then(|v| v.as_str())
        .ok_or("Limits are missing a valid speculative.")?;
    let speculative = LocalSpeculativeMode::from_name(speculative_name)
        .ok_or_else(|| format!("Unknown speculative mode {speculative_name}."))?;
    let prompt_threads = match value.get("promptThreads") {
        Some(serde_json::Value::Null) | None => None,
        Some(v) => Some(
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("Limits are missing a valid promptThreads.")?,
        ),
    };
    Ok(LocalLimits {
        context: get_u32("context")?,
        input: get_u32("input")?,
        output: get_u32("output")?,
        threads: get_u32("threads")?,
        backend,
        prompt_threads,
        thinking_mode,
        speculative,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_carries_the_default_record_and_sheet_data() {
        let settings = Settings::default();
        let text = local_limits_json(&settings, "light", 8, 8_000_000_000);
        let root: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(root["modelId"], "light");
        assert_eq!(root["title"], "Lightweight");
        assert_eq!(root["context"], 2048);
        assert_eq!(root["input"], 1536);
        assert_eq!(root["output"], 512);
        assert_eq!(root["threads"], 4);
        assert_eq!(root["backend"], "AUTO");
        assert_eq!(root["promptThreads"], serde_json::Value::Null);
        assert_eq!(root["promptThreadsEffective"], 4);
        assert_eq!(root["thinkingMode"], "AUTO");
        assert_eq!(root["speculative"], "OFF");
        assert_eq!(root["maxContext"], 8192);
        assert_eq!(root["presets"], json!([2048, 4096, 8192]));
        assert_eq!(root["activePreset"], 2048);
        assert_eq!(root["experimental"], false);
        assert_eq!(root["fits"], true);
        assert_eq!(root["warnings"], json!([]));
        assert_eq!(root["defaults"]["context"], 2048);
        assert_eq!(root["defaults"]["threads"], 4);
        assert_eq!(root["defaults"]["backend"], "AUTO");
        // Estimate: the Lightweight file plus the 640 MiB
        // runtime room, no companion, no KV bytes.
        assert_eq!(
            root["estimatedMemoryBytes"],
            532_517_120u64 + 640 * 1024 * 1024
        );
    }

    #[test]
    fn json_reflects_a_saved_record() {
        let mut settings = Settings::default();
        let saved = LocalLimits {
            context: 4096,
            input: 3000,
            output: 900,
            threads: 2,
            backend: LocalBackend::Cpu,
            prompt_threads: Some(3),
            thinking_mode: LocalThinkingMode::Direct,
            speculative: LocalSpeculativeMode::NgramSimple,
        };
        settings.set_local_limits("balanced", saved).unwrap();
        let text = local_limits_json(&settings, "balanced", 8, 8_000_000_000);
        let root: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(root["context"], 4096);
        assert_eq!(root["backend"], "CPU");
        assert_eq!(root["promptThreads"], 3);
        assert_eq!(root["thinkingMode"], "DIRECT");
        assert_eq!(root["speculative"], "NGRAM_SIMPLE");
        // 3000 plus 900 is under 4096, and no preset matches
        // the custom split.
        assert_eq!(root["activePreset"], serde_json::Value::Null);
    }

    #[test]
    fn json_for_an_unknown_model_is_an_error_object() {
        let settings = Settings::default();
        let text = local_limits_json(&settings, "no-such-model", 4, 0);
        let root: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(root["error"], "Unknown local model.");
    }

    #[test]
    fn parse_round_trips_a_save_and_refuses_bad_names() {
        let text = r#"{"context":4096,"input":3072,"output":1024,"threads":4,"backend":"GPU","promptThreads":null,"thinkingMode":"THINKING","speculative":"NGRAM_MOD"}"#;
        let limits = parse_local_limits(text).expect("save parses");
        assert_eq!(limits.context, 4096);
        assert_eq!(limits.backend, LocalBackend::Gpu);
        assert_eq!(limits.prompt_threads, None);
        assert_eq!(limits.thinking_mode, LocalThinkingMode::Thinking);
        assert_eq!(limits.speculative, LocalSpeculativeMode::NgramMod);
        let bad = text.replace("GPU", "METAL");
        assert!(parse_local_limits(&bad)
            .expect_err("bad backend refused")
            .contains("Unknown backend"));
        assert!(parse_local_limits("{not json").is_err());
        assert!(parse_local_limits("{}").is_err());
    }
}
