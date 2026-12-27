# DRIFT 0.36.118: Phase 14 step 2, the handoff rule

## What shipped

- New crate core/29-handoff (pa-handoff), the handoff rule
  as its own module family:
  - decide.rs: the handoff decision as one pure function
    over the run state at a boundary. Inputs are the
    boundary phase, the server presence, the tool results
    so far, the request metadata, a placement policy, and
    the handoff config. Only a tool-result boundary may
    move; mid-tool, mid-generation, and between-steps
    moments always stay. Checks run strongest first:
    switch off, not at a boundary, server absent or
    refused, too early, placement refusal, then Move.
  - context.rs: the context package, a named and
    versioned structure (PACKAGE_VERSION 1) built from
    saved state only. The builder takes a SavedThreadState
    the caller marks persisted only when read back from
    the thread store and run record; unmarked state is
    refused, so unsaved in-flight buffers cannot move.
    Round-trip fidelity is pinned by tests, and a package
    with an unknown version is refused by the receiver
    side parser.
  - placement.rs: the placement seam. A narrow
    PlacementPolicy trait plus NamedDefaultPlacement, the
    named default that reads the handoff caps and the
    standing never_offload_classes list from
    core/01-config. The never-offload check runs on
    metadata only: classes, app packages, message count,
    and byte size, never payload contents. A BLOCKED
    floor package among the job's apps refuses, through
    the approvals floor table itself.
  - relay.rs: the approval relay. While a run executes on
    the computer arm, an ask the ladder allows or denies
    resolves through the same pure pa-approvals decide the
    local loop uses; an ask the ladder turns into a
    question blocks in the relay until the phone answers
    through phone_answer. The relay has no answer method
    of its own and forces auto-continue off on this road,
    so no approval is ever decided on the computer side
    or by a timer. The BLOCKED floor refusal at all four
    rungs is pinned by a test that walks rungs 0 to 3.
  - telemetry.rs: diag line builders and Beacon event
    names (handoff_decision, handoff_package_built,
    handoff_approval_relayed; Beacon is
    https://pulse.itak.live/pulse). The builders take only
    decisions, counts, and sizes, so no payload is in
    reach of a log line.
- Named settings in core/01-config, nothing hard coded:
  handoff_enabled (default on, the opt-out switch),
  handoff_context_max_bytes (262144),
  handoff_context_max_messages (512),
  handoff_min_tool_results (1). Defaults pinned by a test
  in 01-config.
- Absence is not a failure: with no server provider
  configured, or a refusal from it, the decision is Stay
  with reason server_absent or server_refused and the run
  continues on the phone with no user-visible failure.
  The handoff is an optimization of placement, never a
  new failure mode.
- docs/PARITY-LEDGER.md carries no Phase 14 row (checked
  in this lane). No ledger row flips in this release.

## The 0.36.117 seam dependency (honest)

- Phase 14 step 1 (0.36.117, the server provider shape)
  had built and committed on its branch when this lane
  read it, but had not finished its gates or parked, and
  this branch is off phase1-chat-apk HEAD, which does not
  yet carry it. This release therefore never reads
  0.36.117's server_provider_* settings or its
  ServerConfig directly. Server presence enters the
  decision as the ServerPresence input: the caller maps
  the shaped provider to it (a configured door is
  Configured; no door, or the provider switch off, is
  Absent).
- PICKUP at this release's pre-gate, after 0.36.117 parks:
  verify that mapping against 0.36.117's ServerConfig and
  shape() result, and wire the caller in the agent loop
  and app-core. Until that wiring lands, the decision,
  package, placement, and relay are proven at crate level
  only; no run moves yet. That is this release's main
  remainder, stated plainly.

## The 0.36.120 settings seam

- Placement settings proper (which jobs may offload, by
  size, by Pal, by hand) are Phase 14 step 4, release
  0.36.120. It supplies its own PlacementPolicy
  implementation behind the trait in placement.rs; the
  decision function does not change. The never-offload
  principle already binds through the named default.

## What this release deliberately does not touch

- The return path (step 3, 0.36.119): server turns marked
  in diagnostics and results coming back to the phone
  chat. Not built here.
- Placement settings and the server address settings
  (step 4, 0.36.120, and step 1, 0.36.117). Not built
  here beyond the seams above.
- QR pairing, the Devices sheet, and the websocket line
  (0.36.121). Not built here.
- The Java shell: no Java file changes, so the full-tree
  javac gate runs on the unchanged shell.
- The agent loop's call sites: the decision is a pure
  crate-level function this release; the loop wiring
  rides the pre-gate pickup with the 0.36.117 seam above.

## Proof

- Crate tests pin: the boundary rule (only tool-result
  boundaries move), absent and refused servers staying
  quietly, the switch and the too-early stay, the
  never-offload stay, the placement refusals (class,
  floor package, both size caps), the context package
  round trip, the unsaved-state refusal, the unknown
  version refusal, the floor refusal at every rung, an
  ask blocking until the phone answers, and a phone
  approval unblocking the step.
- Gate counts and the tree hash are in the PR receipts
  comment for this release.
- PHONE-PROOF remainder: the full round trip (a run
  starting on the phone, moving at a boundary, an
  approval answered on the phone while the server works)
  is the Phase 14 phase gate at the final Phase 14
  landing, on the real tailnet with the real server. It
  cannot be proven by this lane: the caller wiring above
  is a pre-gate pickup, and 0.36.117 had not landed when
  this release built. No emulator proof is claimed for
  the handoff itself.
