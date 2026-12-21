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

#[allow(non_camel_case_types)]
pub mod batch;
#[allow(non_camel_case_types)]
pub mod functions;
#[allow(non_camel_case_types)]
pub mod mtmd_functions;
#[allow(non_camel_case_types)]
pub mod mtmd_params;
#[allow(non_camel_case_types)]
pub mod mtmd_types;
#[allow(non_camel_case_types)]
pub mod params;
#[allow(non_camel_case_types)]
pub mod types;

pub use batch::{LlamaBatch, LlamaChatMessage};
pub use functions::*;
pub use mtmd_functions::*;
pub use mtmd_params::{
    MtmdContextParams, MtmdHelperBitmapWrapper, MtmdHelperInitOpt, MtmdHelperVideoInitParams,
    MtmdInputText,
};
pub use mtmd_types::{
    MtmdBitmap, MtmdContext, MtmdHelperEmbdBatch, MtmdHelperPostDecodeCallback, MtmdHelperVideo,
    MtmdImageTokens, MtmdInputChunk, MtmdInputChunks, MtmdProgressCallback, MTMD_CHUNK_AUDIO,
    MTMD_CHUNK_IMAGE, MTMD_CHUNK_TEXT,
};
pub use params::{LlamaContextParams, LlamaModelParams, LlamaSamplerChainParams};
pub use types::{
    GgmlAbortCallback, GgmlEvalCallback, LlamaContext, LlamaMemory, LlamaModel, LlamaPos,
    LlamaProgressCallback, LlamaSampler, LlamaToken, LlamaVocab,
};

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
        assert_eq!(size_of::<MtmdContextParams>(), 96);
        assert_eq!(size_of::<MtmdInputText>(), 24);
        assert_eq!(size_of::<MtmdHelperInitOpt>(), 56);
        assert_eq!(size_of::<MtmdHelperBitmapWrapper>(), 16);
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
