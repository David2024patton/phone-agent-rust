//! Token door tests: the Basic header shape for a fake PAT.
//!
//! The expected base64 below is the encoding of the literal
//! string ":fake-pat-123" (empty user name, colon, token),
//! worked out ahead of time, so the test pins the exact
//! header Azure DevOps expects.

use pa_connector_azuredevops::{basic_authorization_header, pat_authorization_header, BASIC_USER};

#[test]
fn basic_user_is_empty() {
    assert_eq!(BASIC_USER, "");
}

#[test]
fn pat_header_is_basic_base64_of_colon_plus_pat() {
    assert_eq!(
        pat_authorization_header("fake-pat-123"),
        "Basic OmZha2UtcGF0LTEyMw=="
    );
}

#[test]
fn basic_header_joins_user_and_pass_with_a_colon() {
    // base64("user:pass") is "dXNlcjpwYXNz".
    assert_eq!(
        basic_authorization_header("user", "pass"),
        "Basic dXNlcjpwYXNz"
    );
}

#[test]
fn pat_header_matches_basic_with_the_empty_user() {
    assert_eq!(
        pat_authorization_header("fake-pat-123"),
        basic_authorization_header("", "fake-pat-123")
    );
}
