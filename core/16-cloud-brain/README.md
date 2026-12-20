# 16-cloud-brain

Optional OpenAI-compatible cloud client. Off by default; the local model is the default brain. Keys stay in the Android Keystore via the shim.

Phase 1 provider core: the pure-Rust half of talking to a cloud door. The network calls live in the Java shell (it owns the keystore and the HTTP stack); this crate owns the preset catalog (presets.rs), request body building (request.rs), incremental SSE parsing (sse.rs), the streaming reply session with think filtering (stream.rs), HTTP failure classification in plain words (errors.rs), secret redaction (redact.rs), the base URL rule (urlrule.rs), and `/models` parsing (models.rs). Provider timeouts and limits are named settings in 01-config (`provider_*`). Real captured door output lives in tests/fixtures/ and pins the parsers in tests/fixtures.rs.
