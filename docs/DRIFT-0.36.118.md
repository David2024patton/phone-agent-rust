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

## PRE-GATE ADDENDUM (2026-12-27): wiring gap and placement join, recorded

Rebased onto main b3faa25 (0.36.68 live, versionCode 112) at
the pre-gate. The ServerPresence mapping was verified against
0.36.117's parked head 7e206fd, core/16-cloud-brain
server_provider.rs, as the note requires:

- ServerConfig::from_settings reads server_provider_enabled
  plus the two door settings. shape() returns preset None
  when the switch is off, and a preset whose doors the URL
  rule dropped (doors_kept 0, both door strings empty) when
  no door survives. Both map to ServerPresence::Absent.
- A shaped preset with at least one kept door maps to
  ServerPresence::Configured.
- ServerPresence::Refused has no shape()-level source: it is
  a runtime refusal from the configured door at move time,
  which the caller supplies. The mapping is otherwise exactly
  as the park note describes.

WIRING GAP (finisher obligation, NOT done in this release):
the caller wiring in pickup step 3 is larger than the park
note describes, so per the pre-gate brief it was stopped, not
expanded. The exact gaps, verified on main at b3faa25:

1. No boundary hook exists to call decide() from.
   AgentSession (core/07-agent-loop session.rs) is a
   begin/report/command JSON state machine; report() is
   where tool outcomes land, but the session exposes no
   callback, no handoff input assembly, and no place where
   a Move verdict could take effect. app-core agent_jni.rs
   drives the session and likewise has no boundary call
   site for pa-handoff.
2. No persisted read-back adapter exists. The handoff
   builder needs a SavedThreadState the caller marks
   persisted only when read back from the thread store and
   run record. app-core threads.rs load() returns the
   stored thread as a JSON string for the shell; no
   Rust-side adapter produces SavedThreadState (thread id,
   run id, stored messages in ContextMessage shape, and a
   RunSnapshot with steps/tool-results counts) from it.
3. No Move executor exists. Nothing in the tree accepts a
   ContextPackage on the server side or switches a run's
   executing arm mid-run; 0.36.117 only shapes a catalog
   preset. The server continuation transport belongs to
   the later Phase 14 steps (0.36.119 return path,
   0.36.121 connection release). Likewise ApprovalRelay
   has no server-side ask source to relay from until a
   server executor exists.

Finisher obligation at this release's landing (after
0.36.117 has landed and its shape is on the landing base):
build the boundary call site in the agent loop's report
path, the threads/run-record read-back adapter that marks
persisted honestly, and the Move hand-off to the server
provider; route server-side asks through ApprovalRelay with
phone_answer as the only answer path. Until that wiring
lands, the rule is proven at crate level only and no run
moves. This is unchanged from the park record's honest
remainder; the pre-gate only sized it.

PLACEMENT JOIN (recorded, not built): at the later Phase 14
landing the finisher confirms the composition: placement
for a handoff runs through 0.36.120's PolicyGate over
PlacementPolicy::from_settings (core/16-cloud-brain
placement.rs), reached through ONE adapter implementing
pa-handoff's PlacementPolicy trait over that gate (mapping
RequestMeta to PlacementRequest and the gate's decision
back to PlacementVerdict). pa-cloud-brain defines its own
PlacementGate trait and does not depend on pa-handoff, so
the adapter is required; there must be no second placement
check beside it, and NamedDefaultPlacement retires as the
decision's policy once the adapter lands.
