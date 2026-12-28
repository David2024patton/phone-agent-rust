//! The batch and chat message layouts. llama_batch_init creates
//! batches and llama_batch_free releases them; the layout exists
//! so the fields can be filled between calls.

use std::ffi::{c_char, c_float};

use super::types::{LlamaPos, LlamaToken};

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
