//! Turning transport failures into plain words.
//!
//! The `Http` seam reports failures as strings that carry the
//! HTTP status code when there is one. This file reads that
//! code and picks the sentence the user should see. The
//! credential pair is never part of a failure string, so
//! nothing built here can carry it either.

/// Map an HTTP failure message to a plain-words sentence.
pub(crate) fn plain_http_error(err: &str) -> String {
    if err.contains("401") {
        "Bitbucket did not accept the saved email and API token. Check the email, or make a new API token and paste it in again.".to_string()
    } else if err.contains("404") {
        "Bitbucket could not find that. Check the workspace and repository names.".to_string()
    } else if err.contains("403") {
        "Bitbucket refused that call. The API token may not have the access it needs.".to_string()
    } else if err.contains("429") {
        "Bitbucket's usage limit has been reached. Wait a while and try again.".to_string()
    } else {
        format!("The Bitbucket call failed: {err}")
    }
}
