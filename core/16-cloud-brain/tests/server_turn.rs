//! Phase 14 step 1 proof at the crate level: the shaped
//! server provider answers a chat turn the way a home
//! door answers it.
//!
//! The shaping comes from named settings pointing at a
//! stub door address (a tailnet address, never contacted:
//! this test opens no socket). The request body is built
//! by the same builder every door uses, and the stub
//! door's streamed reply (a canned llama-server style SSE
//! body) is fed through the same stream session every door
//! uses. The turn lands only if the shaped provider, the
//! request shape, and the reply assembly agree.

use pa_cloud_brain::{
    build_body, parse_models, server_shelf_facts, shape_server_provider, ChatMessage,
    ServerConfig, StreamSession, SERVER_PRESET_ID,
};

#[test]
fn shaped_server_provider_answers_a_stub_door_turn() {
    // The user's own settings name their home machine at
    // its tailnet door, with the reference seat selected.
    let config = ServerConfig {
        enabled: true,
        label: "Use my server".to_owned(),
        base_url: String::new(),
        alt_base_url: "http://100.69.46.95:18090/v1".to_owned(),
        key_policy: "none".to_owned(),
        default_model: "AlphaSi".to_owned(),
        default_window: 0,
    };
    let shaped = shape_server_provider(&config);
    let preset = shaped.preset.expect("provider listed");
    assert_eq!(preset.id, SERVER_PRESET_ID);
    assert_eq!(preset.alt_base_url, "http://100.69.46.95:18090/v1");
    assert_eq!(preset.default_model, "AlphaSi");
    assert_eq!(shaped.doors_kept, 1);

    // The shelf sizes the selected model through the
    // catalog habit: the seat's real window.
    let facts = server_shelf_facts(&preset.default_model).expect("seat sized");
    assert_eq!(facts.window, 131_072);

    // The stub door's /models answer parses through the
    // same parser every door uses.
    let models_body = r#"{"object":"list","data":[{"id":"AlphaSi"}]}"#;
    assert_eq!(parse_models(models_body), vec!["AlphaSi".to_owned()]);

    // One chat turn: the request body names the model and
    // asks for a stream, in the OpenAI shape a home door
    // (llama-server and friends) speaks.
    let messages = vec![ChatMessage {
        role: "user".to_owned(),
        content: "Say the door is open.".to_owned(),
        tool_calls: None,
        tool_call_id: None,
    }];
    let body = build_body(&messages, &preset.default_model, 64);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["model"], "AlphaSi");
    assert_eq!(parsed["stream"], true);

    // The stub door's streamed reply assembles into the
    // answer text through the shared stream session.
    let stub_reply = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"The door\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\" is open.\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let mut session = StreamSession::new();
    let mut answer = session.feed(stub_reply.as_bytes());
    answer.push_str(&session.finish());
    assert_eq!(answer, "The door is open.");
}
