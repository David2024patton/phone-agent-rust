# DRIFT 0.36.119: Phase 14 step 3, the return path

## What shipped

- New crate core/30-server-return (pa-server-return), one
  job per file:
  - package.rs: the return package, a named, versioned
    structure (PACKAGE_VERSION 1), the companion to step
    2's handoff context package. Fields: run id,
    originating thread id, placement marker ("server"),
    producing model name, reply text, tool outcomes
    (name, ok, short detail), artifact references (name,
    size, SHA-256, inline bytes only as base64 under the
    named cap), finish time. Fixture tests prove the
    round trip field for field, against both a built
    package and a literal wire fixture.
  - verify.rs: acceptance rules, every limit read from
    the server_return_* named settings through
    ReturnConfig. Refusals are whole and named: disabled,
    unknown version, package too big, reply too long,
    too many artifacts, inline artifact too big, size
    mismatch, encoding bad, hash mismatch, missing ids,
    wrong placement. Nothing is truncated into a partial
    append.
  - settle.rs: settlement against a ReturnSink trait.
    The verified turn lands in the ORIGINATING thread
    only; a missing thread settles as ThreadMissing
    (recorded, appended nowhere, no crash); settlement
    is idempotent per run (a re-delivered package for an
    already appended run returns AlreadyAppended and
    appends nothing, proven by test at crate level and
    again through the real thread store); a failed or
    partial return settles with a plain words failure
    note through the same sink (never a bare marker,
    never a hang), and a failure note never counts as a
    settled return, so a later whole package for the
    same run still lands.
- core/01-config: six named settings, all defaulted and
  tested: server_return_enabled (on),
  server_return_max_package_bytes (8,388,608),
  server_return_max_inline_artifact_bytes (1,048,576),
  server_return_max_artifacts (64),
  server_return_max_reply_chars (200,000),
  server_return_show_placement (on).
- app-core return_jni.rs: nativeServerReturnSettleJson
  and a ReturnSink over crate::threads (the same store
  load and save doors local turns use; one store, one
  writer shape). The appended message is an assistant
  message carrying model (the producing brain's name),
  placement (while the setting shows it), returnRunId,
  and returnFailed on a failure note; the store round
  trips those fields untouched like every other field.
  Core.java declares the native beside the brief wires.
  No other Java changes.
- Placement marking choice, recorded per the brief: the
  user visible thread mark is the producing model name
  on the message (always carried, the tree's
  truthfulness pattern from the 0.36.61 stamp work) plus
  the placement field while server_return_show_placement
  is on. Diagnostics and the Beacon event
  (server_return_settled) carry the placement marker
  unconditionally, with counts, sizes, and reason names
  only, never content.
- Inert without a handoff: nothing calls settlement
  unless a return package arrives. With steps 1 and 2
  absent or unused, no package ever arrives and no
  existing behavior changes. The module has no other
  caller surface.

## Seam dependencies (verify at the pre-gate)

- 0.36.117 (step 1, server provider shape): this branch
  is STACKED on release/0.36.117 head a52b7be. It uses
  that lane's server_provider_* settings block as the
  naming neighbor and its preset id "my-server" as the
  door the returns conceptually arrive from. No code in
  this release calls into server_provider.rs; the seam
  is settings and naming only, and it holds as long as
  0.36.117 lands in its parked shape.
- 0.36.118 (step 2, the handoff rule and its context
  package): still building when this lane started, but
  its build commit 9ea341a (core/29-handoff) landed on
  release/0.36.118 while this lane ran, and this lane
  read its context.rs before parking. SEAM VERIFIED:
  its ContextPackage carries thread_id and run_id, the
  exact join keys this release's ReturnPackage uses,
  with the same names and meanings, and its placement
  vocabulary is the server placement this return stamps.
  Remaining pre-gate obligation: recheck the keys once
  more against 0.36.118's final parked head, since that
  lane was still in flight; if its shape moved, align
  this crate's field names to its shape in the pre-gate,
  not after landing.
- The shell caller: nativeServerReturnSettleJson has no
  Java caller yet, by design. The transport that will
  feed it (the step 2 handoff's return leg, and the
  0.36.121 connection release's websocket line) does not
  exist in this tree. Wiring a caller before the
  transport exists would be a placeholder surface, so
  the export waits for its real caller.

## Honest gaps and proof remainders

- No live round trip: no package has crossed a real
  wire in this release. The proof is crate tests
  (package round trip, verification refusals,
  settlement outcomes, idempotency) and the app-core
  store test (append once through the real thread
  store, second settle recognized). The live round trip
  against ubuntu-server on the real tailnet is the
  Phase 14 phase gate, owed at the final Phase 14
  landing, not at this park. That gate also owes step 5
  (approve a step from the phone mid run) and step 6
  (server asleep or tailnet down falls back or waits
  with a plain message) from the plan.
- Emulator proof: not run for this release. The module
  has no user visible surface of its own in this tree
  (the appended message renders through the existing
  thread rendering, unchanged), and its only door is a
  native export with no shell caller yet, so an emulator
  drive would exercise the store test's path and nothing
  more. The finisher may drive nativeServerReturnSettleJson
  from a test harness on the rebased build if wanted;
  the store level proof stands either way.
- Artifact bytes are verified and counted but not yet
  written to a phone side artifact store: no such store
  exists in the tree today, and inventing one inside
  the return release would outgrow the step. The
  package carries the bytes; where they land on the
  phone is the transport caller's job when it arrives,
  and reference-only artifacts (over the inline cap)
  are named in the package for that same caller to
  fetch or report missing.
- Tool outcomes ride the package and are counted in
  diagnostics, but no tool card rendering consumes them
  yet, for the same reason: the rendering belongs with
  the caller that brings packages in.
- Partial return detection (a connection dropping mid
  return) is the transport's signal; this release
  provides settle_partial for that signal and proves
  its settlement, but no transport exists yet to raise
  it.
- docs/PARITY-LEDGER.md carries no Phase 14 row (checked
  this cycle). No ledger row flips in this release.
- VERSION carries placeholder code 162; the real code
  is assigned at landing (this release lands at 163 in
  campaign order, behind 0.36.118).

## Gates

Green on the exact parked tree (build head eccc51d,
tree fd1612d), run on ubuntu-server in the RAID lane
area (build-0.36.119-tree, an archive of the committed
head; private target dir on the RAID; gate environment
values set explicitly per the proven fallback, sccache
shared cache, CARGO_BUILD_JOBS=3):

- cargo test --workspace: exit 0, 1,834 passed,
  0 failed, 123 suites.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --check: exit 0 (also green locally).
- Full tree javac: exit 0, 416 classes, canonical
  classpath (android.jar plus the four Shizuku jars)
  with the aapt2 generated R.java, log read directly.

Local gate attempt note, for the record: the first
local full run on this VM died on the box's disk quota
(the home volume carries every lane's target dirs) in
the doc-test step after 93 suites, and the app-core lib
suite showed 30 temp-dir failures while /tmp (a 512M
tmpfs) sat at 100 percent; with TMPDIR redirected the
same suite passed 73 of 73 locally, and the server run
above is the gate of record.

## PRE-GATE (2026-12-27)

- Rebased onto main b3faa25 (0.36.68) with
  `git rebase --onto origin/main a52b7be`: only this
  release's own three commits replayed. The rebased tree
  does NOT contain 0.36.117's server_provider code or
  settings, nor 0.36.118's core/29-handoff; the finisher
  restacks this release on top of them at landing, in
  campaign order, at versionCode 163.
- Seam recheck against 0.36.118's FINAL parked head
  9ea341a0fb1a1e97296b2f0928b9df19612933fd: PASS.
  ContextPackage in core/29-handoff/src/context.rs
  carries thread_id and run_id, the exact ReturnPackage
  join keys, same names and meanings. No alignment
  change was needed.
- 0.36.117 pulse wiring verdict: NAMED REMAINDER, not
  in this release's scope. At 0.36.117's final head
  7e206fd, the Beacon event server_provider_shaped
  (TELEMETRY_EVENT_SHAPED) is defined with its count but
  its pulse emission is not wired into the presets
  render (app-core's render path has no pulse channel;
  the diag half is live). This release supplies the
  channel shape that pulse belongs with: the
  server_return_settled event on the settle receipt,
  placement marker unconditional in diagnostics. The
  actual emission wiring of server_provider_shaped at
  the presets render stays a named remainder for the
  0.36.117 finisher; it is also recorded in the
  0.36.119 landing note for the coordinator to carry.
- Gates rerun on the rebased tree (ubuntu-server, RAID
  lane area, private target dir target-0.36.119-pregate,
  gate values set explicitly per the proven fallback):
  cargo metadata --locked exit 0; cargo test --workspace
  exit 0, 1,936 passed, 0 failed, 131 suites (counts read
  directly from the test log, including the crate
  idempotency test and the app-core real-store test);
  clippy exit 0; fmt exit 0; full-tree javac exit 0,
  480 classes, canonical classpath with the Shizuku jars
  and the aapt2 generated R.java, log read directly.
- settings.rs duplicate check on the rebased tree: each
  server_return_* setting appears exactly once as a
  field, once as a default, and once in its defaults
  test. No server_provider_* settings were carried.
- CHANGELOG: the 0.36.119 entry sits on top of main's
  0.36.68 entry, no duplicates. VERSION 0.36.119, code
  162 placeholder (lands at 163). Ledger diff against
  main: none, as recorded at park.
- READY-TO-LAND. Hold until the predecessor publishes
  plus STATUS on main; the coordinator dispatches the
  finisher. No merge, no publish in this lane.
