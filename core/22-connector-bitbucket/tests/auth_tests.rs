//! Auth shape tests: the token door builds the HTTP Basic
//! header value Bitbucket expects.
//!
//! Every value here is fake on purpose. The fixture pair is
//! an example email and a made-up token, and the expected
//! header is the exact base64 of that fake pair.

use pa_connector_bitbucket::basic_authorization;

#[test]
fn basic_header_is_the_base64_of_email_colon_token() {
    // base64("fake@example.com:fake-token-123")
    let header = basic_authorization("fake@example.com", "fake-token-123");
    assert_eq!(header, "Basic ZmFrZUBleGFtcGxlLmNvbTpmYWtlLXRva2VuLTEyMw==");
}

#[test]
fn basic_header_carries_the_basic_scheme() {
    let header = basic_authorization("someone@example.com", "made-up-token");
    assert!(header.starts_with("Basic "), "{header}");
    // The pair itself is not readable in the header value.
    assert!(!header.contains("someone@example.com"), "{header}");
    assert!(!header.contains("made-up-token"), "{header}");
}
