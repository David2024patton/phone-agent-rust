# Drift ledger: v0.12.0, Phase 2 provider router

Successor to docs/DRIFT-0.11.0.md. That file's record stands
as the Phase 1 record. This file records what 0.12.0 changed
against the captures and the plan: Phase 2, the provider
router, landed inside the provider system Phase 1 built. The
1:1 mapping ledger (docs/MAPPING-LEDGER.md) was updated in
the same cycle; the rows this release moved are recounted
there, and this file carries the shape notes and the honest
remainder.

## What shipped

The Rust core (core/18-provider-router, crate
pa-provider-router):

- The crate is real now; it was a stub. It carries the
  candidate picker, the switch state machine, and the
  decision, trail and pulse JSON.
- The candidate picker checks window fit, and a candidate
  whose window is unknown is never skipped on window
  grounds. A door inside its slow backoff is skipped. A
  warm door goes first, for prompt-cache warmth. Otherwise
  shelf order is preserved.
- Named settings in core/01-config grew the router family:
  router_first_token_timeout_ms=6000,
  router_slow_backoff_ms=30000,
  router_rate_limit_retries=2,
  router_rate_limit_retry_delay_ms=3000, and
  router_max_switches_per_turn=4.
- Presets gained default_model_window and free_shelf flags.
  Kilo's default window is 256000, from the plan.
  Pollinations carries 0: no published window. The free
  shelf selections are the Kilo and Pollinations presets,
  marked free_shelf in the Rust catalog.

The Java shell:

- The JNI session seam lives in app-core router_jni.rs.
- The shell carries Router, RouterSettings and
  RouterActivity. RouterSettings holds the router on/off
  switch and the per-door switches, default on.
- ProviderStore gained an active_pinned flag. It is set
  true only by an explicit model pick in the model picker
  (setActivePinned), and false on other setActive paths.

## Switch rules, as implemented

- Quota: a PROMOTION_MODEL_LIMIT_REACHED failure, a
  classifier code of "quota", or a 429 whose message
  carries the quota wording excludes the whole provider
  for the session and switches immediately.
- Ordinary rate limit: the same door is retried up to 2
  times, waiting 3000 ms between tries, then the router
  switches.
- Other failures before the first token switch: 5xx,
  network or unreachable, bad request, auth, and other
  failures.
- First-token timeout: no first token within 6000 ms
  marks the door slow. A slow door is skipped for
  30000 ms, and the router switches.
- A failure after the first token never switches. The
  partial reply stands, the failure is stated in the
  stored message, and the door rests so the next turn
  starts elsewhere.
- A content refusal never switches.
- Fallback order: another candidate on the shelf first
  (another model, then another door), then the on-device
  model, then a plain-words dry-shelf message. When the
  fallback is the on-device model and the conversation is
  longer than the local window, the reply carries a
  visible marker line saying so.
- Every decision writes "router: " trail lines into
  diagnostics. Telemetry pulses carry event names and
  reason words only: router_switch_quota,
  router_switch_rate_limit, router_switch_failure,
  router_switch_timeout, router_retry_rate_limit,
  router_fallback_local, router_dry, and
  router_midstream_stop.

## Consent and visibility

- Routing applies only to free-shelf selections (Kilo,
  Pollinations presets, marked free_shelf in the Rust
  catalog) that were not explicitly picked.
- A pinned model's failures surface as Phase 1 did: a
  plain message plus the on-device offer pop-up. Pinned
  models are never silently switched.
- The pop-up gains a "Try the free shelf" button that
  force-routes the resent turn once.
- The router on/off switch and the per-door switches live
  in RouterSettings, default on.

## Surfaces that changed

- The Fallbacks card in Models & providers is the real
  router surface now. Its live subtitle shows on or off,
  the first shelf door, and the door count. It opens
  RouterActivity.
- RouterActivity carries the router on/off switch with a
  plain-words explanation, the free shelf order with
  per-door enable switches and up/down reorder, and the
  Switch rules card. The Switch rules card shows the five
  named values read live from the core config JSON.
- The plan/execute split stays a labeled Phase 2 slot.
  It is its own later work and was not built here.
- Providers screen: a "Serving now" badge marks the
  record the router last served through, when it differs
  from the active provider.
- Chat meta row: after a switched turn it names the model
  that actually answered, in the form
  "<modelId> · <providerName>", or
  "<local title> · On this phone" for the on-device
  model.

## Live proof

DONE, live from this VM on 2026-12-20, driving the shipped
RouterSession against the real keyless doors (ignored
integration tests in core/18-provider-router/tests/
live_proof.rs, run with --ignored --nocapture; 2 passed in
101 s):

- pollinations_first_rides_past_refusal: PASSED as
  predicted. Pollinations refused the completion with
  HTTP 400 (its openai-fast alias currently resolves
  upstream to a model name upstream rejects as invalid).
  The shipped classifier read it as failure / bad_request,
  a switchable failure; the router switched and Kilo
  served the turn (visible text "hello", finish_reason
  stop). The trail names both doors and the reason.
- kilo_first_serves_without_switch: PASSED. Kilo served
  the turn on the first door, no switch in the trail.
  One honest observation: that run's first visible piece
  took about 96 s (a parallel Kilo attempt moments later
  took about 2.7 s). The proof harness does not enforce
  the first-token timeout; on the phone the shell's
  watchdog would have tripped the 6000 ms rule, backed
  Kilo off, and switched. That is the timeout rule's job,
  and it is covered by the crate's unit tests.

## Still open, with owners

- The executed-action ledger from plan Phase 2 step 3 is
  NOT in this release. There are no tool side effects yet;
  tools arrive in Phase 6. The router's diagnostics trail
  is the switch record for now. Owner: the tool phases.
- The plan/execute split is still a labeled slot. Owner:
  its own later work.
- Per-chat models are still not built. One active
  provider and model still serve every chat, apart from
  the router serving a free shelf turn through another
  shelf candidate under the rules above. Owner: Phase 1
  remainder.
- Windows are known only for the shipped defaults (Kilo
  256000; Pollinations 0, no published window). Other
  models' windows are unknown, and an unknown window is
  never skipped on window grounds.
- Slow-door backoff is app-lifetime only. It is not
  persisted across restarts.

## Gates for this build

cargo test for pa-provider-router: 26 unit tests plus 1
chain integration test, all passing. The chain test runs
the captured Kilo PROMOTION body through
pa_cloud_brain::classify and switches Kilo to
Pollinations. The pa-config and pa-cloud-brain suites are
green. The Java tree and the release gates belong to the
build lanes and are recorded at release.
