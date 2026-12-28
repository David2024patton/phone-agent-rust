# DRIFT 0.36.72: Configurable fallback chains (KG11)

## What shipped

Parity item KG11, "Configurable fallback chains replaced
by the free-shelf-only auto-router", is CLOSED in this
branch. The ledger count moves 55 to 54 (KG11 closed).

## The divergence, stated plainly

- What the original does: the original AndroidHarness
  carries a user-configured fallback chain
  (llm/FallbackPolicy.kt and llm/FallbackProvider.kt).
  FallbackPolicy is a serializable chain: an enabled
  flag (default false), up to 4 unique targets, each a
  (providerId, model) pair with ids and models capped at
  500 characters, a same-door retry count of 0 to 5
  (default 3), and a sameProviderOnly flag. While a
  chain is live, FallbackProvider may attempt only the
  primary door and the explicitly configured targets;
  it classifies each failure as quota, transient, or
  terminal, retries transient failures on the same
  target up to the retry count, advances to the next
  configured target in order on quota or exhausted
  retries, stops at once on a terminal failure or once
  any output has streamed, rereads the live policy
  before every switch, and announces each switch with a
  ProviderChanged event that does not rewrite the chat's
  saved model selection.
- What our default stays: ours replaced that with
  David's free-shelf-only auto-router (0.12.0): when a
  free door hits its limit or fails, the turn moves by
  itself to the next free no-signup shelf door in shelf
  order, then to the on-device model, then to a plain
  dry-shelf message. Every switch is logged with its
  reason, and no switch ever lands on a paid or signup
  shelf. That road is unchanged in this release and
  stays the default.
- What the setting enables: a named setting,
  router_fallback_chain_enabled in core/01-config,
  OFF by default. When the user turns it on and
  arranges a chain on the Fallbacks screen, a failure
  walks their chain in their order instead of the
  shelf order. The router's honesty rules still apply
  on the chain road: only doors in the user's own
  configured chain are ever attempted (a paid or signup
  door is reachable only because the user put it
  there), every hop is logged with its reason, and
  every reply still stamps the model that actually
  produced it (the router's Done decision names the
  serving provider and model, the value the shell's
  served line and the 0.36.61 ServedStamp law are built
  from).

## How it is built

Settings (core/01-config, all named, nothing hard
coded): router_fallback_chain_enabled (false),
router_fallback_chain_targets (empty list of
(provider id, model id) pairs),
router_fallback_chain_same_provider_only (false),
router_fallback_chain_retries (3, the original's
default), router_fallback_chain_max_retries (5),
router_fallback_chain_max_targets (4),
router_fallback_chain_target_max_chars (500), and the
card labels router_fallback_chain_title and
router_fallback_chain_explanation.

Core (core/18-provider-router):

- src/chain.rs (new module): the chain in one place.
  validate_chain mirrors the original's
  FallbackPolicy.valid() against the named bounds
  (retry range, target cap, uniqueness, non-blank ids
  and models inside the character cap) and names the
  broken rule in plain words. apply_chain shapes the
  filtered candidate shelf into the walk: only chain
  targets, in chain order, with one trail line for
  every excluded candidate, every missing target, and
  every same-provider skip. chain_json and
  apply_chain_json are the shell seam: the chain as
  wire JSON, and a validated write that refuses an
  invalid chain and changes nothing.
- src/session.rs: begin consults the chain after the
  existing window and backoff filtering. Off, invalid,
  or empty leaves the session exactly as before (an
  invalid chain logs why and pulses
  router_chain_invalid). On and valid, the survivors
  are replaced by the chain walk, the warm-provider
  reorder is skipped (the user's order wins), and the
  trail opens with the walk in order
  (router_chain_walk). advance logs each hop as
  "chain hop N" with its reason (router_chain_hop).
  On the chain road, quota no longer removes later
  same-provider candidates (each chain target is the
  user's own explicit pick; the original advances
  target by target the same way), and the rate-limit
  retry bound is the chain's own retry count. The
  dry messages name the chain instead of the shelf.
  Mid-stream failures still never switch, refusals
  still fail at once, the switch cap and the local
  rung still bound the walk, and the Done decision
  still names the serving door.
- Beacon pulses are event names only, never content:
  router_chain_walk, router_chain_hop,
  router_chain_invalid, beside the existing router
  pulses. Trail lines ride the existing diag channel.

Shell (app-core router_jni.rs, Core.java, Router.java,
RouterActivity.java):

- nativeRouterChainJson reads the chain from the live
  settings; nativeSetRouterFallbackChain validates
  and persists a chain write (an invalid chain is
  refused, nothing is written, the answer is false).
- Router.buildCandidates stays free-shelf only. When
  the chain is on, runTurn adds the chain doors (any
  enabled provider record the chain names, with the
  chain's model for it) to the candidate list, and
  shouldRoute also routes a turn whose active door is
  a chain target's provider, so a paid primary can
  fall back along the user's own chain. Pinned picks
  still never route. With the chain off, no chain door
  is ever added, so the default road cannot reach a
  paid door.
- RouterActivity gains the Your fallback chain card
  under the free shelf card: the master switch, the
  explanation from the settings, one row per target
  (provider name, model, Up, Down, Remove), and an
  add row that appends the first saved door with a
  model that is not already in the chain, up to the
  named target cap. A target whose provider is no
  longer saved is shown as skipped by the router.

## Deliberate differences from the original

- One global chain, not per-chat chains. The original
  also carries per-chat overrides (FallbackMode
  DEFAULT, CUSTOM, OFF inside a task record) and a
  per-subagent editor. This release ships the global
  chain only; per-chat chains stay a follow-up and are
  not claimed here.
- The original rereads the live policy before every
  switch, so editing the chain mid-turn changes the
  walk. Ours reads the chain once at begin, from the
  settings the session was opened with; an edit made
  mid-turn applies from the next turn. The trail makes
  the walk that actually happened plain either way.
- The original's stall timeout and per-target thinking
  re-resolution have no counterpart here: ours never
  cancels an attempt by a clock (David's ruling,
  2026-12-22), and thinking levels ride the existing
  attempt path unchanged.
- Chain targets are (provider record id, model)
  pairs, like the original. The add row offers a
  record's serving model (the active model for the
  active record, else its default model); a chain
  naming another model of the same provider can be
  written through the settings file today, and the
  router honors it, but the card does not yet offer a
  per-target model picker.

## Gates

Local runs on this worktree are the gate of record
(the server run was started on the hash-verified
identical tree, then stood down once the local test
run landed, to leave the contended server to the
release build):

- cargo test --workspace: exit 0, 1,706 passed,
  0 failed, 110 suites (scratch/test-0.36.72.log).
  The first local attempt was killed at exit 137
  (out of memory under parallel campaign load on this
  VM, load average 58) before tests ran; the rerun on
  the quieter VM passed in full. The targeted run for
  the changed crates (pa-config 76 passed,
  pa-provider-router 39 passed after one fix) is
  recorded in the landing note: the first chain test
  run caught apply_chain logging the wrong skip
  reason for a missing cross-provider target; the
  check order was fixed and the case is dataset entry
  DA-2026-12-27-08.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- Full-tree javac: exit 0, 390 classes, 8 warnings,
  all pre-existing kinds (scratch/javac-0.36.72.log,
  read directly; the passing run sets -encoding UTF-8,
  the gates script's US-ASCII run fails on the same
  pre-existing unmappable characters in AgentDriver.java
  that 0.36.51 recorded).
- Server tree: /mnt/alphaflux-data/lulu/build-0.36.72-tree
  on ubuntu-server, synced from this worktree;
  chain.rs and session.rs sha256 verified identical
  on both sides before the build.

## Server release build

- APK: 142,092,624 bytes (cap 146,800,640), sha256
  f43307f233dc6d294b21f141133c1705da0f22abad26ebae
  7ff15a5143c2edb1
- Badging: versionCode 115, versionName 0.36.72
- Signer SHA-256:
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  (unchanged)
- 8 native libraries, readelf clean on all (every
  NEEDED entry is in the APK or a system library)

## Proof (emulator harness72, port 5984, ubuntu-server)

The server did not reboot at 02:00 EST as scheduled
(it was still up 19 days when checked at 03:30 EST,
with a restart-required flag and no shutdown timer
visible); the AVD was cloned and verified after the
scheduled window anyway, per the brief. harness72 is
a clone of harness63 (its copied lock files had to be
removed before it would boot: the emulator refused
with a multiple-emulators-same-AVD message). Captures
in ~/workspace/phone-agent-rust/caps72/ locally and on
the server. The APK was installed from the server
build; dumpsys showed versionCode=115,
versionName=0.36.72 before captures.

- Default off (capture 72-1): the Fallbacks screen
  shows the Free model router on, the free shelf
  empty, and the new Your fallback chain card with
  its switch OFF and the settings explanation.
- Chain configured on the card (captures 72-2, 72-3):
  Add a door appended "Stub door" with Up, Down, and
  Remove buttons; the switch then saved on. The
  device settings.json reads back
  router_fallback_chain_enabled=true and targets
  [["prov-stub", "stub/crew"]] at that point, proving
  the UI to JNI to core-settings seam end to end.
- Chain walk (capture 72-7): with the chain reseeded
  to [["prov-stub", "stub/fail"], ["prov-stub",
  "stub/ok"]] against the scripted stub door on server
  localhost:18272 (adb reverse), one chat turn on
  stub/fail produced, in the stub wire log, a POST
  for stub/fail then a POST for stub/ok, and in the
  app diag log: "walking your configured fallback
  chain in your order: stub/fail on Stub door, then
  stub/ok on Stub door", "stub/fail on Stub door
  failed before replying (server_error); switching",
  "chain hop 1: stub/ok on Stub door is next in your
  configured fallback chain", "served by stub/ok on
  Stub door". The reply reads "CHAIN-OK-72 served
  this turn" and its stamp reads "stub/ok · Stub
  door" while the chat header still says stub/fail:
  the served stamp names the door that actually
  answered, and the saved selection was not rewritten.
- Default road after switching the chain back off
  (capture 72-8): the same stub/fail turn produced
  exactly one POST (stub/fail), no stub/ok request,
  no new router lines in the diag log, and the chat
  showed "Provider could not answer" with STAY and
  CHOOSE A MODEL, stamped stub/fail. With the chain
  off there is no silent switch, exactly as before.
- The app showed an "isn't responding" dialog on
  first launch under the server's extreme load (load
  average over 400, more than 100 sessions); after a
  force stop and relaunch it settled and every step
  above ran clean. The dialog is the emulator
  environment, not this release: the same flapping
  was recorded on harness63 for 0.36.63.

## Honest gaps

- Per-chat chains and a per-target model picker on
  the card are not built (see Deliberate differences).
- The proof is emulator-grade, like the rest of the
  campaign: the chain walk, the served stamp, and the
  off state were all proven on harness72 against a
  scripted stub door. A walk against real providers
  on David's phone is still his end test, the same
  standing caveat as every lane in this sweep; no
  part of this item is only provable on a phone, so
  the ledger row closes on the emulator proof.
