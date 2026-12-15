//! Raw FFI declarations for the llama.cpp C API, pinned commit
//! 4530d1c (the build the phone app is proven against).
//!
//! The struct layouts below are copied field for field from that
//! commit's `include/llama.h`. The C sizes were measured by
//! compiling a probe against the real headers: llama_model_params
//! 80 bytes, llama_context_params 176, llama_batch 56,
//! llama_chat_message 16, llama_sampler_chain_params 1. The tests
//! in this module assert the Rust layouts against those numbers,
//! so a header drift breaks the test suite, not the phone.
//!
//! Why hand-rolled FFI: the `llama_cpp` crate was evaluated on
//! 2026-12-15 and rejected. Its sys crate hard-codes a bundled
//! 2024-era llama.cpp whose newest architecture is qwen2; it
//! cannot load the SOMPOA Qwen3.5 GGUF ("unknown model
//! architecture: 'qwen35'"), and its build script fails on the
//! Android target. This module links the llama.cpp build we
//! already cross-compile and prove on the device.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_float, c_void};

/// A token id (llama_token).
pub type LlamaToken = i32;
/// A position in a sequence (llama_pos).
pub type LlamaPos = i32;

/// Opaque model handle (struct llama_model).
#[repr(C)]
pub struct LlamaModel {
    _private: [u8; 0],
}

/// Opaque context handle (struct llama_context).
#[repr(C)]
pub struct LlamaContext {
    _private: [u8; 0],
}

/// Opaque vocabulary handle (struct llama_vocab).
#[repr(C)]
pub struct LlamaVocab {
    _private: [u8; 0],
}

/// Opaque sampler handle (struct llama_sampler).
#[repr(C)]
pub struct LlamaSampler {
    _private: [u8; 0],
}

/// Opaque memory handle (llama_memory_t is a pointer typedef).
#[repr(C)]
pub struct LlamaMemory {
    _private: [u8; 0],
}

/// Progress callback for model loading.
pub type LlamaProgressCallback =
    Option<unsafe extern "C" fn(progress: c_float, user_data: *mut c_void) -> bool>;

/// Evaluation callback slot in the context params (unused here).
pub type GgmlEvalCallback =
    Option<unsafe extern "C" fn(data: *mut c_void, ask: bool) -> bool>;

/// Abort callback slot in the context params (unused here).
pub type GgmlAbortCallback = Option<unsafe extern "C" fn(data: *mut c_void) -> bool>;

/// struct llama_model_params (80 bytes at the pinned commit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaModelParams {
    /// ggml_backend_dev_t array, null terminated.
    pub devices: *mut c_void,
    /// const struct llama_model_tensor_buft_override array.
    pub tensor_buft_overrides: *const c_void,
    /// Layers to store in VRAM.
    pub n_gpu_layers: i32,
    /// enum llama_split_mode.
    pub split_mode: i32,
    /// enum llama_load_mode.
    pub load_mode: i32,
    /// enum llama_lazy_mode.
    pub lazy_mode: i32,
    /// The GPU used when split mode is none.
    pub main_gpu: i32,
    /// Proportion of the model to offload to each GPU.
    pub tensor_split: *const c_float,
    /// Load progress callback.
    pub progress_callback: LlamaProgressCallback,
    /// Context pointer passed to the progress callback.
    pub progress_callback_user_data: *mut c_void,
    /// const struct llama_model_kv_override array.
    pub kv_overrides: *const c_void,
    /// Only load the vocabulary, no weights.
    pub vocab_only: bool,
    /// Validate model tensor data.
    pub check_tensors: bool,
    /// Use extra buffer types for weight repacking.
    pub use_extra_bufts: bool,
    /// Bypass host buffer.
    pub no_host: bool,
    /// Only load metadata, simulate allocations.
    pub no_alloc: bool,
    /// Load MTP layers.
    pub load_mtp: bool,
}

/// struct llama_context_params (176 bytes at the pinned commit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaContextParams {
    /// Text context, 0 means from the model.
    pub n_ctx: u32,
    /// Logical maximum batch size for llama_decode.
    pub n_batch: u32,
    /// Physical maximum batch size.
    pub n_ubatch: u32,
    /// Max number of sequences.
    pub n_seq_max: u32,
    /// Number of recurrent-state snapshots per sequence.
    pub n_rs_seq: u32,
    /// Max outputs in a ubatch, 0 means n_batch.
    pub n_outputs_max: u32,
    /// Max outputs per sequence.
    pub n_outputs_max_per_seq: u32,
    /// Threads for generation.
    pub n_threads: i32,
    /// Threads for batch processing.
    pub n_threads_batch: i32,
    /// enum llama_context_type.
    pub ctx_type: i32,
    /// enum llama_rope_scaling_type.
    pub rope_scaling_type: i32,
    /// enum llama_pooling_type.
    pub pooling_type: i32,
    /// enum llama_attention_type.
    pub attention_type: i32,
    /// enum llama_flash_attn_type.
    pub flash_attn_type: i32,
    /// RoPE base frequency, 0 means from the model.
    pub rope_freq_base: c_float,
    /// RoPE frequency scaling factor.
    pub rope_freq_scale: c_float,
    /// YaRN extrapolation mix factor.
    pub yarn_ext_factor: c_float,
    /// YaRN magnitude scaling factor.
    pub yarn_attn_factor: c_float,
    /// YaRN low correction dim.
    pub yarn_beta_fast: c_float,
    /// YaRN high correction dim.
    pub yarn_beta_slow: c_float,
    /// YaRN original context size.
    pub yarn_orig_ctx: u32,
    /// Backend scheduler evaluation callback.
    pub cb_eval: GgmlEvalCallback,
    /// User data for the evaluation callback.
    pub cb_eval_user_data: *mut c_void,
    /// enum ggml_type for the K cache.
    pub type_k: i32,
    /// enum ggml_type for the V cache.
    pub type_v: i32,
    /// Device cache size for MoE experts kept in host memory.
    pub moe_cache_size: usize,
    /// Share of MoE cache misses computed on the CPU.
    pub moe_cache_cpu_share: c_float,
    /// Abort callback for llama_decode.
    pub abort_callback: GgmlAbortCallback,
    /// User data for the abort callback.
    pub abort_callback_data: *mut c_void,
    /// Extract embeddings.
    pub embeddings: bool,
    /// Offload KQV ops to the GPU.
    pub offload_kqv: bool,
    /// Skip performance timing.
    pub no_perf: bool,
    /// Offload host tensor operations to a device.
    pub op_offload: bool,
    /// Use a full-size SWA cache.
    pub swa_full: bool,
    /// Use a unified KV buffer.
    pub kv_unified: bool,
    /// struct llama_sampler_seq_config array (backend samplers).
    pub samplers: *mut c_void,
    /// Number of backend samplers.
    pub n_samplers: usize,
    /// A source, target or parent context.
    pub ctx_other: *mut LlamaContext,
}

/// struct llama_batch (56 bytes at the pinned commit). Instances
/// are created and freed by llama_batch_init and llama_batch_free;
/// this layout exists so the fields can be filled between calls.
/// Copy, like the C struct: llama_decode and llama_batch_free take
/// it by value while the caller keeps using its own copy.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaBatch {
    /// Number of tokens currently in the batch.
    pub n_tokens: i32,
    /// Token ids, capacity from llama_batch_init.
    pub token: *mut LlamaToken,
    /// Embeddings (unused when token is used).
    pub embd: *mut c_float,
    /// Positions per token.
    pub pos: *mut LlamaPos,
    /// Sequence count per token.
    pub n_seq_id: *mut i32,
    /// Sequence ids per token.
    pub seq_id: *mut *mut i32,
    /// Logits flags per token.
    pub logits: *mut i8,
}

/// struct llama_chat_message (16 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaChatMessage {
    /// Role name, NUL terminated.
    pub role: *const c_char,
    /// Message content, NUL terminated.
    pub content: *const c_char,
}

/// struct llama_sampler_chain_params (1 byte).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaSamplerChainParams {
    /// Skip performance timing in the chain.
    pub no_perf: bool,
}

extern "C" {
    /// Initialize the llama backend (call once).
    pub fn llama_backend_init();
    /// Default model params.
    pub fn llama_model_default_params() -> LlamaModelParams;
    /// Default context params.
    pub fn llama_context_default_params() -> LlamaContextParams;
    /// Load a model from a GGUF file.
    pub fn llama_model_load_from_file(
        path_model: *const c_char,
        params: LlamaModelParams,
    ) -> *mut LlamaModel;
    /// Free a loaded model.
    pub fn llama_model_free(model: *mut LlamaModel);
    /// Create a context from a loaded model.
    pub fn llama_init_from_model(
        model: *mut LlamaModel,
        params: LlamaContextParams,
    ) -> *mut LlamaContext;
    /// Free a context.
    pub fn llama_free(ctx: *mut LlamaContext);
    /// The context's memory (KV cache) handle.
    pub fn llama_get_memory(ctx: *const LlamaContext) -> *mut LlamaMemory;
    /// Clear the memory contents and, when data is set, its buffers.
    pub fn llama_memory_clear(mem: *mut LlamaMemory, data: bool);
    /// The model's vocabulary.
    pub fn llama_model_get_vocab(model: *const LlamaModel) -> *const LlamaVocab;
    /// The model's chat template, or null.
    pub fn llama_model_chat_template(
        model: *const LlamaModel,
        name: *const c_char,
    ) -> *const c_char;
    /// Apply a chat template to messages.
    pub fn llama_chat_apply_template(
        tmpl: *const c_char,
        chat: *const LlamaChatMessage,
        n_msg: usize,
        add_ass: bool,
        buf: *mut c_char,
        length: i32,
    ) -> i32;
    /// Tokenize text. Returns the token count, or a negative number
    /// whose absolute value is the count that would have fit.
    pub fn llama_tokenize(
        vocab: *const LlamaVocab,
        text: *const c_char,
        text_len: i32,
        tokens: *mut LlamaToken,
        n_tokens_max: i32,
        add_special: bool,
        parse_special: bool,
    ) -> i32;
    /// Render one token to its text piece.
    pub fn llama_token_to_piece(
        vocab: *const LlamaVocab,
        token: LlamaToken,
        buf: *mut c_char,
        length: i32,
        lstrip: i32,
        special: bool,
    ) -> i32;
    /// True when the token ends generation.
    pub fn llama_vocab_is_eog(vocab: *const LlamaVocab, token: LlamaToken) -> bool;
    /// Allocate a batch that can hold n_tokens.
    pub fn llama_batch_init(n_tokens: i32, embd: i32, n_seq_max: i32) -> LlamaBatch;
    /// Free a batch from llama_batch_init.
    pub fn llama_batch_free(batch: LlamaBatch);
    /// Decode a batch. Zero means success.
    pub fn llama_decode(ctx: *mut LlamaContext, batch: LlamaBatch) -> i32;
    /// Default sampler chain params.
    pub fn llama_sampler_chain_default_params() -> LlamaSamplerChainParams;
    /// Create a sampler chain.
    pub fn llama_sampler_chain_init(params: LlamaSamplerChainParams) -> *mut LlamaSampler;
    /// Append a sampler to a chain (takes ownership).
    pub fn llama_sampler_chain_add(smpl: *mut LlamaSampler, add: *mut LlamaSampler);
    /// Top-k sampler.
    pub fn llama_sampler_init_top_k(k: i32) -> *mut LlamaSampler;
    /// Top-p sampler.
    pub fn llama_sampler_init_top_p(p: c_float, min_keep: usize) -> *mut LlamaSampler;
    /// Temperature sampler.
    pub fn llama_sampler_init_temp(t: c_float) -> *mut LlamaSampler;
    /// Distribution (final pick) sampler.
    pub fn llama_sampler_init_dist(seed: u32) -> *mut LlamaSampler;
    /// Sample the next token from the last decode.
    pub fn llama_sampler_sample(
        smpl: *mut LlamaSampler,
        ctx: *mut LlamaContext,
        idx: i32,
    ) -> LlamaToken;
    /// Free a sampler or chain.
    pub fn llama_sampler_free(smpl: *mut LlamaSampler);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // Sizes measured from the pinned headers with a C probe.
    #[test]
    fn struct_sizes_match_the_pinned_headers() {
        assert_eq!(size_of::<LlamaModelParams>(), 80);
        assert_eq!(size_of::<LlamaContextParams>(), 176);
        assert_eq!(size_of::<LlamaBatch>(), 56);
        assert_eq!(size_of::<LlamaChatMessage>(), 16);
        assert_eq!(size_of::<LlamaSamplerChainParams>(), 1);
    }

    #[test]
    fn struct_offsets_match_the_pinned_headers() {
        assert_eq!(offset_of!(LlamaContextParams, n_ctx), 0);
        assert_eq!(offset_of!(LlamaContextParams, n_threads), 28);
        assert_eq!(offset_of!(LlamaContextParams, samplers), 152);
        assert_eq!(offset_of!(LlamaContextParams, ctx_other), 168);
        assert_eq!(offset_of!(LlamaModelParams, n_gpu_layers), 16);
        assert_eq!(offset_of!(LlamaModelParams, vocab_only), 72);
    }
}
