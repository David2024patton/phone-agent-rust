//! The parameter structs, copied field for field from the pinned
//! commit's include/llama.h. Sizes and offsets are asserted
//! against the C measurements in sys::tests.

use std::ffi::{c_float, c_void};

use super::types::{GgmlAbortCallback, GgmlEvalCallback, LlamaContext, LlamaProgressCallback};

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

/// struct llama_sampler_chain_params (1 byte).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LlamaSamplerChainParams {
    /// Skip performance timing in the chain.
    pub no_perf: bool,
}
