//! The one error type for the memory store. Every message is
//! plain words, carries ids and reasons where they help, and
//! never carries memory text: an error may land in diagnostics,
//! and memory text never does.

use std::fmt;

/// What went wrong in the memory store.
#[derive(Debug)]
pub enum MemoryError {
    /// The database could not be opened or its schema created.
    OpenFailed(String),
    /// A database read or write failed.
    StoreFailed(String),
    /// A sealed field did not open under this store's key.
    /// This is how a wrong key shows itself.
    WrongKey,
    /// A sealed blob was not shaped like nonce plus ciphertext.
    CorruptSealed,
    /// The password does not open this export file. One plain
    /// message for every export-open failure, so nothing about
    /// the file's insides leaks through the error.
    ExportPassword,
    /// The export file could not be read, written, or parsed.
    ExportFile(String),
    /// A checkpoint payload was not valid JSON where JSON was
    /// required (the forget cascade walks JSON payloads).
    BadPayload(String),
    /// An organisation value was refused: a folder name, a
    /// keyword list, or the trigger-only gate. The message
    /// is the original's own plain words, safe to surface.
    BadOrganisation(String),
    /// A section or agent id value was refused (NG25): the
    /// message says what to change, in plain words, and
    /// carries no memory text.
    BadSection(String),
    /// A consolidation or restore was refused in plain
    /// words: the memories changed since the review, the
    /// cluster is too small, or the digest is not there.
    /// The message names what to do next and never carries
    /// memory text.
    Refused(String),
    /// No memory carries this id (NG27 write hygiene).
    NotThere(u64),
    /// The write is a near duplicate of a stored memory
    /// (NG27). The original's refusal wording, with the
    /// existing memory's id; the text itself never rides
    /// an error, per this module's rule.
    NearDuplicate {
        /// The stored memory the write is too close to.
        existing_id: u64,
    },
    /// The write exactly matches a stored memory that the
    /// decay trim disabled (NG27, the original's wording).
    DuplicateDisabled {
        /// The disabled memory the write matches.
        existing_id: u64,
    },
    /// An update arrived without the exact current text,
    /// or against a text that has since changed (NG27,
    /// the original's wording).
    StaleUpdate,
    /// An update targets a memory the decay trim disabled
    /// (NG27, the original's wording).
    UpdateDisabled {
        /// The disabled memory the update targets.
        existing_id: u64,
    },
    /// An update's replacement text already exists as a
    /// different memory (NG27, the original's wording).
    ReplacementExists {
        /// The memory that already carries the text.
        existing_id: u64,
    },
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryError::OpenFailed(why) => {
                write!(f, "the memory store could not be opened: {why}")
            }
            MemoryError::StoreFailed(why) => {
                write!(f, "the memory store failed: {why}")
            }
            MemoryError::WrongKey => write!(
                f,
                "this memory store does not open with the key provided; \
                 the key does not match the one the store was sealed with"
            ),
            MemoryError::CorruptSealed => write!(
                f,
                "a saved entry in the memory store is damaged and cannot be read"
            ),
            MemoryError::ExportPassword => {
                write!(f, "the password does not open this export file")
            }
            MemoryError::ExportFile(why) => {
                write!(f, "the export file could not be used: {why}")
            }
            MemoryError::BadPayload(why) => {
                write!(f, "a saved checkpoint could not be read: {why}")
            }
            MemoryError::BadOrganisation(why) => write!(f, "{why}"),
            MemoryError::BadSection(why) => {
                write!(f, "the memory section value was refused: {why}")
            }
            MemoryError::Refused(why) => write!(f, "{why}"),
            MemoryError::NotThere(id) => {
                write!(f, "there is no memory #{id}")
            }
            MemoryError::NearDuplicate { existing_id } => {
                write!(
                    f,
                    "Similar memory [id:{existing_id}]. Recall it and update by memory_id, \
                     or set allow_similar only if these are distinct facts."
                )
            }
            MemoryError::DuplicateDisabled { .. } => {
                write!(
                    f,
                    "This fact already exists as a disabled memory. \
                     Enable it in Settings before using it again."
                )
            }
            MemoryError::StaleUpdate => {
                write!(
                    f,
                    "Memory changed or previous_text is missing. \
                     Recall it again before updating."
                )
            }
            MemoryError::UpdateDisabled { .. } => {
                write!(f, "This memory is disabled. Enable it in Settings first.")
            }
            MemoryError::ReplacementExists { existing_id } => {
                write!(f, "The replacement already exists as memory {existing_id}.")
            }
        }
    }
}

impl std::error::Error for MemoryError {}

impl From<rusqlite::Error> for MemoryError {
    fn from(e: rusqlite::Error) -> Self {
        MemoryError::StoreFailed(e.to_string())
    }
}
