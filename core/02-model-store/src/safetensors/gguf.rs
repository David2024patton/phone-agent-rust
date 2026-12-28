//! The GGUF writer: the converted file the local
//! llama.cpp engine loads. Layout is GGUF version 3 with
//! the default 32-byte alignment, the metadata set the
//! original's converter writes, and tensor data converted
//! the same way (one-dimensional tensors as F32, llama
//! attention q/k row permutation, llama3 rope frequency
//! tensor). The one difference from the original is the
//! file type: the original quantizes its F16 intermediate
//! to Q4_K_M; this writer ships the F16 file itself,
//! because our engine path has no quantizer yet. The
//! difference is named in docs/DRIFT-0.36.74.md.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::config::ConversionPlan;
use super::header::TensorEntry;

/// GGUF metadata value kinds this writer emits.
enum KvValue {
    Str(String),
    U32(u32),
    F32(f32),
    Bool(bool),
    StrArray(Vec<String>),
    I32Array(Vec<i32>),
}

/// GGUF type codes.
const GGUF_STRING: u32 = 8;
const GGUF_ARRAY: u32 = 9;
const GGUF_UINT32: u32 = 4;
const GGUF_FLOAT32: u32 = 6;
const GGUF_BOOL: u32 = 7;
const GGUF_INT32: u32 = 5;
/// ggml tensor type codes.
const GGML_F32: u32 = 0;
const GGML_F16: u32 = 1;
/// llama ftype MOSTLY_F16.
const FTYPE_MOSTLY_F16: u32 = 1;
/// GGML_QNT_VERSION.
const QNT_VERSION: u32 = 2;
/// The GGUF default alignment.
const ALIGNMENT: u64 = 32;

fn align(offset: u64) -> u64 {
    offset.div_ceil(ALIGNMENT) * ALIGNMENT
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_str(out: &mut Vec<u8>, value: &str) {
    write_u64(out, value.len() as u64);
    out.extend_from_slice(value.as_bytes());
}

fn write_kv(out: &mut Vec<u8>, key: &str, value: &KvValue) {
    write_str(out, key);
    match value {
        KvValue::Str(text) => {
            write_u32(out, GGUF_STRING);
            write_str(out, text);
        }
        KvValue::U32(number) => {
            write_u32(out, GGUF_UINT32);
            write_u32(out, *number);
        }
        KvValue::F32(number) => {
            write_u32(out, GGUF_FLOAT32);
            out.extend_from_slice(&number.to_le_bytes());
        }
        KvValue::Bool(flag) => {
            write_u32(out, GGUF_BOOL);
            out.push(u8::from(*flag));
        }
        KvValue::StrArray(items) => {
            write_u32(out, GGUF_ARRAY);
            write_u32(out, GGUF_STRING);
            write_u64(out, items.len() as u64);
            for item in items {
                write_str(out, item);
            }
        }
        KvValue::I32Array(items) => {
            write_u32(out, GGUF_ARRAY);
            write_u32(out, GGUF_INT32);
            write_u64(out, items.len() as u64);
            for item in items {
                write_u32(out, *item as u32);
            }
        }
    }
}

/// The rope scaling type word from the config's rope
/// object: rope_type, falling back to type, then "default".
fn rope_scaling_type(plan: &ConversionPlan) -> String {
    let rope = &plan.config.rope;
    rope.get("rope_type")
        .or_else(|| rope.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string()
}

/// The llama3 rope frequency factors, when the scaling
/// type is llama3. The math is the original converter's.
fn rope_factors(plan: &ConversionPlan) -> Result<Option<Vec<f32>>, String> {
    if rope_scaling_type(plan) != "llama3" {
        return Ok(None);
    }
    let rope = &plan.config.rope;
    let get = |key: &str, fallback: f32| {
        rope.get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(fallback as f64) as f32
    };
    let factor = get("factor", 8.0);
    let low = get("low_freq_factor", 1.0);
    let high = get("high_freq_factor", 4.0);
    let old_context = get("original_max_position_embeddings", 8192.0);
    if factor <= 0.0 || low <= 0.0 || high <= low {
        return Err("Invalid Llama RoPE scaling.".to_string());
    }
    let head_dim = plan.config.head_dim;
    let mut factors = Vec::new();
    let mut i = 0;
    while i < head_dim {
        let frequency = 1.0f32 / plan.config.rope_theta.powf(i as f32 / head_dim as f32);
        let wavelength = 2.0 * std::f32::consts::PI / frequency;
        let mut value = 1.0f32;
        if wavelength > old_context / low {
            value = factor;
        } else if wavelength >= old_context / high {
            let smooth = (old_context / wavelength - low) / (high - low);
            value = 1.0 / ((1.0 - smooth) / factor + smooth);
        }
        factors.push(value);
        i += 2;
    }
    Ok(Some(factors))
}

/// Build the metadata key set, in the original's order.
fn metadata(plan: &ConversionPlan) -> Result<Vec<(String, KvValue)>, String> {
    let config = &plan.config;
    let arch = config.architecture.clone();
    let mut kv: Vec<(String, KvValue)> = Vec::new();
    let mut push = |key: String, value: KvValue| kv.push((key, value));
    push("general.architecture".into(), KvValue::Str(arch.clone()));
    push("general.name".into(), KvValue::Str(config.name.clone()));
    push("general.file_type".into(), KvValue::U32(FTYPE_MOSTLY_F16));
    push(
        "general.quantization_version".into(),
        KvValue::U32(QNT_VERSION),
    );
    let prefixed = |name: &str| format!("{arch}.{name}");
    push(
        prefixed("context_length"),
        KvValue::U32(config.context_length),
    );
    push(prefixed("embedding_length"), KvValue::U32(config.hidden));
    push(prefixed("block_count"), KvValue::U32(config.layers));
    push(
        prefixed("feed_forward_length"),
        KvValue::U32(config.feed_forward),
    );
    push(prefixed("attention.head_count"), KvValue::U32(config.heads));
    push(
        prefixed("attention.head_count_kv"),
        KvValue::U32(config.kv_heads),
    );
    push(
        prefixed("attention.key_length"),
        KvValue::U32(config.head_dim),
    );
    push(
        prefixed("attention.value_length"),
        KvValue::U32(config.head_dim),
    );
    push(
        prefixed("rope.dimension_count"),
        KvValue::U32(config.head_dim),
    );
    let scaling = rope_scaling_type(plan);
    if scaling != "default" && scaling != "llama3" {
        if scaling != "linear" && scaling != "yarn" {
            return Err("This model requires an unsupported RoPE conversion. \
                        Use a preconverted GGUF."
                .to_string());
        }
        push(prefixed("rope.scaling.type"), KvValue::Str(scaling.clone()));
        let factor = config
            .rope
            .get("factor")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "Invalid Llama RoPE scaling.".to_string())? as f32;
        push(prefixed("rope.scaling.factor"), KvValue::F32(factor));
        if let Some(original) = config
            .rope
            .get("original_max_position_embeddings")
            .and_then(|v| v.as_u64())
        {
            push(
                prefixed("rope.scaling.original_context_length"),
                KvValue::U32(original as u32),
            );
        }
    }
    push(prefixed("rope.freq_base"), KvValue::F32(config.rope_theta));
    push(
        prefixed("attention.layer_norm_rms_epsilon"),
        KvValue::F32(config.rms_eps),
    );
    push(
        prefixed("vocab_size"),
        KvValue::U32(config.vocab_size as u32),
    );
    let tokenizer = &plan.tokenizer;
    push(
        "tokenizer.ggml.model".into(),
        KvValue::Str("gpt2".to_string()),
    );
    push(
        "tokenizer.ggml.pre".into(),
        KvValue::Str(if arch == "llama" {
            "llama-bpe".to_string()
        } else {
            "qwen2".to_string()
        }),
    );
    push(
        "tokenizer.ggml.tokens".into(),
        KvValue::StrArray(tokenizer.tokens.clone()),
    );
    push(
        "tokenizer.ggml.token_type".into(),
        KvValue::I32Array(tokenizer.token_types.clone()),
    );
    push(
        "tokenizer.ggml.merges".into(),
        KvValue::StrArray(tokenizer.merges.clone()),
    );
    if let Some(bos) = tokenizer.bos {
        push("tokenizer.ggml.bos_token_id".into(), KvValue::U32(bos));
    }
    if let Some(eos) = tokenizer.eos {
        push("tokenizer.ggml.eos_token_id".into(), KvValue::U32(eos));
    }
    push(
        "tokenizer.ggml.add_bos_token".into(),
        KvValue::Bool(tokenizer.add_bos),
    );
    push(
        "tokenizer.ggml.add_eos_token".into(),
        KvValue::Bool(tokenizer.add_eos),
    );
    if let Some(template) = &tokenizer.chat_template {
        push(
            "tokenizer.chat_template".into(),
            KvValue::Str(template.clone()),
        );
    }
    for (name, template) in &tokenizer.named_templates {
        push(
            format!("tokenizer.chat_template.{name}"),
            KvValue::Str(template.clone()),
        );
    }
    Ok(kv)
}

/// One tensor's info block facts.
struct TensorInfo {
    name: String,
    dims: Vec<u64>,
    ggml_type: u32,
    offset: u64,
    bytes: u64,
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exponent = ((bits >> 10) & 0x1f) as i32;
    let fraction = (bits & 0x3ff) as u32;
    let value = match exponent {
        0 => {
            if fraction == 0 {
                0.0
            } else {
                // Subnormal: normalize by shifting.
                let mut frac = fraction;
                let mut exp = -14i32;
                while frac & 0x400 == 0 {
                    frac <<= 1;
                    exp -= 1;
                }
                frac &= 0x3ff;
                f32::from_bits((sign << 31) | (((exp + 127) as u32) << 23) | (frac << 13))
            }
        }
        31 => {
            if fraction == 0 {
                if sign == 1 {
                    f32::NEG_INFINITY
                } else {
                    f32::INFINITY
                }
            } else {
                f32::NAN
            }
        }
        _ => {
            f32::from_bits((sign << 31) | (((exponent - 15 + 127) as u32) << 23) | (fraction << 13))
        }
    };
    // Every branch above already encoded the sign bit.
    value
}

fn bf16_to_f32(bits: u16) -> f32 {
    f32::from_bits((bits as u32) << 16)
}

/// Read one tensor's raw bytes from its shard.
fn read_tensor(entry: &TensorEntry) -> Result<Vec<u8>, String> {
    let mut file = std::fs::File::open(&entry.file)
        .map_err(|e| format!("Could not read a safetensors shard: {e}"))?;
    file.seek(SeekFrom::Start(entry.offset))
        .map_err(|e| format!("Could not read a safetensors shard: {e}"))?;
    let mut data = vec![0u8; entry.length as usize];
    file.read_exact(&mut data)
        .map_err(|_| "Truncated model tensor.".to_string())?;
    Ok(data)
}

/// Convert a half-precision tensor's bytes to F32 bytes.
fn halves_to_f32(data: &[u8], dtype: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    for pair in data.chunks_exact(2) {
        let bits = u16::from_le_bytes([pair[0], pair[1]]);
        let value = if dtype == "F16" {
            f16_to_f32(bits)
        } else {
            bf16_to_f32(bits)
        };
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// The llama attention q/k row permutation, on raw rows.
fn permute_llama_rows(data: &[u8], rows: u64, heads: u32) -> Result<Vec<u8>, String> {
    if rows == 0 || heads == 0 || rows % (heads as u64 * 2) != 0 {
        return Err("Invalid Llama attention shape.".to_string());
    }
    let row_bytes = data.len() as u64 / rows;
    let per_head = rows / heads as u64;
    let half = per_head / 2;
    let mut out = vec![0u8; data.len()];
    for r in 0..rows {
        let local = r % per_head;
        let source = (r / per_head) * per_head + (local % 2) * half + local / 2;
        let src = (source * row_bytes) as usize;
        let dst = (r * row_bytes) as usize;
        out[dst..dst + row_bytes as usize].copy_from_slice(&data[src..src + row_bytes as usize]);
    }
    Ok(out)
}

/// Write the converted GGUF for `plan` to `output`.
pub fn write_gguf(plan: &ConversionPlan, output: &Path) -> Result<u64, String> {
    let kv = metadata(plan)?;
    let factors = rope_factors(plan)?;
    // Tensor infos, with aligned offsets.
    let mut infos: Vec<TensorInfo> = Vec::new();
    let mut offset: u64 = 0;
    for entry in &plan.tensors {
        let mut dims: Vec<u64> = entry.shape.iter().map(|d| *d as u64).collect();
        dims.reverse();
        let bytes = entry.written_bytes();
        infos.push(TensorInfo {
            name: entry.gguf_name.clone(),
            dims,
            ggml_type: if entry.written_as_f32() {
                GGML_F32
            } else {
                GGML_F16
            },
            offset,
            bytes,
        });
        offset = align(offset + bytes);
    }
    if let Some(factors) = &factors {
        let bytes = (factors.len() * 4) as u64;
        infos.push(TensorInfo {
            name: "rope_freqs.weight".to_string(),
            dims: vec![factors.len() as u64],
            ggml_type: GGML_F32,
            offset,
            bytes,
        });
        offset = align(offset + bytes);
    }
    // Header.
    let mut header = Vec::new();
    header.extend_from_slice(b"GGUF");
    write_u32(&mut header, 3);
    write_u64(&mut header, infos.len() as u64);
    write_u64(&mut header, kv.len() as u64);
    for (key, value) in &kv {
        write_kv(&mut header, key, value);
    }
    for info in &infos {
        write_str(&mut header, &info.name);
        write_u32(&mut header, info.dims.len() as u32);
        for dim in &info.dims {
            write_u64(&mut header, *dim);
        }
        write_u32(&mut header, info.ggml_type);
        write_u64(&mut header, info.offset);
    }
    let data_start = align(header.len() as u64);
    let mut file = std::fs::File::create(output)
        .map_err(|_| "Not enough storage to convert the model.".to_string())?;
    file.write_all(&header)
        .map_err(|_| "Not enough storage to convert the model.".to_string())?;
    let zeros = [0u8; 32];
    let mut written = header.len() as u64;
    // Tensor data, in info order (plan order, then rope).
    for (index, entry) in plan.tensors.iter().enumerate() {
        let target = data_start + infos[index].offset;
        if target > written {
            file.write_all(&zeros[..(target - written) as usize])
                .map_err(|_| "Not enough storage to convert the model.".to_string())?;
            written = target;
        }
        let raw = read_tensor(entry)?;
        let data = if entry.written_as_f32() && entry.dtype != "F32" {
            halves_to_f32(&raw, &entry.dtype)
        } else if plan.config.architecture == "llama"
            && (entry.gguf_name.contains("attn_q.weight")
                || entry.gguf_name.contains("attn_k.weight"))
        {
            if entry.shape.len() != 2 {
                return Err("Invalid Llama attention shape.".to_string());
            }
            let heads = if entry.gguf_name.contains("attn_q.weight") {
                plan.config.heads
            } else {
                plan.config.kv_heads
            };
            permute_llama_rows(&raw, entry.shape[0] as u64, heads)?
        } else {
            raw
        };
        if data.len() as u64 != infos[index].bytes {
            return Err("Invalid tensor byte offsets.".to_string());
        }
        file.write_all(&data)
            .map_err(|_| "Not enough storage to convert the model.".to_string())?;
        written += data.len() as u64;
    }
    if let Some(factors) = &factors {
        let info = infos.last().unwrap();
        let target = data_start + info.offset;
        if target > written {
            file.write_all(&zeros[..(target - written) as usize])
                .map_err(|_| "Not enough storage to convert the model.".to_string())?;
            written = target;
        }
        let mut data = Vec::with_capacity(factors.len() * 4);
        for factor in factors {
            data.extend_from_slice(&factor.to_le_bytes());
        }
        file.write_all(&data)
            .map_err(|_| "Not enough storage to convert the model.".to_string())?;
        written += data.len() as u64;
    }
    file.flush()
        .map_err(|_| "Could not finish model conversion.".to_string())?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_conversions_are_exact_for_common_values() {
        // 1.0 in F16 is 0x3c00; -2.0 is 0xc000.
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        // 1.0 in BF16 is 0x3f80.
        assert_eq!(bf16_to_f32(0x3f80), 1.0);
    }
}
