# MAP

The flow, in order. The folder tree mirrors this chart: every step
is a module folder, numbered prefixes carry the order, shared
modules live once in shared/.

    request (voice or text)
      -> 05-voice-in (if voice)
      -> 07-agent-loop (plan)
      -> 12-approvals (may this be attempted?)
      -> 04-inference (think, local model by default)
      -> 08-tools-chat or 10-actions (do)
           10-actions reads the world through 09-perception
           11-virtual-display hosts background work
      -> 09-perception (verify what changed)
      -> 07-agent-loop (next step or done)
      -> 14-memory (remember)
      -> 06-voice-out (if voice)

Support modules: 01-config (all settings), 02-model-store (models
and fit), 03-downloader (model files in), 13-skills (playbooks),
15-pals (presets), 16-cloud-brain (the provider system: local,
Anthropic, OpenAI-style, free shelf), 18-provider-router (hands a
conversation to the next model on limit or failure), 17-local-api
(optional). Shared: telemetry, diagnostics, lint-gates.

The relational map lives in docs/relational-map/.
