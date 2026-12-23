//! The documents error type: every refusal is a plain
//! sentence the shell can show verbatim.

use std::fmt;

/// One documents failure. The `Display` text is the plain
/// reason string; callers never need to reword it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentError {
    /// The file is encrypted and the password we have
    /// (none, or the one supplied) does not open it.
    PasswordRequired,
    /// A page the classifier marked for OCR has no
    /// extractable image, so it cannot be read yet.
    PageUnreadable(u32),
    /// A named feature is not built into this build.
    NotBuilt(&'static str),
    /// Any other engine or IO failure, with its plain
    /// reason attached.
    Failed(String),
}

impl DocumentError {
    /// Build a `Failed` error from any displayable cause.
    pub fn failed(cause: impl fmt::Display) -> Self {
        DocumentError::Failed(cause.to_string())
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocumentError::PasswordRequired => write!(
                f,
                "This PDF is password protected and the password we have does not open it. Import it again with its password."
            ),
            DocumentError::PageUnreadable(page) => write!(
                f,
                "Page {page} needs OCR but has no extractable image, so this page cannot be read yet."
            ),
            DocumentError::NotBuilt(what) => {
                write!(f, "The {what} part of the documents module is not built into this app build.")
            }
            DocumentError::Failed(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for DocumentError {}
