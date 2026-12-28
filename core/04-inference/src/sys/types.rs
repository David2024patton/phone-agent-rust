//! Opaque handles, token aliases, and callback types for the
//! llama.cpp C API.

use std::ffi::{c_float, c_void};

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
pub type GgmlEvalCallback = Option<unsafe extern "C" fn(data: *mut c_void, ask: bool) -> bool>;

/// Abort callback slot in the context params (unused here).
pub type GgmlAbortCallback = Option<unsafe extern "C" fn(data: *mut c_void) -> bool>;
