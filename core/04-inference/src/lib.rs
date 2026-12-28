//! Module 04-inference: llama.cpp session management (load,
//! context, sampling, streaming tokens) plus the think filter
//! that hides the model's reasoning from the chat surface.
//!
//! The engine is llama.cpp (C++), pinned at commit 4530d1c and
//! linked as shared libraries; this crate talks to it through the
//! hand-written FFI in `sys` (see that module for why the
//! `llama_cpp` crate was evaluated and rejected). The session in
//! `session` is a behavior port of the 0.6.0 JNI bridge: same call
//! sequence, same sampler chain, same step markers, and text as
//! raw UTF-8 bytes across the seam so emoji survive.

pub mod cancel;
pub mod multimodal;
mod prompt;
pub mod session;
pub mod sys;
pub mod think_filter;

pub use cancel::CancelToken;
pub use multimodal::{MediaInput, MediaKind, MediaSupport};
pub use session::{LoadError, Session, CANCELLED_STEP, GRAMMAR_REFUSAL_STEP, GRAMMAR_ROOT};
pub use think_filter::ThinkFilter;
