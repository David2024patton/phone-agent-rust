//! Tests for the Forgejo OAuth setup check. Every value
//! here is a fixture: the instance is an example address
//! that is never called, and the client id is invented.

use pa_connector_forgejo::oauth_setup::{assess, check_instance, registration_steps, OAuthSetup};

const INSTANCE: &str = "https://forgejo.example.invalid";
const CLIENT_ID: &str = "fixture-client-id";
const MAX_CHARS: u64 = 256;

#[test]
fn no_instance_is_missing_instance() {
    let setup = assess("", CLIENT_ID, MAX_CHARS);
    assert_eq!(setup, OAuthSetup::MissingInstance);
    assert!(!setup.is_ready());
    assert_eq!(setup.state_word(), "missing_instance");
    assert!(setup.sentence().contains("No instance is set yet"));
}

#[test]
fn blank_instance_is_missing_instance() {
    assert_eq!(
        assess("   ", CLIENT_ID, MAX_CHARS),
        OAuthSetup::MissingInstance
    );
}

#[test]
fn instance_without_client_id_is_missing_client_id() {
    let setup = assess(INSTANCE, "", MAX_CHARS);
    assert_eq!(setup, OAuthSetup::MissingClientId);
    assert_eq!(setup.state_word(), "missing_client_id");
    assert!(setup.sentence().contains("token door"));
}

#[test]
fn instance_and_client_id_is_ready() {
    let setup = assess(INSTANCE, CLIENT_ID, MAX_CHARS);
    assert_eq!(setup, OAuthSetup::Ready);
    assert!(setup.is_ready());
    assert_eq!(setup.state_word(), "ready");
}

#[test]
fn trailing_slash_instance_is_ready_and_trimmed() {
    assert_eq!(
        assess(&format!("{INSTANCE}/"), CLIENT_ID, MAX_CHARS),
        OAuthSetup::Ready
    );
    assert_eq!(
        check_instance(&format!("{INSTANCE}/"), MAX_CHARS).unwrap(),
        INSTANCE
    );
}

#[test]
fn schemeless_instance_is_invalid() {
    let setup = assess("forgejo.example.invalid", CLIENT_ID, MAX_CHARS);
    assert_eq!(setup.state_word(), "invalid_instance");
    assert!(setup.sentence().contains("https://"));
}

#[test]
fn hostless_instance_is_invalid() {
    assert_eq!(
        assess("https://", CLIENT_ID, MAX_CHARS).state_word(),
        "invalid_instance"
    );
    assert_eq!(
        assess("https:///path", CLIENT_ID, MAX_CHARS).state_word(),
        "invalid_instance"
    );
}

#[test]
fn spaced_instance_is_invalid() {
    assert_eq!(
        assess("https://forgejo example.invalid", CLIENT_ID, MAX_CHARS).state_word(),
        "invalid_instance"
    );
}

#[test]
fn overlong_instance_is_invalid() {
    let long = format!("https://{}.invalid", "a".repeat(300));
    let setup = assess(&long, CLIENT_ID, MAX_CHARS);
    assert_eq!(setup.state_word(), "invalid_instance");
    assert!(setup.sentence().contains("256"));
}

#[test]
fn http_instance_on_a_lan_is_accepted() {
    assert_eq!(
        assess("http://192.0.2.10:3000", CLIENT_ID, MAX_CHARS),
        OAuthSetup::Ready
    );
}

#[test]
fn registration_steps_carry_redirect_and_public_client_posture() {
    let steps = registration_steps("alphaaide://oauth");
    assert_eq!(steps.len(), 6);
    assert!(steps.iter().any(|s| s.contains("alphaaide://oauth")));
    assert!(steps
        .iter()
        .any(|s| s.contains("confidential client option off")));
    assert!(steps.iter().any(|s| s.contains("client ID")));
}

#[test]
fn state_words_carry_no_input_values() {
    for setup in [
        assess("", CLIENT_ID, MAX_CHARS),
        assess("not a url", CLIENT_ID, MAX_CHARS),
        assess(INSTANCE, "", MAX_CHARS),
        assess(INSTANCE, CLIENT_ID, MAX_CHARS),
    ] {
        assert!(!setup.state_word().contains("fixture"));
        assert!(!setup.state_word().contains("example"));
    }
}
