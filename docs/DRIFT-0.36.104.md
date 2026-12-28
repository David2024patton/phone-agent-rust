# DRIFT 0.36.104: per-workspace tool gating (U13)

## What shipped

Parity item U13: whether the original gates tools per
workspace beyond the config and MCP trust mechanisms.
It does, and now ours does too, on the substrate NG33
left for this lane.

The original (study clone, androidharness):
ChatWorkspaceSelection carries per-chat grants of
(projectId, canEdit); WorkspaceToolRouting.available
and route share one check; a read only binding refuses
write calls; while any selected workspace is read only,
commands and integrations are unavailable and the file
tools stay.

Ours, this release:

- New module core/29-workspace-config/src/gating.rs in
  the NG33 crate: ToolGate parses the tools object out
  of the trusted report extra map. Shape: allow (family
  id array), deny (family id array, deny wins), and
  can_edit (bool, canEdit alias spelling also honored).
  An absent or non-object tools value means no gate.
  Unknown family ids are counted and never widen.
  Entries past the named cap are dropped and counted.
- Availability: allowed_families intersects the allow
  list, removes the deny list, and when can_edit is
  false keeps only the file family (workspace): the
  named edit families (actions, settings_tools) and
  every other non-file family go, mirroring the
  original's read only availability rule.
- Route enforcement: route_decision refuses a family
  outside the gate as unavailable, refuses a non-file
  call while can_edit is false with the commands
  message, and refuses a write file call while
  can_edit is false with the read only message. Read
  only file calls pass to their normal checks.
- Wiring, two enforcement points sharing the gate:
  agent_jni applies the gate to the begin value after
  the Pal restriction (U1), scrubbing flags, charge
  entries, and family-only keys through the same
  scrub_families_not_allowed pass the Pal restriction
  uses, so the two restrictions intersect and neither
  restores the other; and WorkspaceRegistry route
  checks every workspace tool call against the gate
  before its runner, so a call that arrives anyway is
  refused with proof "refused".
- The gate resolves from the single workspace root the
  NG33 surface reads today (the app files workspace
  folder), through pa_workspace_config::resolve, so
  only a trusted document gates: an untrusted, changed,
  or refused document exposes no extra map and gates
  nothing, exactly as it layers nothing.
- Named settings in core/01-config: the master switch
  workspace_gating_enabled, the tools, allow, deny, and
  can edit key names (plus the canEdit alias), the edit
  family list, the file family id, the list cap (64),
  and the three refusal messages. Nothing in the new
  module is hard coded.
- Debugging, linting, telemetry from birth: diag lines
  and the workspace_gating_applied and
  workspace_gating_refused events carry event names,
  family ids, and counts only, never document values
  or call arguments, through the existing Beacon road
  (pulse.itak.live/pulse). The Workspace config screen
  shows the gate state for a trusted document: can
  edit, and how many families the gate allows.
- Tests: nine new gating tests in the crate (no gate,
  non-object, allow and deny, unknown ids, read only
  availability and both route refusals, the camelCase
  spelling, the list cap, the master switch) and four
  new begin scrub tests in app-core (deny removal with
  its credential key, read only keeping only the
  workspace family, Pal and gate intersection, inactive
  gate removing nothing).

## The floor stays a floor

The approvals ladder and the BLOCKED floor of 23
packages in core/12-approvals are untouched by this
release. The gate only removes families from a begin
and only adds refusals at route time; it has no code
path that installs a family, lifts a rung, or unblocks
a package.

## Honest gaps

- One workspace only, inherited from NG33: the gate
  reads the one workspace root the config surface
  reads. The original binds grants per chat across
  several selected workspaces, with a workspace_id on
  each call and per-binding roots. Ours has no
  per-chat workspace selection surface yet, so there
  is one gate for the one workspace, and no
  workspace_id argument on tool schemas.
- Join with KG2 (parked in 0.36.64, not in this base):
  thread records there carry projectId and folderId.
  When KG2 lands, the finisher should make a thread's
  projectId select which workspace root resolve()
  reads for that run's gate, instead of the single
  root; the gate type and both enforcement points
  take the gate as a value, so that join is wiring at
  current_workspace_gate, not a redesign.
- Independent tools: the original exempts a named set
  of workspace independent tools (web, ask_user, and
  the like) from binding gating. Ours gates at family
  granularity; the chat_tools family carries both
  independent style tools and gated ones, so a deny of
  chat_tools removes the whole family. Per-tool
  exemption inside a family is a later refinement.
- The plain-chat (non-agent) loop does not install
  tool families through the begin path, so the gate
  reaches it only through the workspace registry when
  an agent run installs that family. The original
  applies its routing to nested tasks as well; ours
  applies it to main runs and to any call that reaches
  the workspace registry.
- MCP trust gating is not part of this release: ours
  has no MCP client surface yet (KG21), so there is
  nothing for a workspace gate to narrow there.

## Gates

Server tree of record:
- cargo test --workspace: exit 0, 1,733 passed,
  0 failed, 114 suites.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- Full-tree javac: exit 0, 396 classes, 8 warnings
  (the pre-existing bootstrap and androidx annotation
  kinds), log read directly at
  gates-0.36.104/javac.log on the server.
Tree: /mnt/alphaflux-data/lulu/build-0.36.104-tree
(tracked files of the build commit), private target
target-0.36.104-gates, CARGO_BUILD_JOBS=2, summary at
gates-0.36.104/summary.txt ending ALLDONE.

## Proof

PHONE-PROOF (see the landing note): the proof steps
for David's phone test are written out in full in
scratch/0.36.104-landing-state.md. The unit and
begin-level gates above prove the gate logic; the
on-screen gate line on the Workspace config screen
and a live gated run settle only on a real install.
