# DRIFT 0.36.117: Phase 14 step 1, the server provider shape

## What shipped

- A new provider, "Use my server" (preset id `my-server`),
  joins the provider catalog. It is the user's home
  computer presenting itself to the harness as an
  OpenAI-style API door: David's framing for Phase 14,
  "using their home computer like an API but with a
  secure connection, so it all stays local." No vendor
  cloud sits in the middle; the door is the user's own
  machine, on the user's own networks.
- The provider is shaped, not shipped as data. New module
  `server_provider` in core/16-cloud-brain turns the
  named settings into a catalog entry in the exact shape
  of a shipped preset (id, name, base door, alternate
  door, key policy, wire, default model, rate line,
  window, free shelf flag). The app core appends it to
  `nativeProviderPresetsJson`, so the shell's one preset
  habit (ProviderPresets, the picker, the router surface)
  lists it with no shell change at all.
- Named settings, all in core/01-config, nothing hard
  coded: `server_provider_enabled` (the opt-out switch,
  default on), `server_provider_label` (default "Use my
  server"), `server_provider_base_url` (the public https
  door), `server_provider_alt_base_url` (the tailnet
  door), `server_provider_key_policy` ("required",
  "optional", or "none"; an unknown word reads as
  "optional"), `server_provider_default_model`, and
  `server_provider_default_window` (0 means unknown).
  Both doors start empty. No home address ships in the
  app, because every user's server is their own; the two
  standard doors (public https, tailnet) are both there,
  with the same header routing the shell gives every
  preset's door pair.
- Every door passes the existing base URL rule
  (core/16-cloud-brain urlrule) before it is handed on:
  https anywhere, plain http only on this device or the
  tailnet range, with the plaintext warning. A refused
  door is dropped to empty and reported in a diag line
  that names the slot and the reason, never the address.
- The server shelf (new module `server_shelf` in
  core/16-cloud-brain) sizes the models a home door is
  known to serve, through the same catalog habit as every
  other provider: catalog lookup in app-core falls back
  to the shelf for the `my-server` provider, and catalog
  search appends the shelf hits so the models list in the
  picker beside the models.dev entries. One entry ships:
  AlphaSi, the reference home server's actual seat, at
  its real served window of 131,072 tokens. The output
  limit is unpublished and stays 0 (unknown). No price is
  carried, so no estimate is ever quoted for the user's
  own machine. A home door's live listing still comes
  from its own /models answer, parsed by the existing
  models module; the shelf is the sizing fallback, not a
  second listing road.
- Debugging and telemetry from birth: shaping returns
  its diag lines with the shape and the app core writes
  them to the diag log when it renders the catalog; a
  shelf sized lookup logs its road. The Beacon event
  name for a shaping is `server_provider_shaped`
  (TELEMETRY_EVENT_SHAPED in server_provider), counts
  only beside it, never an address, a key, or a payload.
  The pulse emission itself rides the run pulse channel
  the agent loop owns; this release defines the event
  and the count (doors kept) and logs the diag half, and
  wiring the pulse into the presets render is recorded
  as a gap below, not claimed.

## Disposition (what already stood, read before building)

- core/16-cloud-brain already had a full provider core:
  the shipped preset catalog, the four request wires,
  SSE parsing for each wire, the harness pool (the pooled
  free provider behind the `harness` preset), the Kilo
  catalog filter, the models.dev catalog with its bundled
  snapshot, the /models parsers, the URL rule, and the
  prices port. None of it needed rebuilding for this
  step; the new code plugs into the preset catalog and
  the catalog surface.
- The shipped preset `server-door` ("AlphaFlux server
  door") already stood, and stands untouched: it is
  David's own front door, https://ai.itak.live/v1 with
  the tailnet alternate http://100.69.46.95:18090/v1, a
  required key, and no default model. It is one man's
  door shipped as data, not the generic home computer
  provider Phase 14 step 1 names. This release adds the
  generic provider beside it and does not move, rename,
  or repoint the front door preset.
- core/18-provider-router already stood as the pure
  decision half (candidate, outcome, decision, session,
  config) over the `router_*` settings. It walks the
  free shelf only; the server provider is deliberately
  never on the free shelf, and the router needed no
  change for this step.
- core/01-config carried the provider timeouts and the
  harness pool's addresses as named settings, but no
  server address setting existed anywhere: the only
  server addresses in the tree were the front door
  preset's shipped literals and the transcription
  server's own setting. The `server_provider_*` settings
  are the missing remainder this step adds.
- `never_offload_classes` already stood in 01-config as
  named data with no reader; its enforcement is plan
  step 4 (release 0.36.120), not this one, and this
  release does not touch it.
- docs/PARITY-LEDGER.md carries no Phase 14 row (checked:
  no Phase 14 entry exists in the ledger). No ledger row
  flips in this release.

## What this release deliberately does not touch

- The handoff rule (plan step 2, release 0.36.118): work
  moving at tool-result boundaries. Not built here.
- The return path (step 3, 0.36.119): server turns marked
  in diagnostics. Not built here.
- Placement settings and never-offload enforcement
  (step 4, 0.36.120). Not built here; the named data
  stands as it stood.
- QR pairing, the Devices sheet, and the secure
  always-open websocket line (0.36.121, from the
  Antigravity study). Not built here.
- The shipped presets, including the front door: no
  preset changed, no preset test changed.
- The Java shell: no Java file changes. The preset JSON
  the shell already parses carries the new entry, and
  the catalog JNI surfaces the shell already calls carry
  the shelf.

## Proof

- Unit proof (this release's gates): the shaping rules
  (off switch, unconfigured listing, both doors kept,
  refused door dropped with no address in any diag line,
  key policy words, blank label, settings read) and the
  shelf rules (seat sized at 131,072, suffix ids, no
  price, search hits) are pinned by tests in the two new
  modules, beside the new settings default test in
  01-config.
- Stub door proof (the chat turn this release owes):
  the integration test in core/16-cloud-brain/tests/
  server_turn.rs shapes the provider from settings
  naming a tailnet door, sizes its model from the shelf,
  builds the turn's request body with the shared
  builder, and assembles a canned stub door SSE reply
  through the shared stream session into the answer
  text. It opens no socket. The listing half was also
  proven on an emulator (harness117, the parked APK):
  onboarding's provider step builds its services line
  from ProviderPresets.all(), the
  nativeProviderPresetsJson catalog, and the line read
  "AlphaFlux server door, Custom endpoint, Ollama
  (local), LM Studio, Alpha83, Use my server", the new
  entry listed in the catalog on the device. Still
  PHONE-PROOF on David's phone: install the parked APK,
  open the provider picker, confirm "Use my server"
  lists beside the shipped presets, point it at a home
  door on the tailnet, and send one chat turn.
- The real tailnet round trip (plan step 5) and the
  killed server fallback (step 6) are the Phase 14 gate,
  not this release's proof: they run at the final Phase
  14 landing against the real server. This lane did not
  restart, reconfigure, or disturb the live front door
  or its seat.

## Gaps and honest differences

- The Beacon pulse for `server_provider_shaped` is
  defined with its count but not yet emitted: the presets
  render path in app-core has no pulse channel today (no
  JNI render in the app emits one; pulses ride the agent
  loop's run channel). The diag half is live. Wiring the
  pulse belongs with the return path release (0.36.119),
  whose server turn marking owns the pulse surface.
- The shelf ships one model. Other big models a home
  server might seat join the shelf as data when a seat
  is actually measured; listing unmeasured models with
  invented windows would break the catalog's own rule
  that unpublished facts stay unknown.
- The settings screen does not yet group the
  server_provider_* values; they are named, stored, and
  read by the core, and the provider form reaches the
  shaped preset through the catalog. A settings screen
  group for the server door is shell work for a later
  Phase 14 release.
- versionCode 160 is the campaign placeholder; the real
  code is assigned at landing, in numeric order behind
  the current chain.
