//! Per-model local limits (U5): the record the original keeps
//! for each on-device model, its defaults, its validation, and
//! the plain rules the settings sheet renders.
//!
//! A behavior port of `LocalModelLimits` and its neighbors in
//! the original's `LocalModelCatalog.kt`, plus the preset and
//! warning rules from `LocalModelSettingsSheet.kt` and
//! `localModelWarnings`. The record lives here, in the config
//! module, because every value in it is a named setting: the
//! sheet, the store, and the local provider all read the one
//! record, never a second copy of a number.
//!
//! Serialization matches the original's stored shape: the
//! field names and the enum names are the original's, and a
//! stored object that names no fields parses to the record
//! defaults, exactly as the original's `{}` case does.

use serde::{Deserialize, Serialize};

/// Which processor a local model runs on. The original's
/// `LocalBackend` in `LocalAccelerationPolicy.kt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalBackend {
    /// Use the GPU when it works on this phone, else the CPU.
    #[serde(rename = "AUTO")]
    Auto,
    /// Always the CPU.
    #[serde(rename = "CPU")]
    Cpu,
    /// Always the GPU.
    #[serde(rename = "GPU")]
    Gpu,
}

impl LocalBackend {
    /// The stored name of this backend, as the sheet and the
    /// wire JSON carry it.
    pub fn name(&self) -> &'static str {
        match self {
            LocalBackend::Auto => "AUTO",
            LocalBackend::Cpu => "CPU",
            LocalBackend::Gpu => "GPU",
        }
    }

    /// Parse a stored or wire name. An unknown name is `None`:
    /// callers refuse it rather than guessing a backend.
    pub fn from_name(name: &str) -> Option<LocalBackend> {
        match name {
            "AUTO" => Some(LocalBackend::Auto),
            "CPU" => Some(LocalBackend::Cpu),
            "GPU" => Some(LocalBackend::Gpu),
            _ => None,
        }
    }
}

/// Whether a local model reasons before answering. The
/// original's `LocalThinkingMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalThinkingMode {
    /// Follow the thinking switch in the chat.
    #[serde(rename = "AUTO")]
    Auto,
    /// Reason before every answer.
    #[serde(rename = "THINKING")]
    Thinking,
    /// Answer right away.
    #[serde(rename = "DIRECT")]
    Direct,
}

impl LocalThinkingMode {
    /// Whether thinking is on for one request, given what the
    /// chat asked for. The original's `enabled(requested)`.
    pub fn enabled(&self, requested: bool) -> bool {
        match self {
            LocalThinkingMode::Auto => requested,
            LocalThinkingMode::Thinking => true,
            LocalThinkingMode::Direct => false,
        }
    }

    /// The stored name of this mode.
    pub fn name(&self) -> &'static str {
        match self {
            LocalThinkingMode::Auto => "AUTO",
            LocalThinkingMode::Thinking => "THINKING",
            LocalThinkingMode::Direct => "DIRECT",
        }
    }

    /// Parse a stored or wire name.
    pub fn from_name(name: &str) -> Option<LocalThinkingMode> {
        match name {
            "AUTO" => Some(LocalThinkingMode::Auto),
            "THINKING" => Some(LocalThinkingMode::Thinking),
            "DIRECT" => Some(LocalThinkingMode::Direct),
            _ => None,
        }
    }
}

/// Draftless n-gram speculative decoding in the local engine.
/// Experimental in the original, so it stays off by default.
/// The original's `LocalSpeculativeMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalSpeculativeMode {
    /// No speculative decoding.
    #[serde(rename = "OFF")]
    Off,
    /// Guess from the latest words earlier in the chat.
    #[serde(rename = "NGRAM_SIMPLE")]
    NgramSimple,
    /// Remember repeated patterns across the chat.
    #[serde(rename = "NGRAM_MOD")]
    NgramMod,
}

impl LocalSpeculativeMode {
    /// The stored name of this mode.
    pub fn name(&self) -> &'static str {
        match self {
            LocalSpeculativeMode::Off => "OFF",
            LocalSpeculativeMode::NgramSimple => "NGRAM_SIMPLE",
            LocalSpeculativeMode::NgramMod => "NGRAM_MOD",
        }
    }

    /// Parse a stored or wire name.
    pub fn from_name(name: &str) -> Option<LocalSpeculativeMode> {
        match name {
            "OFF" => Some(LocalSpeculativeMode::Off),
            "NGRAM_SIMPLE" => Some(LocalSpeculativeMode::NgramSimple),
            "NGRAM_MOD" => Some(LocalSpeculativeMode::NgramMod),
            _ => None,
        }
    }
}

fn default_context() -> u32 {
    2048
}

fn default_input() -> u32 {
    1536
}

fn default_output() -> u32 {
    512
}

fn default_threads() -> u32 {
    4
}

/// One model's local limits record: the original's
/// `LocalModelLimits`, field for field. Every field carries
/// the original's default, so a stored record that names no
/// fields is the default record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalLimits {
    /// Total memory, in tokens: instructions, chat history,
    /// and the reply together.
    #[serde(default = "default_context")]
    pub context: u32,
    /// Part of memory for instructions and earlier messages,
    /// in tokens.
    #[serde(default = "default_input")]
    pub input: u32,
    /// Longest reply the model can write, in tokens.
    #[serde(default = "default_output")]
    pub output: u32,
    /// CPU cores used while writing.
    #[serde(default = "default_threads")]
    pub threads: u32,
    /// Which processor the model runs on.
    pub backend: LocalBackend,
    /// CPU cores used while reading the message, or `None`
    /// to use `threads`, exactly as the original stores it.
    pub prompt_threads: Option<u32>,
    /// Whether the model reasons before answering.
    pub thinking_mode: LocalThinkingMode,
    /// Speculative decoding mode.
    pub speculative: LocalSpeculativeMode,
}

impl Default for LocalLimits {
    fn default() -> Self {
        LocalLimits {
            context: default_context(),
            input: default_input(),
            output: default_output(),
            threads: default_threads(),
            backend: LocalBackend::Auto,
            prompt_threads: None,
            thinking_mode: LocalThinkingMode::Auto,
            speculative: LocalSpeculativeMode::Off,
        }
    }
}

impl LocalLimits {
    /// The default record for one model, the way the
    /// original's manager builds it when no record is saved:
    /// the model's default context (the named default capped
    /// by the model's max context), split 3 to 1 between
    /// input and output, and threads from the device core
    /// count clamped into 1..=4. The clamp ceiling is the
    /// named `local_limits_default_threads_max` setting,
    /// passed in by the caller.
    pub fn defaults_for(
        default_context: u32,
        max_context: u32,
        cores: u32,
        default_threads_max: u32,
    ) -> LocalLimits {
        let context = default_context.min(max_context).max(1);
        LocalLimits {
            context,
            input: split_input(context),
            output: split_output(context),
            threads: cores.clamp(1, default_threads_max.max(1)),
            ..LocalLimits::default()
        }
    }

    /// The record the Reset defaults action restores: the
    /// defaults for the model, which is what the original's
    /// sheet builds from its preset and device facts.
    pub fn reset_defaults(
        default_context: u32,
        max_context: u32,
        cores: u32,
        default_threads_max: u32,
    ) -> LocalLimits {
        LocalLimits::defaults_for(default_context, max_context, cores, default_threads_max)
    }

    /// Check this record the way the original's `validate`
    /// does, with the original's messages. The first failing
    /// rule is the error; the sheet shows it as written.
    pub fn validate(&self) -> Result<(), String> {
        if self.context == 0 {
            return Err("Context must be a positive number.".to_owned());
        }
        if self.input == 0 || self.output == 0 {
            return Err("Input and output must be positive numbers.".to_owned());
        }
        if self.input as u64 + self.output as u64 >= u32::MAX as u64 {
            return Err(
                "The combined token budget exceeds the engine's addressable range.".to_owned(),
            );
        }
        if self.threads == 0 {
            return Err("CPU threads must be a positive number.".to_owned());
        }
        if self.prompt_threads == Some(0) {
            return Err("Prompt threads must be a positive number.".to_owned());
        }
        Ok(())
    }

    /// Prompt threads in effect: the stored value, or the
    /// generation threads when none is stored. The sheet
    /// shows this value in its Reading speed field.
    pub fn prompt_threads_or_threads(&self) -> u32 {
        self.prompt_threads.unwrap_or(self.threads)
    }

    /// Estimated memory for this record, in bytes, in the
    /// original's shape: the model file, its companion file
    /// when it has one, the named runtime room, and the
    /// context times the named KV bytes per token.
    pub fn estimated_memory(
        &self,
        model_bytes: u64,
        companion_bytes: u64,
        runtime_overhead_bytes: u64,
        kv_bytes_per_token: u64,
    ) -> u64 {
        model_bytes
            .saturating_add(companion_bytes)
            .saturating_add(runtime_overhead_bytes)
            .saturating_add((self.context as u64).saturating_mul(kv_bytes_per_token))
    }

    /// The warnings for this record, in the original's
    /// `localModelWarnings` order, limited to the rules this
    /// app's facts can judge: the trained length, the split
    /// against the context, and the thread count against the
    /// device cores. Memory fit rides the sheet separately,
    /// as the original's RAM pill does.
    pub fn warnings(&self, max_context: u32, cores: u32) -> Vec<String> {
        let mut out = Vec::new();
        if self.context > max_context {
            out.push(
                "Context exceeds the model's trained length. Answers may degrade or the engine may fail."
                    .to_owned(),
            );
        }
        if self.input as u64 + self.output as u64 > self.context as u64 {
            out.push(
                "Input plus output exceeds the saved context. The engine will offer to expand it when needed, using more memory."
                    .to_owned(),
            );
        }
        if self.threads > cores {
            out.push(
                "More threads than CPU cores may make generation slower and increase heat."
                    .to_owned(),
            );
        }
        out
    }
}

/// The input share of a memory preset: three quarters of the
/// size, at least one token. The original's sheet split.
pub fn split_input(context: u32) -> u32 {
    (context * 3 / 4).max(1)
}

/// The output share of a memory preset: one quarter of the
/// size, at least one token. The original's sheet split.
pub fn split_output(context: u32) -> u32 {
    (context / 4).max(1)
}

/// The memory presets the sheet offers for one model: the
/// named preset sizes, each capped by the model's max
/// context, duplicates removed, order kept. The original's
/// sheet builds its choices exactly this way.
pub fn presets_for(presets: &[u32], max_context: u32) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for size in presets {
        let capped = (*size).min(max_context);
        if capped > 0 && !out.contains(&capped) {
            out.push(capped);
        }
    }
    out
}

/// The preset a record's numbers match, if any: a preset
/// counts only when the context and both split shares match
/// it exactly, as the original's sheet decides its active
/// preset. `None` means the sheet shows its custom note.
pub fn active_preset(limits: &LocalLimits, presets: &[u32]) -> Option<u32> {
    presets.iter().copied().find(|size| {
        limits.context == *size
            && limits.input == split_input(*size)
            && limits.output == split_output(*size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_stored_object_parses_to_the_original_defaults() {
        // The original's LocalThinkingTest case: "{}" decodes
        // to a record whose thinking mode is AUTO. Ours keeps
        // every default of the record, not just that field.
        let limits: LocalLimits = serde_json::from_str("{}").expect("empty object parses");
        assert_eq!(limits, LocalLimits::default());
        assert_eq!(limits.context, 2048);
        assert_eq!(limits.input, 1536);
        assert_eq!(limits.output, 512);
        assert_eq!(limits.threads, 4);
        assert_eq!(limits.backend, LocalBackend::Auto);
        assert_eq!(limits.prompt_threads, None);
        assert_eq!(limits.thinking_mode, LocalThinkingMode::Auto);
        assert_eq!(limits.speculative, LocalSpeculativeMode::Off);
    }

    #[test]
    fn thinking_enabled_matches_the_original() {
        assert!(!LocalThinkingMode::Auto.enabled(false));
        assert!(LocalThinkingMode::Auto.enabled(true));
        assert!(LocalThinkingMode::Thinking.enabled(false));
        assert!(!LocalThinkingMode::Direct.enabled(true));
    }

    #[test]
    fn stored_names_round_trip() {
        let limits = LocalLimits {
            backend: LocalBackend::Gpu,
            thinking_mode: LocalThinkingMode::Thinking,
            speculative: LocalSpeculativeMode::NgramMod,
            prompt_threads: Some(2),
            ..LocalLimits::default()
        };
        let text = serde_json::to_string(&limits).expect("record serializes");
        assert!(text.contains("\"GPU\""), "backend name in {text}");
        assert!(text.contains("\"THINKING\""), "thinking name in {text}");
        assert!(text.contains("\"NGRAM_MOD\""), "speculative name in {text}");
        let back: LocalLimits = serde_json::from_str(&text).expect("record parses back");
        assert_eq!(back, limits);
        assert_eq!(LocalBackend::from_name("GPU"), Some(LocalBackend::Gpu));
        assert_eq!(LocalBackend::from_name("METAL"), None);
        assert_eq!(
            LocalThinkingMode::from_name("DIRECT"),
            Some(LocalThinkingMode::Direct)
        );
        assert_eq!(
            LocalSpeculativeMode::from_name("NGRAM_SIMPLE"),
            Some(LocalSpeculativeMode::NgramSimple)
        );
        assert_eq!(LocalSpeculativeMode::from_name("ON"), None);
    }

    #[test]
    fn validate_carries_the_original_messages() {
        assert_eq!(LocalLimits::default().validate(), Ok(()));
        let zero_context = LocalLimits {
            context: 0,
            ..LocalLimits::default()
        };
        assert_eq!(
            zero_context.validate(),
            Err("Context must be a positive number.".to_owned())
        );
        let zero_output = LocalLimits {
            output: 0,
            ..LocalLimits::default()
        };
        assert_eq!(
            zero_output.validate(),
            Err("Input and output must be positive numbers.".to_owned())
        );
        let overflow = LocalLimits {
            input: u32::MAX - 1,
            output: 512,
            ..LocalLimits::default()
        };
        assert_eq!(
            overflow.validate(),
            Err("The combined token budget exceeds the engine's addressable range.".to_owned())
        );
        let zero_threads = LocalLimits {
            threads: 0,
            ..LocalLimits::default()
        };
        assert_eq!(
            zero_threads.validate(),
            Err("CPU threads must be a positive number.".to_owned())
        );
        let zero_prompt = LocalLimits {
            prompt_threads: Some(0),
            ..LocalLimits::default()
        };
        assert_eq!(
            zero_prompt.validate(),
            Err("Prompt threads must be a positive number.".to_owned())
        );
    }

    #[test]
    fn defaults_for_splits_three_to_one_and_clamps_threads() {
        let limits = LocalLimits::defaults_for(2048, 8192, 8, 4);
        assert_eq!(limits.context, 2048);
        assert_eq!(limits.input, 1536);
        assert_eq!(limits.output, 512);
        assert_eq!(limits.threads, 4);
        // A small max context caps the default context.
        let small = LocalLimits::defaults_for(2048, 1024, 2, 4);
        assert_eq!(small.context, 1024);
        assert_eq!(small.input, 768);
        assert_eq!(small.output, 256);
        assert_eq!(small.threads, 2);
        // No cores still yields one thread, never zero.
        assert_eq!(LocalLimits::defaults_for(2048, 8192, 0, 4).threads, 1);
    }

    #[test]
    fn presets_cap_dedupe_and_match() {
        let presets = presets_for(&[2048, 4096, 8192], 4096);
        assert_eq!(presets, vec![2048, 4096]);
        let limits = LocalLimits::defaults_for(4096, 8192, 4, 4);
        assert_eq!(active_preset(&limits, &presets), Some(4096));
        let custom = LocalLimits {
            output: 100,
            ..limits
        };
        assert_eq!(active_preset(&custom, &presets), None);
    }

    #[test]
    fn warnings_follow_the_original_rules() {
        let limits = LocalLimits {
            context: 16384,
            input: 15000,
            output: 2000,
            threads: 8,
            ..LocalLimits::default()
        };
        let warnings = limits.warnings(8192, 4);
        assert_eq!(warnings.len(), 3);
        assert!(warnings[0].contains("trained length"));
        assert!(warnings[1].contains("Input plus output exceeds"));
        assert!(warnings[2].contains("More threads than CPU cores"));
        assert!(LocalLimits::default().warnings(8192, 8).is_empty());
    }

    #[test]
    fn estimated_memory_adds_file_room_and_context() {
        let limits = LocalLimits::default();
        assert_eq!(
            limits.estimated_memory(1_000_000, 500_000, 640, 10),
            1_000_000 + 500_000 + 640 + 2048 * 10
        );
        assert_eq!(limits.prompt_threads_or_threads(), 4);
        let with_prompt = LocalLimits {
            prompt_threads: Some(2),
            ..limits
        };
        assert_eq!(with_prompt.prompt_threads_or_threads(), 2);
    }
}
