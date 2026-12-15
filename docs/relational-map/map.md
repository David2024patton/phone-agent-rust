# Relational map

Nodes and wires for phone-agent-rust. Plain list form until the
chart is drawn; docs/MAP.md carries the flow in words.

Nodes: app-android (shim), 01-config, 02-model-store, 03-downloader,
04-inference, 05-voice-in, 06-voice-out, 07-agent-loop, 08-tools-chat,
09-perception, 10-actions, 11-virtual-display, 12-approvals,
13-skills, 14-memory, 15-pals, 16-cloud-brain, 17-local-api,
shared/telemetry, shared/diagnostics.

Key wires:
- app-android hosts the core and serves 05, 06, 09, 10, 11.
- 07-agent-loop calls 04, 08, 09, 10, 13, 14, 15; every action
  passes 12-approvals first, no bypass.
- 09-perception asks 12-approvals before any screenshot leaves it.
- 02-model-store reads 01-config and devices.toml; 03-downloader
  fills 02; 04 loads from 02.
- Every module emits to shared/telemetry and shared/diagnostics.
