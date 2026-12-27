//! Safetensors local models (KG14, 0.36.74): on-device
//! conversion of a safetensors model folder to a GGUF the
//! local llama.cpp engine loads, a one-for-one port of the
//! original's converter rules (safetensors_import.cpp and
//! LocalModelDocuments in the study clone).
//!
//! The original rides the same llama.cpp engine we do: it
//! never loads safetensors directly. It validates the folder
//! (config.json, tokenizer.json, and the companion files),
//! renames the tensors to GGUF names, writes an F16 GGUF,
//! and then quantizes that file to Q4_K_M. Our port covers
//! the validation, the rename, and the GGUF write; the
//! quantize step is the one deliberate difference, named in
//! docs/DRIFT-0.36.74.md: our engine path has no quantizer
//! yet, so the converted file stays F16 (larger, same
//! engine, same weights).
//!
//! Every refusal carries the original's plain wording, so a
//! model this converter cannot take says why and points at
//! a preconverted GGUF. Diagnostics ride the caller's diag
//! seam; this module logs nothing itself and never logs
//! tensor contents, only counts and shapes.

mod config;
mod convert;
mod gguf;
mod header;

pub use config::{ConversionPlan, ModelConfig, TokenizerInfo};
pub use convert::{convert_folder, inspect_folder, ConvertReport};
pub use header::{parse_shard_header, TensorEntry};
