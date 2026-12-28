//! Folder inspection and conversion orchestration: find
//! the shards, validate everything, build the plan, and
//! (for a conversion) write the GGUF. Shard discovery and
//! the required-tensor check follow the original's
//! LocalModelDocuments and converter.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pa_config::Settings;

use super::config::{parse_config, parse_tokenizer, read_raw_config, ConversionPlan};
use super::gguf::write_gguf;
use super::header::parse_shard_header;

/// The result of a finished conversion.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvertReport {
    /// The architecture word from config.json.
    pub architecture: String,
    /// The model name from config.json.
    pub name: String,
    /// Tensors written into the GGUF.
    pub tensor_count: usize,
    /// Total parameters converted.
    pub total_parameters: u64,
    /// Bytes the converted GGUF actually took.
    pub output_bytes: u64,
}

/// The shard files in a model folder, sorted by name (the
/// original sorts shard paths the same way).
fn shard_paths(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .map(|e| e == "safetensors")
                    .unwrap_or(false)
            {
                paths.push(path);
            }
        }
    }
    paths.sort();
    paths
}

/// Validate a model folder and build its conversion plan,
/// without writing anything.
pub fn inspect_folder(dir: &Path, settings: &Settings) -> Result<ConversionPlan, String> {
    let config = parse_config(dir, settings)?;
    let raw_config = read_raw_config(dir)?;
    let tokenizer = parse_tokenizer(dir, &config, &raw_config, settings)?;
    let shards = shard_paths(dir);
    if shards.is_empty() {
        return Err(
            "Choose a folder with safetensors weights, config.json and tokenizer.json.".to_string(),
        );
    }
    let mut names: BTreeMap<String, bool> = BTreeMap::new();
    let mut tensors = Vec::new();
    let mut source_bytes: u64 = 0;
    for shard in &shards {
        source_bytes += std::fs::metadata(shard).map(|m| m.len()).unwrap_or(0);
        tensors.extend(parse_shard_header(shard, settings, &mut names)?);
    }
    if tensors.is_empty()
        || !names.contains_key("token_embd.weight")
        || !names.contains_key("output_norm.weight")
    {
        return Err("Missing required model tensors.".to_string());
    }
    let total_parameters: u64 = tensors.iter().map(|t| t.count()).sum();
    let output_estimate_bytes =
        (total_parameters as f64 * settings.safetensors_output_bytes_per_parameter) as u64;
    Ok(ConversionPlan {
        config,
        tokenizer,
        tensors,
        source_bytes,
        total_parameters,
        output_estimate_bytes,
        storage_needed_bytes: source_bytes.saturating_mul(settings.safetensors_storage_multiple),
    })
}

/// Convert a model folder to a GGUF at `output`. On any
/// failure the partial output is removed, as in the
/// original.
pub fn convert_folder(
    dir: &Path,
    output: &Path,
    settings: &Settings,
) -> Result<ConvertReport, String> {
    let plan = inspect_folder(dir, settings)?;
    let report = ConvertReport {
        architecture: plan.config.architecture.clone(),
        name: plan.config.name.clone(),
        tensor_count: plan.tensors.len(),
        total_parameters: plan.total_parameters,
        output_bytes: 0,
    };
    match write_gguf(&plan, output) {
        Ok(bytes) => Ok(ConvertReport {
            output_bytes: bytes,
            ..report
        }),
        Err(message) => {
            std::fs::remove_file(output).ok();
            Err(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-st-convert-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_fixture(dir: &Path) {
        std::fs::write(
            dir.join("config.json"),
            r#"{"model_type":"qwen2","_name_or_path":"Fixture","num_attention_heads":1,
                "hidden_size":4,"num_hidden_layers":1,"intermediate_size":8,
                "max_position_embeddings":128,"vocab_size":4,"rms_norm_eps":0.000001}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("tokenizer.json"),
            r#"{"model":{"type":"BPE","vocab":{"a":0,"b":1,"c":2,"d":3},
                "merges":["a b"]},"added_tokens":[{"id":3,"content":"<|endoftext|>","special":true}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("tokenizer_config.json"),
            r#"{"chat_template":"{% for m in messages %}{{ m.content }}{% endfor %}",
                "bos_token_id":3,"eos_token_id":3}"#,
        )
        .unwrap();
        // One shard: embed [4,4] F16 (32 bytes) and norm [4] F32 (16 bytes).
        let header = serde_json::json!({
            "model.embed_tokens.weight": {"dtype":"F16","shape":[4,4],"data_offsets":[0,32]},
            "model.norm.weight": {"dtype":"F32","shape":[4],"data_offsets":[32,48]}
        })
        .to_string()
        .into_bytes();
        let mut shard = (header.len() as u64).to_le_bytes().to_vec();
        shard.extend_from_slice(&header);
        // F16 1.0 = 0x3c00, repeated for all 16 embed values.
        for _ in 0..16 {
            shard.extend_from_slice(&0x3c00u16.to_le_bytes());
        }
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            shard.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(dir.join("model.safetensors"), shard).unwrap();
    }

    #[test]
    fn inspect_and_convert_a_tiny_qwen2_fixture() {
        let dir = fixture_dir("tiny");
        write_fixture(&dir);
        let settings = Settings::default();
        let plan = inspect_folder(&dir, &settings).unwrap();
        assert_eq!(plan.config.architecture, "qwen2");
        assert_eq!(plan.tensors.len(), 2);
        assert_eq!(plan.total_parameters, 20);
        let out = dir.join("converted.gguf");
        let report = convert_folder(&dir, &out, &settings).unwrap();
        assert_eq!(report.tensor_count, 2);
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[0..4], b"GGUF");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("qwen2.embedding_length"), "metadata missing");
        assert!(text.contains("token_embd.weight"), "tensor missing");
        assert!(text.contains("tokenizer.chat_template"), "template missing");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unsupported_architecture_is_refused_in_plain_words() {
        let dir = fixture_dir("arch");
        write_fixture(&dir);
        std::fs::write(
            dir.join("config.json"),
            r#"{"model_type":"bert","num_attention_heads":1,"hidden_size":4,
                "num_hidden_layers":1,"intermediate_size":8,
                "max_position_embeddings":128,"vocab_size":4}"#,
        )
        .unwrap();
        let err = inspect_folder(&dir, &Settings::default()).unwrap_err();
        assert!(err.contains("preconverted"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_chat_template_is_refused() {
        let dir = fixture_dir("template");
        write_fixture(&dir);
        std::fs::write(dir.join("tokenizer_config.json"), "{}").unwrap();
        let err = inspect_folder(&dir, &Settings::default()).unwrap_err();
        assert!(err.contains("no chat template"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
