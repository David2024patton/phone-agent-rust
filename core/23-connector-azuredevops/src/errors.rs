//! Turning transport failures into plain words.
//!
//! The `Http` seam reports failures as strings that carry the
//! HTTP status code when there is one. This file reads that
//! code and picks the sentence the user should see. The token
//! is never part of a failure message, and nothing here adds
//! it to one.

/// Map an HTTP failure message to a plain-words sentence.
pub(crate) fn plain_http_error(err: &str) -> String {
    if err.contains("401") {
        "Azure DevOps did not accept the saved personal access token. Check the token in Settings and try again.".to_string()
    } else if err.contains("404") {
        "Azure DevOps could not find that. Check the organization, project, and repository names."
            .to_string()
    } else if err.contains("403") {
        "Azure DevOps refused that call. The personal access token may not have the access it needs, or the organization may block it.".to_string()
    } else if err.contains("429") {
        "Azure DevOps usage limit has been reached. Wait a while and try again.".to_string()
    } else {
        format!("The Azure DevOps call failed: {err}")
    }
}
