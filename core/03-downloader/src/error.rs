//! The error type for the download engine.
//!
//! The `Display` strings carry the same information as the Java
//! exception messages they replace: an HTTP failure reads
//! `HTTP 404`, an exhausted redirect chain in `fetch_text` reads
//! `too many redirects`, a short update download reads
//! `update download incomplete`, and a failed final rename reads
//! `rename failed`.

use std::fmt;

/// One download failure, with the reason in plain words.
#[derive(Debug)]
pub enum DlError {
    /// The server answered with a status the engine cannot use.
    /// Displays as `HTTP <code>`, like the Java exception.
    Http(u16),
    /// `fetch_text` followed the whole redirect budget and the
    /// server was still redirecting.
    TooManyRedirects,
    /// An update download finished its retries without reaching
    /// the expected byte count.
    Incomplete,
    /// Renaming the finished `.part` file to its final name failed.
    RenameFailed,
    /// The user paused the download mid-transfer. The
    /// `.part` file is preserved exactly as it stood, so a
    /// later run resumes from those bytes. This is a user
    /// action ending, not a failure: callers map it to the
    /// paused phase, never to failed.
    Paused,
    /// A local file read, write, seek, or rename failed.
    Io(std::io::Error),
    /// The transport could not complete the request at all (DNS,
    /// connection, TLS, timeout). The string is the reason.
    Transport(String),
}

impl fmt::Display for DlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DlError::Http(code) => write!(f, "HTTP {code}"),
            DlError::TooManyRedirects => write!(f, "too many redirects"),
            DlError::Incomplete => write!(f, "update download incomplete"),
            DlError::Paused => write!(f, "update download paused"),
            DlError::RenameFailed => write!(f, "rename failed"),
            DlError::Io(e) => write!(f, "{e}"),
            DlError::Transport(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for DlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DlError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for DlError {
    fn from(e: std::io::Error) -> Self {
        DlError::Io(e)
    }
}
