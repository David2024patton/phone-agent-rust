//! Module 30-key-pool: multiple API keys per provider with
//! rotation (parity KG8), built to the original
//! AndroidHarness shape in `llm/ProviderControls.kt` and
//! `llm/RotatingKeyProvider.kt`.
//!
//! - `pool`: the pool types and validation (at most the
//!   configured number of named keys, each with its own
//!   enabled switch; distinct ids and values; values are
//!   printable ASCII without spaces, bounded by the named
//!   `provider_key_pool_*` settings in pa-config).
//! - `rotation`: the per-provider cursor, the attempt order,
//!   and the rotation decision (advance on 401, 402, 403,
//!   429, or a rate-limit or quota error code, before any
//!   reply text exists).
//!
//! Storage is the shell's side: pool metadata lives with the
//! provider record and each value lives in the KeyVault under
//! `<recordId>#<keyId>`. This crate never stores, logs, or
//! formats a key value; its summaries name counts only.

mod pool;
mod rotation;

#[cfg(test)]
mod tests;

pub use pool::{KeyPool, PoolKey};
pub use rotation::{
    can_rotate, RotationCursors, EVENT_NONE_ENABLED, EVENT_POOL_EXHAUSTED, EVENT_ROTATE_ADVANCE,
};
