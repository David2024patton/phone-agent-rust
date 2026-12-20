//! Fixture tests against real captured door output.
//!
//! The fixtures under `tests/fixtures/` are real answers
//! from keyless doors, captured during Phase 1 work (they
//! contain no secrets): a full Kilo streaming reply, Kilo's
//! `/models` answer, and the server door's 401 body. These
//! tests pin the provider core to what the doors actually
//! send, not to what the docs say they send.

use pa_cloud_brain::{classify, parse_models, ErrorClass, StreamSession};

const KILO_STREAM: &[u8] = include_bytes!("fixtures/kilo-sse-stream.txt");
const KILO_MODELS: &str = include_str!("fixtures/kilo-models.json");
const ITAK_401: &str = include_str!("fixtures/itak-401.json");

/// Feed the whole Kilo stream through one stream session in
/// small uneven chunks (7 bytes at a time: guaranteed to
/// split lines, JSON strings, and multi-byte characters at
/// awkward places) and collect everything visible.
fn run_kilo_stream() -> (String, StreamSession) {
    let mut session = StreamSession::new();
    let mut visible = String::new();
    for chunk in KILO_STREAM.chunks(7) {
        visible.push_str(&session.feed(chunk));
    }
    visible.push_str(&session.finish());
    (visible, session)
}

#[test]
fn kilo_stream_yields_the_answer_thought_and_usage() {
    let (visible, session) = run_kilo_stream();
    // The reply's only answer content is the one word.
    assert_eq!(visible, "hello");
    // The model reasoned at length before answering.
    assert!(session.thought());
    // The usage chunk near the end of the stream.
    assert_eq!(session.usage(), Some((23, 91, 114)));
    assert_eq!(session.finish_reason(), Some("stop"));
    assert!(session.done());
}

#[test]
fn kilo_stream_visible_text_has_no_replacement_characters() {
    let (visible, _) = run_kilo_stream();
    assert!(!visible.contains('\u{fffd}'), "visible text: {visible:?}");
}

#[test]
fn kilo_models_fixture_lists_the_free_auto_model() {
    let models = parse_models(KILO_MODELS);
    assert!(!models.is_empty());
    assert!(
        models.iter().any(|m| m == "kilo-auto/free"),
        "kilo-auto/free must be in the captured model list"
    );
}

#[test]
fn itak_401_fixture_classifies_as_auth() {
    let c = classify(401, ITAK_401);
    assert_eq!(c.class, ErrorClass::Auth);
    assert_eq!(c.code, "bad_key");
    assert_eq!(c.message, "invalid or missing API key");
}
