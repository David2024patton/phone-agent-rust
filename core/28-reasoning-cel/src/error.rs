//! The one error type every refusal in this crate uses.
//!
//! The original surfaces mapping failures as an
//! `IllegalArgumentException` whose message is
//! `Reasoning mapping: ` plus the underlying message cut to
//! 500 characters, with `Invalid expression` standing in
//! when there is no underlying message
//! (`llm/ReasoningMapping.kt`, the evaluate catch block).
//! [`MappingError`] carries the inner message; its
//! `Display` produces exactly that surfaced form, so a
//! caller that prints the error shows the user the same
//! words the original shows. The 500 character cut uses the
//! default bound; the engine cuts with the active bounds
//! before constructing the error, so `Display` never needs
//! to know them.

use std::fmt;

/// A mapping refusal: the inner reason, in plain words.
/// Every check in the crate (length, parse, evaluation,
/// conversion, result shape) fails through this type, so no
/// refusal is ever a panic or a bare OS error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MappingError {
    inner: String,
}

impl MappingError {
    /// Build an error from its inner message, already cut to
    /// the active error bound by the caller.
    pub fn new(inner: impl Into<String>) -> MappingError {
        MappingError {
            inner: inner.into(),
        }
    }

    /// The inner message, without the surfaced prefix.
    pub fn inner(&self) -> &str {
        &self.inner
    }

    /// Cut an inner message to `max_chars` characters, the
    /// way the original cuts with `take(500)`.
    pub fn cut(inner: &str, max_chars: usize) -> String {
        inner.chars().take(max_chars).collect()
    }
}

impl fmt::Display for MappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inner = if self.inner.is_empty() {
            "Invalid expression"
        } else {
            &self.inner
        };
        write!(f, "Reasoning mapping: {inner}")
    }
}

impl std::error::Error for MappingError {}
