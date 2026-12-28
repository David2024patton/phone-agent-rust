# DRIFT 0.36.120: Phase 14 step 4, placement settings

Release 0.36.120, placeholder versionCode 163 (the real code
is assigned at landing; this release lands at 164 in campaign
order, behind 0.36.119). Branch release/0.36.120 off
phase1-chat-apk HEAD a82c7ea.

## What shipped

- core/16-cloud-brain/src/placement.rs (new module): the ONE
  placement gate for offloading work to the user's own home
  computer. Exports: PlacementPolicy (built from settings),
  PlacementRequest, PlacementDecision, PlacementReason,
  ManualChoice, the pure decide function, PolicyGate, and
  the PlacementGate seam trait.
- core/01-config: six new named settings in the house
  pattern, beside the Phase 1 never_offload_classes list
  this release enforces: offload_enabled,
  offload_allowed_pro_ids, offload_allow_no_pro_jobs,
  offload_min_estimated_tokens, offload_min_estimated_bytes,
  offload_max_estimated_bytes. Nothing hard coded in the
  module; every threshold is read from the policy built out
  of these settings.
- VERSION 0.36.120 code 163 placeholder, CHANGELOG entry.

## The decision, and why it cannot read a payload

The decision function signature is
decide(&PlacementPolicy, &PlacementRequest) -> PlacementDecision.
PlacementRequest carries exactly five fields: pro_id
(Option<String>, the Pro id only), classes (Vec<String>,
data class NAMES only), estimated_tokens (u64),
estimated_bytes (u64), and manual (ManualChoice). There is
no payload field, no message text, no file contents, no
tool input anywhere in the input type, so enforcement
against payload contents is impossible by construction,
not by discipline. The tests build the full struct
literally in every case, which pins the field shape: adding
a field breaks every test build until a builder accounts
for it.

Rules, first refusal wins: (1) any carried class named in
never_offload_classes refuses, case-insensitive name match,
over every other rule including the manual choice; (2)
manual ForceLocal refuses; (3) master switch off refuses;
(4) a Pro context must be named in offload_allowed_pro_ids,
and a job with no Pro context is refused unless
offload_allow_no_pro_jobs is on (the no-Pro fallback to the
global posture, recorded here as required); (5) the size
ceiling, when set above 0, refuses oversized jobs; (6)
manual AllowOffload passes the size floor only; (7) the
size floor: estimated tokens at offload_min_estimated_tokens
OR estimated bytes at offload_min_estimated_bytes qualifies.

## Default posture, and why

Deny unless allowed, in data: offload_enabled defaults
false, offload_allowed_pro_ids defaults empty,
offload_allow_no_pro_jobs defaults false, size floors
4096 tokens and 65536 bytes, ceiling 0 (none). Reason: the
never-offload principle from Phase 1 and the plan's step 4
framing. A job leaving the phone for another machine is a
door out; the owner opens it by name (master switch, then
the Pros allowed through it), and a fresh install offloads
nothing. The size floors keep small turns on the phone,
where they are already fast; they are named settings, so
the owner can move them.

## Seam state with 0.36.118

The 0.36.118 lane (handoff rule) had NOT parked when this
lane read the tree: no scratch/0.36.118-landing-state.md,
no release/0.36.118 branch, and the same for 0.36.119.
0.36.117 HAS parked (branch release/0.36.117, head a52b7be)
and its note records that it supplies a settings seam this
release family builds on; its server_provider settings are
not on this branch's base and are not touched here.
Per the brief, this release therefore DEFINES the narrow
seam for the handoff rule to adopt at its pre-gate: the
PlacementGate trait in placement.rs (one method, metadata
in, verdict out), implemented by PolicyGate over the pure
decide function. The dependency is recorded plainly: at
0.36.118's pre-gate, its handoff check must consult this
trait and no second placement check may be written; an
adapter that wraps this gate is fine, a re-decision is not.

## Diagnostics and telemetry

From birth, like every module: decide returns a diag line
with the verdict (allowed flag, reason name, manual choice
name, class count, sizes, and the matched never-offload
class name when rule 1 fires; names and numbers only). The
Beacon pulse event name is placement_decided
(TELEMETRY_EVENT_DECIDED, https://pulse.itak.live/pulse);
the caller emits it beside the diag line carrying the event
name, verdict and reason names, class names, and sizes
only. No payload, chat content, file content, or secret can
ride either channel, because the gate never receives one.
Linting from birth: clippy clean under the workspace gate.

## Honest gaps

- Inert until consulted: no caller wires the gate yet. The
  handoff rule (0.36.118) is the first consumer and lands
  ahead of this release in numeric order; until its
  pre-gate adopts the seam, this module changes no existing
  behavior, by design.
- No shell surface: the placement settings are core named
  settings in the house pattern, read through the settings
  store like the server_provider settings in 0.36.117 (which
  also shipped no Java). A Settings screen group for
  placement is a later surface job, not this step.
- The class taxonomy is caller-supplied names matched
  against never_offload_classes (default: "private", the
  Phase 1 shipped default, unchanged here). Which classes a
  request carries is the handoff caller's bookkeeping; this
  gate judges the names it is handed and no others.
- The manual per-job choice is a value the caller supplies
  (ManualChoice, with from_word parsing where a stored word
  exists); which run shapes ask the user by hand is the
  handoff and return-path lanes' surface, not this gate's.
- PARITY-LEDGER: checked; it carries NO Phase 14 row. No
  ledger row flips in this release.
- Proof remainder, stated exactly: the live round trip
  against ubuntu-server on the real tailnet is the Phase 14
  phase gate, owed at the final Phase 14 landing (plan
  steps 5 and 6), not this release's park. No emulator
  proof was run for this release: the module is core-only
  and inert, and its proof is its unit tests plus the full
  gate set.
