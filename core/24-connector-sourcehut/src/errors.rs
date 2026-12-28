//! Turning transport failures into plain words.
//!
//! The `Http` seam reports failures as strings that carry the
//! HTTP status code when there is one. This file reads that
//! code and picks the sentence the user should see.

/// Map an HTTP failure message to a plain-words sentence.
pub(crate) fn plain_http_error(err: &str) -> String {
    let lower = err.to_lowercase();
    if err.contains("401") {
        "SourceHut did not accept the saved token. Add a new SourceHut personal access token."
            .to_string()
    } else if err.contains("404") {
        "SourceHut could not find that. Check the SourceHut service address.".to_string()
    } else if err.contains("403") && lower.contains("rate") {
        "SourceHut's usage limit has been reached. Wait a while and try again.".to_string()
    } else if err.contains("403") {
        "SourceHut refused that call. The token may not have the access it needs.".to_string()
    } else if err.contains("429") {
        "SourceHut's usage limit has been reached. Wait a while and try again.".to_string()
    } else {
        format!("The SourceHut call failed: {err}")
    }
}
