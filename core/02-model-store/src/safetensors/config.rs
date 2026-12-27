//! The model folder's JSON companions: config.json,
//! tokenizer.json, and the optional tokenizer_config.json,
//! generation_config.json, and chat_template.jinja. The
//! validation rules and refusal wordings are the original
//! converter's: dense supported architectures only, no
//! quantization config, no expert counts, a BPE tokenizer,
//! and a chat template must exist.

use std::path::Path;

use pa_config::Settings;

/// The config.json facts the conversion needs.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelConfig {
    /// `model_type`: qwen2, qwen3, or llama in this build.
    pub architecture: String,
    /// `_name_or_path`, or "Imported model".
    pub name: String,
    /// num_attention_heads.
    pub heads: u32,
    /// num_key_value_heads, defaulting to heads.
    pub kv_heads: u32,
    /// hidden_size.
    pub hidden: u32,
    /// head_dim, defaulting to hidden / heads.
    pub head_dim: u32,
    /// num_hidden_layers.
    pub layers: u32,
    /// intermediate_size.
    pub feed_forward: u32,
    /// max_position_embeddings.
    pub context_length: u32,
    /// vocab_size.
    pub vocab_size: u64,
    /// rms_norm_eps, default 1e-6.
    pub rms_eps: f32,
    /// The rope settings object (rope_parameters, falling
    /// back to rope_scaling, then an empty object).
    pub rope: serde_json::Value,
    /// rope_theta from the rope object or the top level.
    pub rope_theta: f32,
}

/// The tokenizer.json facts the conversion needs.
#[derive(Debug, Clone)]
pub struct TokenizerInfo {
    /// Token strings by id, sized to the vocab.
    pub tokens: Vec<String>,
    /// GGML token types by id (1 normal, 3 control,
    /// 4 user defined, 5 unused).
    pub token_types: Vec<i32>,
    /// BPE merge strings, in order.
    pub merges: Vec<String>,
    /// bos_token_id from generation or config, when numeric.
    pub bos: Option<u32>,
    /// eos_token_id from generation or config, when numeric.
    pub eos: Option<u32>,
    /// tokenizer.ggml.add_bos_token.
    pub add_bos: bool,
    /// tokenizer.ggml.add_eos_token.
    pub add_eos: bool,
    /// The chat template text (default template only; named
    /// templates ride as extra keys in the writer).
    pub chat_template: Option<String>,
    /// Named chat templates beyond the default.
    pub named_templates: Vec<(String, String)>,
}

/// Everything a conversion will do, worked out before any
/// bytes move: the plan the shell shows and checks storage
/// against, and the converter executes.
#[derive(Debug, Clone)]
pub struct ConversionPlan {
    /// The validated model config.
    pub config: ModelConfig,
    /// The validated tokenizer.
    pub tokenizer: TokenizerInfo,
    /// All tensors across all shards, in shard order.
    pub tensors: Vec<super::header::TensorEntry>,
    /// Total source bytes across the shards.
    pub source_bytes: u64,
    /// Total parameters across all tensors.
    pub total_parameters: u64,
    /// The converted GGUF size estimate, from the named
    /// output bytes-per-parameter setting.
    pub output_estimate_bytes: u64,
    /// Storage the conversion needs: source times the
    /// named multiple.
    pub storage_needed_bytes: u64,
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|_| "Missing model config or tokenizer file.".to_string())?;
    serde_json::from_str(&text).map_err(|_| "Missing model config or tokenizer file.".to_string())
}

fn read_json_optional(path: &Path) -> Option<serde_json::Value> {
    if path.exists() {
        read_json(path).ok()
    } else {
        None
    }
}

fn u32_field(value: &serde_json::Value, key: &str) -> Result<u32, String> {
    value
        .get(key)
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| format!("Invalid model configuration: missing {key}."))
}

/// Validate config.json in the original's order.
pub fn parse_config(dir: &Path, settings: &Settings) -> Result<ModelConfig, String> {
    let config = read_json(&dir.join("config.json"))?;
    let architecture = config
        .get("model_type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !settings
        .safetensors_supported_architectures
        .iter()
        .any(|a| a == &architecture)
    {
        return Err("On-device safetensors conversion currently supports dense \
                    Qwen 2/2.5, Qwen 3 and Llama BPE models. Use a preconverted \
                    GGUF for this architecture."
            .to_string());
    }
    if config.get("quantization_config").is_some()
        || config.get("num_experts").is_some()
        || config.get("num_local_experts").is_some()
    {
        return Err(
            "These weights require a different conversion layout. Use a preconverted GGUF."
                .to_string(),
        );
    }
    let heads = u32_field(&config, "num_attention_heads")?;
    let kv_heads = config
        .get("num_key_value_heads")
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(heads);
    let hidden = u32_field(&config, "hidden_size")?;
    if heads == 0 || kv_heads == 0 || hidden == 0 {
        return Err("Invalid attention configuration.".to_string());
    }
    let head_dim = config
        .get("head_dim")
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(hidden / heads);
    if head_dim == 0 || head_dim % 2 != 0 {
        return Err("Invalid attention head dimensions.".to_string());
    }
    let rope = config.get("rope_parameters").cloned().unwrap_or_else(|| {
        config
            .get("rope_scaling")
            .cloned()
            .unwrap_or(serde_json::Value::Null)
    });
    let rope = if rope.is_null() {
        serde_json::json!({})
    } else {
        rope
    };
    let rope_theta = rope
        .get("rope_theta")
        .and_then(|v| v.as_f64())
        .or_else(|| config.get("rope_theta").and_then(|v| v.as_f64()))
        .unwrap_or(10_000.0) as f32;
    Ok(ModelConfig {
        name: config
            .get("_name_or_path")
            .and_then(|v| v.as_str())
            .unwrap_or("Imported model")
            .to_string(),
        layers: u32_field(&config, "num_hidden_layers")?,
        feed_forward: u32_field(&config, "intermediate_size")?,
        context_length: u32_field(&config, "max_position_embeddings")?,
        vocab_size: config
            .get("vocab_size")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| "Invalid model configuration: missing vocab_size.".to_string())?,
        rms_eps: config
            .get("rms_norm_eps")
            .and_then(|v| v.as_f64())
            .unwrap_or(1e-6) as f32,
        architecture,
        heads,
        kv_heads,
        hidden,
        head_dim,
        rope,
        rope_theta,
    })
}

/// Validate tokenizer.json and its companions.
pub fn parse_tokenizer(
    dir: &Path,
    config: &ModelConfig,
    raw_config: &serde_json::Value,
    settings: &Settings,
) -> Result<TokenizerInfo, String> {
    let tokenizer = read_json(&dir.join("tokenizer.json"))?;
    let model = tokenizer
        .get("model")
        .ok_or_else(|| "Missing model config or tokenizer file.".to_string())?;
    if model.get("type").and_then(|v| v.as_str()) != Some("BPE") {
        return Err("This import requires a BPE tokenizer. Use a preconverted \
                    GGUF for SentencePiece models."
            .to_string());
    }
    let tokenizer_config =
        read_json_optional(&dir.join("tokenizer_config.json")).unwrap_or(serde_json::json!({}));
    let generation = read_json_optional(&dir.join("generation_config.json"))
        .unwrap_or_else(|| raw_config.clone());
    let vocab_size = config.vocab_size as usize;
    if vocab_size == 0 || config.vocab_size > settings.safetensors_max_vocab {
        return Err("Invalid tokenizer vocabulary.".to_string());
    }
    let mut tokens: Vec<String> = (0..vocab_size).map(|i| format!("[PAD{i}]")).collect();
    let mut token_types: Vec<i32> = vec![5; vocab_size];
    let vocab = model
        .get("vocab")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Missing model config or tokenizer file.".to_string())?;
    for (text, id) in vocab {
        let id = id
            .as_u64()
            .ok_or_else(|| "Invalid tokenizer vocabulary.".to_string())? as usize;
        if id >= vocab_size {
            return Err("Tokenizer vocabulary exceeds model vocabulary.".to_string());
        }
        tokens[id] = text.clone();
        token_types[id] = 1;
    }
    if let Some(added) = tokenizer.get("added_tokens").and_then(|v| v.as_array()) {
        for item in added {
            let id = item
                .get("id")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Invalid tokenizer vocabulary.".to_string())?
                as usize;
            if id >= vocab_size {
                return Err("Tokenizer special token exceeds model vocabulary.".to_string());
            }
            tokens[id] = item
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            token_types[id] = if item.get("special").and_then(|v| v.as_bool()) == Some(true) {
                3
            } else {
                4
            };
        }
    }
    let mut merges = Vec::new();
    if let Some(list) = model.get("merges").and_then(|v| v.as_array()) {
        for merge in list {
            if let Some(text) = merge.as_str() {
                merges.push(text.to_string());
            } else if let Some(pair) = merge.as_array() {
                if pair.len() == 2 {
                    merges.push(format!(
                        "{} {}",
                        pair[0].as_str().unwrap_or(""),
                        pair[1].as_str().unwrap_or("")
                    ));
                }
            }
        }
    }
    let special = |key: &str| -> Option<u32> {
        let mut value = generation.get(key).cloned().unwrap_or_else(|| {
            raw_config
                .get(key)
                .cloned()
                .unwrap_or(serde_json::Value::Null)
        });
        if let Some(first) = value.as_array().and_then(|a| a.first()).cloned() {
            value = first;
        }
        value
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| (*v as u64) < config.vocab_size)
    };
    let mut chat_template = None;
    let mut named_templates = Vec::new();
    match tokenizer_config.get("chat_template") {
        Some(serde_json::Value::String(text)) => chat_template = Some(text.clone()),
        Some(serde_json::Value::Array(items)) => {
            for item in items {
                let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let text = item
                    .get("template")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if name == "default" {
                    chat_template = Some(text);
                } else if !name.is_empty() {
                    named_templates.push((name.to_string(), text));
                }
            }
        }
        _ => {}
    }
    if chat_template.is_none() {
        let jinja = dir.join("chat_template.jinja");
        if jinja.exists() {
            chat_template = std::fs::read_to_string(&jinja).ok();
        }
    }
    if chat_template.is_none() {
        return Err("This model has no chat template. Import an Instruct/chat \
                    model or a preconverted GGUF."
            .to_string());
    }
    Ok(TokenizerInfo {
        tokens,
        token_types,
        merges,
        bos: special("bos_token_id"),
        eos: special("eos_token_id"),
        add_bos: tokenizer_config
            .get("add_bos_token")
            .and_then(|v| v.as_bool())
            .unwrap_or(config.architecture == "llama"),
        add_eos: tokenizer_config
            .get("add_eos_token")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        chat_template,
        named_templates,
    })
}

/// Read the raw config.json value (the tokenizer step
/// falls back to it for generation facts).
pub fn read_raw_config(dir: &Path) -> Result<serde_json::Value, String> {
    read_json(&dir.join("config.json"))
}
