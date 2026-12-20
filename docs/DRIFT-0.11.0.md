# Drift ledger: v0.11.0, Phase 1 providers

Successor to docs/DRIFT-0.10.2.md. That file's record stands
as the completion stage one record. This file records what
0.11.0 changed against the captures and the plan: Phase 1,
the provider system, landed inside the 0.10.0 skeleton. The
1:1 mapping ledger (docs/MAPPING-LEDGER.md) was updated in
the same cycle; the rows this release moved are recounted
there, and this file carries the shape notes and the honest
remainder.

## What shipped

The Rust core (core/16-cloud-brain, crate pa-cloud-brain):

- The crate is real now; it was a stub. It carries the preset
  catalog, the chat-completions request builder, an
  incremental SSE parser, a stream session, an HTTP error
  classifier, a secret redactor, the plaintext URL rule, and
  a /models parser.
- The stream session reuses the byte-safe ThinkFilter:
  reasoning deltas and think blocks inside the content both
  count as thought. Thought is separated and never shown.
- The error classifier speaks plain words: auth, limit,
  failure, and refusal each get their own message shape.
- The plaintext rule: https is required. Plain http is
  allowed only for localhost or a tailnet address in
  100.64/10, and that case carries a warning.
- Tests: 47 unit tests plus 4 fixture tests, run green in
  this cycle. The fixtures are real captured Kilo door
  output: the visible answer is exactly "hello" and the
  usage reads 23 / 91 / 114 (prompt / completion / total).
  A captured ai.itak.live 401 fixture classifies as auth.
- Named settings in core/01-config grew the provider family:
  connect, read, probe, and stream idle timeouts, the probe
  token budget (provider_probe_max_tokens), and
  never_offload_classes. The last one is named data only
  this phase; nothing reads the list yet, and enforcement
  lands with the later phases that route work off the
  device.

The Java shell:

- ProviderStore: persisted provider records plus the active
  selection. ProviderPresets reads the Rust preset JSON, so
  the catalog has one source.
- KeyVault: provider keys are wrapped with Android Keystore
  AES-GCM and held in app-private storage. Keys are masked
  everywhere and never logged. The fallback case is in the
  remainder list below.
- ProviderProbe: the Test connection check. GET /models
  first; on a 404 or 405, or an empty list, it falls back
  to a one-word completion. Results are stated in plain
  words, and models from a successful probe are tappable
  to fill the Model field.
- RemoteProvider: chat over any configured provider,
  streaming, with the full conversation history sent each
  turn, think filtering on, and the provider name in the
  chat meta row.

Presets shipped:

- Six core presets in the Rust catalog: the AlphaFlux
  server door (https://ai.itak.live/v1, tailnet alternate
  http://100.69.46.95:18090/v1, key required), Custom
  endpoint (key optional), Ollama
  (http://localhost:11434/v1, keyless), LM Studio
  (http://localhost:1234/v1, keyless), Kilo free
  (https://api.kilo.ai/api/gateway, keyless, default
  kilo-auto/free), and Pollinations free
  (https://text.pollinations.ai/openai, keyless, default
  openai-fast).
- Six more services connect as custom-style presets with
  editable default base URLs and required keys: OpenRouter,
  OpenAI, Groq, DeepSeek, Together, and Mistral. They live
  in the shell catalog (ProviderCatalog), not in the Rust
  preset list.
- OpenAI (Responses) stays a slot. It is a different API
  shape from chat completions and was not bent into this
  phase. A2Agent stays unbuilt: no preset, connectable only
  through Custom endpoint if it offers a compatible door.

## Surfaces that changed

- Add provider sheet, fully functional. Step 1 is the
  picker, step 2 the form (name, base URL, key as a
  password field with mask and Replace in edit mode, model
  field, plaintext warning before save, URL refusal with
  its reason, Test connection), step 3 the confirmation.
  Edit and Delete exist; delete removes the record, the
  key, and the active selection.
- Integration fix, sheet step 1: three core presets had no
  catalog rows, so the sheet could not reach them. "AlphaFlux
  server door", "Kilo", and "Pollinations" were added to
  ProviderCatalog.featured(), the two free ones under a new
  KIND_FREE subline ("Free · no key needed"). All six core
  presets are now reachable from the sheet, not just from
  onboarding copy.
- The model picker lists live-fetched models per provider,
  with favourites and recents across sources and the
  current selection checked. Its footer says "For all
  chats": one active provider and model still serve every
  chat.
- Providers screen lists the real configured providers,
  with the Active badge and each provider's key state.
  Models & providers, Current configuration, reads the real
  active provider and model. The plan/execute surface and
  Fallbacks stay Phase 2 slots.
- A mid-answer failure, or a failure at the turn, is
  stated plainly in the chat, and a pop-up offers the
  on-device model. There is no silent swap. The router is
  Phase 2.
- Onboarding gained the external-provider step the plan
  promised: skippable, and a saved provider alone completes
  it. Its privacy step no longer overclaims: a connected
  provider receives what you send it.
- Integration fix, onboarding gate: HomeActivity.hasAnyModel()
  now also counts a saved ProviderStore provider (the gap
  was found by lane J5). A provider-only user is not sent
  back into onboarding on every cold start.
- Integration fix, cleartext: AndroidManifest.xml now sets
  android:usesCleartextTraffic="true", with an explanatory
  comment. targetSdk 34 blocks cleartext by default, which
  would have killed the plan-sanctioned plaintext doors
  (localhost Ollama and LM Studio, the tailnet server-door
  address) at the socket level. The platform flag only
  makes those doors reachable; the enforcement stays in
  the Rust URL rule, which refuses plaintext everywhere
  except localhost and tailnet 100.64/10, with the warning
  shown in the form before save.
- The Provider request log slot text was reworded: it no
  longer claims chats run only on this phone. The surface
  is still a slot; provider requests go to the on-device
  diagnostics with secrets redacted.

## Live proof, from the VM before the build

- ai.itak.live /v1/models answers 401 with an
  OpenAI-shaped auth error: the door is reachable and the
  key gate is real.
- Kilo, keyless: /models answers 200, and a streamed
  kilo-auto/free completion ran end to end. That exact
  stream is the Rust fixture the crate tests run against.
- Pollinations: /models answers 200, but its completion
  alias is currently refused upstream with a 400. That is
  their alias fault, recorded here honestly; the preset
  ships because the door and the model list are real.

## Still open, with owners

- Anthropic and Gemini as native wire shapes: not built.
  The OpenAI-compatible shape is the one general shape
  behind the Provider seam. Owner: Phase 1 remainder.
- OpenAI (Responses): a slot, different API shape.
  A2Agent: unbuilt, Custom endpoint only. Owner: Phase 1
  remainder, if ever.
- The models.dev catalog, prices, and cost tracking: not
  built. The picker reads each provider's live /models
  list; nothing reads models.dev. Owner: Phase 1, step 5.
- Per chat models: not built. One active provider and
  model for all chats, and the picker footer says so.
  Owner: Phase 1 remainder.
- Key pools, rotation, and per provider proxy: not built.
  One key per provider is real. Owner: Phase 1 remainder.
- Custom provider headers: not built. Owner: Phase 1.
- Server-sized context windows: not read. A remote window
  is shown only when known; the picker shows none rather
  than inventing one, and no server props endpoint is
  read. Owner: Phase 1 remainder.
- Vision support follows the model: not built. Live model
  lists carry ids only, no capability data. Owner:
  Phase 1.
- Thinking controls per model: not built. Reasoning is
  separated and hidden; per-model level tables do not
  exist. Manage models (visibility) stays a slot.
  Owner: Phase 1.
- The router, fallback chains, and retry on another
  model: Phase 2, untouched by this release beyond the
  plain failure message and the on-device offer pop-up.
- never_offload_classes enforcement: the named setting
  exists; nothing reads it yet. Owner: the later phases
  that route work off the device.

## Provider-only caveats

- Pollinations: the completion alias is currently refused
  upstream with a 400 (see Live proof). The /models list
  answers, so a probe can pass on the list while a real
  completion through that alias fails until upstream
  fixes the alias.
- KeyVault fallback: if the Keystore wrap itself fails,
  the key falls back to app-private preferences with an
  "unwrapped:" marker and a diagnostic line. That copy is
  plaintext inside app-private storage. It is a recorded
  fallback, not the normal path, and the marker makes it
  findable.
- Nothing in this release is device-verified yet. The
  proof above is VM-side and test-side. David's phone is
  the first on-device check, per the standing rule that a
  lane's word is not verification.

## Gates for this build

cargo test for pa-cloud-brain: 47 unit tests and 4 fixture
tests, all passing, run in this docs cycle. The Java tree
and the release gates belong to the build lanes and are
recorded in the release notes and the commit message.
