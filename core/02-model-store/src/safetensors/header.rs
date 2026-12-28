//! One safetensors shard's header: the 8-byte little-endian
//! header length, then the JSON tensor index. Parsing and
//! validation follow the original's converter: header size
//! bounds, dtype set (F32, F16, BF16), shape sanity, and
//! byte-offset checks against the real file size. Tensor
//! renaming to GGUF names also lives here, as the
//! original's fixed and per-layer maps.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pa_config::Settings;

/// One tensor located inside one shard file.
#[derive(Debug, Clone, PartialEq)]
pub struct TensorEntry {
    /// The tensor's name in the source safetensors header.
    pub source_name: String,
    /// The GGUF tensor name it converts to. Empty means the
    /// tensor is skipped (the original skips only
    /// rotary_emb.inv_freq).
    pub gguf_name: String,
    /// The source dtype word: F32, F16, or BF16.
    pub dtype: String,
    /// The tensor shape, source order (rows first).
    pub shape: Vec<i64>,
    /// The shard file holding the tensor's bytes.
    pub file: PathBuf,
    /// Absolute byte offset of the tensor data in `file`.
    pub offset: u64,
    /// The tensor data length in bytes.
    pub length: u64,
}

impl TensorEntry {
    /// Element count, validated during parsing.
    pub fn count(&self) -> u64 {
        self.shape.iter().map(|d| *d as u64).product()
    }

    /// Bytes per element for the source dtype.
    pub fn element_bytes(&self) -> u64 {
        match self.dtype.as_str() {
            "F32" => 4,
            _ => 2,
        }
    }

    /// Whether this tensor is written as F32 in the GGUF.
    /// One-dimensional tensors convert to F32, as in the
    /// original (norms and biases are not stored as half).
    pub fn written_as_f32(&self) -> bool {
        self.shape.len() == 1 || self.dtype == "F32"
    }

    /// Bytes this tensor occupies in the written GGUF.
    pub fn written_bytes(&self) -> u64 {
        let count = self.count();
        if self.written_as_f32() {
            count * 4
        } else {
            count * 2
        }
    }
}

/// The GGUF name for a source tensor name, the original's
/// rename map. An empty result means skip the tensor; an
/// error names the unsupported layout in the original's
/// wording.
pub fn tensor_name(name: &str) -> Result<String, String> {
    match name {
        "model.embed_tokens.weight" => return Ok("token_embd.weight".to_string()),
        "model.norm.weight" => return Ok("output_norm.weight".to_string()),
        "lm_head.weight" => return Ok("output.weight".to_string()),
        _ => {}
    }
    if name.contains("rotary_emb.inv_freq") {
        return Ok(String::new());
    }
    if let Some(rest) = name.strip_prefix("model.layers.") {
        if let Some(dot) = rest.find('.') {
            let (index, tail) = rest.split_at(dot);
            if index.chars().all(|c| c.is_ascii_digit()) && !index.is_empty() {
                let mapped = match &tail[1..] {
                    "self_attn.q_proj.weight" => Some("attn_q.weight"),
                    "self_attn.k_proj.weight" => Some("attn_k.weight"),
                    "self_attn.v_proj.weight" => Some("attn_v.weight"),
                    "self_attn.o_proj.weight" => Some("attn_output.weight"),
                    "self_attn.q_proj.bias" => Some("attn_q.bias"),
                    "self_attn.k_proj.bias" => Some("attn_k.bias"),
                    "self_attn.v_proj.bias" => Some("attn_v.bias"),
                    "self_attn.q_norm.weight" => Some("attn_q_norm.weight"),
                    "self_attn.k_norm.weight" => Some("attn_k_norm.weight"),
                    "input_layernorm.weight" => Some("attn_norm.weight"),
                    "post_attention_layernorm.weight" => Some("ffn_norm.weight"),
                    "mlp.gate_proj.weight" => Some("ffn_gate.weight"),
                    "mlp.up_proj.weight" => Some("ffn_up.weight"),
                    "mlp.down_proj.weight" => Some("ffn_down.weight"),
                    _ => None,
                };
                if let Some(mapped) = mapped {
                    return Ok(format!("blk.{index}.{mapped}"));
                }
            }
        }
    }
    Err(format!(
        "This model uses an unsupported tensor layout: {name}. \
         Use a preconverted GGUF for this architecture."
    ))
}

/// Parse and validate one shard file's header, returning
/// its tensors in header order. `names` carries the GGUF
/// names already taken by earlier shards, for the
/// duplicate check.
pub fn parse_shard_header(
    path: &Path,
    settings: &Settings,
    names: &mut BTreeMap<String, bool>,
) -> Result<Vec<TensorEntry>, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("Could not read a safetensors shard: {e}"))?;
    if bytes.len() < 8 {
        return Err("Invalid safetensors header.".to_string());
    }
    let header_size = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let file_size = bytes.len() as u64;
    if header_size == 0
        || header_size > settings.safetensors_header_max_bytes
        || header_size > file_size.saturating_sub(8)
    {
        return Err("Invalid safetensors header.".to_string());
    }
    let header_text = std::str::from_utf8(&bytes[8..8 + header_size as usize])
        .map_err(|_| "Invalid safetensors header.".to_string())?;
    let header: serde_json::Value =
        serde_json::from_str(header_text).map_err(|_| "Invalid safetensors header.".to_string())?;
    let object = header
        .as_object()
        .ok_or_else(|| "Invalid safetensors header.".to_string())?;
    let mut entries = Vec::new();
    for (name, value) in object {
        if name == "__metadata__" {
            continue;
        }
        let gguf_name = tensor_name(name)?;
        if gguf_name.is_empty() {
            continue;
        }
        if names.contains_key(&gguf_name) {
            return Err("Duplicate tensor in weight shards.".to_string());
        }
        names.insert(gguf_name.clone(), true);
        let dtype = value
            .get("dtype")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Invalid safetensors header.".to_string())?;
        let element_size: u64 = match dtype {
            "F32" => 4,
            "F16" | "BF16" => 2,
            _ => {
                return Err("This import requires F32, F16 or BF16 weights. \
                     Use GGUF for prequantized weights."
                    .to_string())
            }
        };
        let shape: Vec<i64> = value
            .get("shape")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        if shape.is_empty() || shape.len() > 4 {
            return Err("Unsupported tensor dimensions.".to_string());
        }
        let mut count: u64 = 1;
        for dim in &shape {
            if *dim <= 0 {
                return Err("Invalid tensor shape.".to_string());
            }
            count = count
                .checked_mul(*dim as u64)
                .ok_or_else(|| "Invalid tensor shape.".to_string())?;
        }
        let offsets = value
            .get("data_offsets")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Invalid tensor byte offsets.".to_string())?;
        let begin = offsets.first().and_then(|v| v.as_u64()).unwrap_or(u64::MAX);
        let end = offsets.get(1).and_then(|v| v.as_u64()).unwrap_or(0);
        let data_region = file_size - 8 - header_size;
        if begin > end || end > data_region || end - begin != count.saturating_mul(element_size) {
            return Err("Invalid tensor byte offsets.".to_string());
        }
        entries.push(TensorEntry {
            source_name: name.clone(),
            gguf_name,
            dtype: dtype.to_string(),
            shape,
            file: path.to_path_buf(),
            offset: 8 + header_size + begin,
            length: end - begin,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn rename_map_matches_the_original() {
        assert_eq!(
            tensor_name("model.embed_tokens.weight").unwrap(),
            "token_embd.weight"
        );
        assert_eq!(
            tensor_name("model.norm.weight").unwrap(),
            "output_norm.weight"
        );
        assert_eq!(tensor_name("lm_head.weight").unwrap(), "output.weight");
        assert_eq!(
            tensor_name("model.layers.3.self_attn.q_proj.weight").unwrap(),
            "blk.3.attn_q.weight"
        );
        assert_eq!(
            tensor_name("model.layers.0.mlp.down_proj.weight").unwrap(),
            "blk.0.ffn_down.weight"
        );
        assert_eq!(tensor_name("model.rotary_emb.inv_freq").unwrap(), "");
        assert!(tensor_name("model.layers.0.self_attn.rotary_emb.inv_freq").is_ok());
        assert!(tensor_name("vision_tower.weight").is_err());
    }

    fn shard_bytes(tensors: &serde_json::Value, data_len: usize) -> Vec<u8> {
        let header = tensors.to_string().into_bytes();
        let mut out = (header.len() as u64).to_le_bytes().to_vec();
        out.extend_from_slice(&header);
        out.extend(std::iter::repeat(0u8).take(data_len));
        out
    }

    #[test]
    fn header_parse_validates_offsets_and_dtype() {
        let dir = std::env::temp_dir().join(format!("pa-st-header-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("model.safetensors");
        let body = shard_bytes(
            &serde_json::json!({
                "model.norm.weight": {"dtype": "F32", "shape": [4], "data_offsets": [0, 16]}
            }),
            16,
        );
        std::fs::write(&path, body).unwrap();
        let mut names = BTreeMap::new();
        let entries = parse_shard_header(&path, &settings(), &mut names).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].gguf_name, "output_norm.weight");
        assert_eq!(entries[0].length, 16);

        let bad = shard_bytes(
            &serde_json::json!({
                "model.norm.weight": {"dtype": "I8", "shape": [4], "data_offsets": [0, 4]}
            }),
            4,
        );
        std::fs::write(&path, bad).unwrap();
        let mut names = BTreeMap::new();
        assert!(parse_shard_header(&path, &settings(), &mut names).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
