//! The extern function declarations for libmtmd: exactly the
//! slice of the mtmd C API and its helper API the multimodal
//! session uses, nothing more. All symbols live in libmtmd.

use std::ffi::{c_char, c_float};

use super::mtmd_params::{
    MtmdContextParams, MtmdHelperBitmapWrapper, MtmdHelperInitOpt, MtmdInputText,
};
use super::mtmd_types::{
    MtmdBitmap, MtmdContext, MtmdImageTokens, MtmdInputChunk, MtmdInputChunks,
};
use super::types::{LlamaContext, LlamaModel, LlamaPos};

extern "C" {
    /// The default media marker text placed in prompts.
    pub fn mtmd_default_marker() -> *const c_char;
    /// Default mtmd context params.
    pub fn mtmd_context_params_default() -> MtmdContextParams;
    /// Create an mtmd context from an mmproj file.
    pub fn mtmd_init_from_file(
        mmproj_fname: *const c_char,
        text_model: *const LlamaModel,
        ctx_params: MtmdContextParams,
    ) -> *mut MtmdContext;
    /// Free an mtmd context.
    pub fn mtmd_free(ctx: *mut MtmdContext);
    /// True when the loaded projector accepts vision input.
    pub fn mtmd_support_vision(ctx: *const MtmdContext) -> bool;
    /// True when the loaded projector accepts audio input.
    pub fn mtmd_support_audio(ctx: *const MtmdContext) -> bool;
    /// Audio sample rate in Hz, or -1 when audio is unsupported.
    pub fn mtmd_get_audio_sample_rate(ctx: *const MtmdContext) -> i32;
    /// Tokenize a prompt with media markers into chunks.
    /// Zero means success.
    pub fn mtmd_tokenize(
        ctx: *const MtmdContext,
        output: *mut MtmdInputChunks,
        text: *const MtmdInputText,
        bitmaps: *const *const MtmdBitmap,
        n_bitmaps: usize,
    ) -> i32;
    /// Encode one media chunk; output lands in the context.
    /// Zero means success. Text chunks are ignored.
    pub fn mtmd_encode_chunk(ctx: *mut MtmdContext, chunk: *const MtmdInputChunk) -> i32;
    /// Output embeddings from the last encode pass.
    pub fn mtmd_get_output_embd(ctx: *mut MtmdContext) -> *mut c_float;
    /// Create an empty chunk list for mtmd_tokenize.
    pub fn mtmd_input_chunks_init() -> *mut MtmdInputChunks;
    /// Number of chunks in a list.
    pub fn mtmd_input_chunks_size(chunks: *const MtmdInputChunks) -> usize;
    /// One chunk from a list.
    pub fn mtmd_input_chunks_get(
        chunks: *const MtmdInputChunks,
        idx: usize,
    ) -> *const MtmdInputChunk;
    /// Free a chunk list and its chunks.
    pub fn mtmd_input_chunks_free(chunks: *mut MtmdInputChunks);
    /// Chunk kind: text, image, or audio (see the constants).
    pub fn mtmd_input_chunk_get_type(chunk: *const MtmdInputChunk) -> i32;
    /// Token count of one chunk.
    pub fn mtmd_input_chunk_get_n_tokens(chunk: *const MtmdInputChunk) -> usize;
    /// Position count of one chunk.
    pub fn mtmd_input_chunk_get_n_pos(chunk: *const MtmdInputChunk) -> LlamaPos;
    /// Default helper init options.
    pub fn mtmd_helper_init_opt_default() -> MtmdHelperInitOpt;
    /// Build a bitmap from an image or audio file on disk.
    pub fn mtmd_helper_bitmap_init_from_file(
        ctx: *const MtmdContext,
        fname: *const c_char,
        placeholder: bool,
        opt: MtmdHelperInitOpt,
    ) -> MtmdHelperBitmapWrapper;
    /// Free a bitmap from the helper.
    pub fn mtmd_bitmap_free(bitmap: *mut MtmdBitmap);
    /// Free a helper video context (video files only).
    pub fn mtmd_helper_video_free(ctx: *mut super::mtmd_types::MtmdHelperVideo);
    /// Evaluate one chunk: text chunks decode their tokens,
    /// media chunks encode then decode their embeddings.
    /// Zero means success.
    pub fn mtmd_helper_eval_chunk_single(
        ctx: *mut MtmdContext,
        lctx: *mut LlamaContext,
        chunk: *const MtmdInputChunk,
        n_past: LlamaPos,
        seq_id: i32,
        n_batch: i32,
        logits_last: bool,
        new_n_past: *mut LlamaPos,
    ) -> i32;
    /// Decode a media chunk from already encoded embeddings.
    /// Zero means success.
    pub fn mtmd_helper_decode_image_chunk(
        ctx: *mut MtmdContext,
        lctx: *mut LlamaContext,
        chunk: *const MtmdInputChunk,
        encoded_embd: *mut c_float,
        n_past: LlamaPos,
        seq_id: i32,
        n_batch: i32,
        new_n_past: *mut LlamaPos,
        callback: super::mtmd_types::MtmdHelperPostDecodeCallback,
        user_data: *mut std::ffi::c_void,
    ) -> i32;
    /// The image tokens handle inside a media chunk.
    pub fn mtmd_input_chunk_get_tokens_image(
        chunk: *const MtmdInputChunk,
    ) -> *const MtmdImageTokens;
}
