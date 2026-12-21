//! Turning transport failures into plain words.
//!
//! The `Http` seam reports failures as strings that carry the
//! HTTP status code when there is one. This file reads that
//! code and picks the sentence the user should see.

/// The plain-words sentence for a 404 reply, named so
/// the write tools can tell "this file is not there"
/// apart from other failures without copying the words.
pub(crate) const NOT_FOUND_TEXT: &str =
    "GitHub could not find that. Check the owner and repository names.";

/// Map an HTTP failure message to a plain-words sentence.
pub(crate) fn plain_http_error(err: &str) -> String {
    let lower = err.to_lowercase();
    if err.contains("401") {
        "GitHub did not accept the saved sign-in. Sign in to GitHub again.".to_string()
    } else if err.contains("404") {
        NOT_FOUND_TEXT.to_string()
    } else if err.contains("403") && lower.contains("rate") {
        "GitHub's usage limit has been reached. Wait a while and try again.".to_string()
    } else if err.contains("403") {
        "GitHub refused that call. The sign-in may not have the access it needs.".to_string()
    } else if err.contains("429") {
        "GitHub's usage limit has been reached. Wait a while and try again.".to_string()
    } else {
        format!("The GitHub call failed: {err}")
    }
}
