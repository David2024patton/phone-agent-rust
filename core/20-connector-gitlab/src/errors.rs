//! Turning transport failures into plain words.
//!
//! The `Http` seam reports failures as strings that carry the
//! HTTP status code when there is one. This file reads that
//! code and picks the sentence the user should see.

/// Map an HTTP failure message to a plain-words sentence.
pub(crate) fn plain_http_error(err: &str) -> String {
    let lower = err.to_lowercase();
    if err.contains("401") {
        "GitLab did not accept the saved sign-in. Sign in to GitLab again.".to_string()
    } else if err.contains("404") {
        "GitLab could not find that. Check the project name.".to_string()
    } else if err.contains("403") && lower.contains("rate") {
        "GitLab's usage limit has been reached. Wait a while and try again.".to_string()
    } else if err.contains("403") {
        "GitLab refused that call. The sign-in may not have the access it needs.".to_string()
    } else if err.contains("429") {
        "GitLab's usage limit has been reached. Wait a while and try again.".to_string()
    } else {
        format!("The GitLab call failed: {err}")
    }
}
