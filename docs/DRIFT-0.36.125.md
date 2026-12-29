# DRIFT 0.36.125: the built-in run checks (Phase 16, deterministic layer)

## What this release is

The run summary's Verification line gets a back end. Until
now it showed a text string the model supplied on its finish
action, defaulting to "Checks not run", and nothing in the
app ran any check behind it. This release ports the Critic
Workbench's deterministic rule engine into the harness as a
new core crate, runs it on-device at zero model tokens over
the files a Code run changed, and makes its verdict the
run's real verification text. David ordered this build
directly (2026-12-28), taking it over from a stalled outside
attempt (Google Antigravity, out of credits mid-step-1):
no server, everything packed into the harness, the
workbench mined for parts. The workbench's 5-critic panel,
its server API, and any network call are not wired in; the
panel stays David's private system, and the Phase 16
boundary in docs/HARNESS-PLAN.md holds.

Base: main at 9014df6 (merge of PR #121). Version 0.36.125,
versionCode 116.

## Per-part disposition

- core/37-run-checks (new crate, pa-run-checks): the engine
  port. types.rs, glob.rs, and all eight primitives
  (pattern, ast_taint, ci_workflow, html_dom, http_header,
  sequence_order, supply_chain, walker_diff) are ported
  whole from critic-workbench/engine (branch
  import/critic-workbench-2026-12-28), with the WASM shell,
  the C ABI shell, cshim, and build.rs stripped. The eval
  core stays a pure function: no network, no filesystem, no
  environment access anywhere in the crate (swept). One
  clippy fix was applied to the ported supply_chain.rs
  (a manual Option::map rewritten as .map); no other ported
  logic changed. config.rs names the limits (engine spec
  defaults plus app caps of 256 files per run, 1 MiB read
  per file, 200 findings in the record). check.rs is the
  app-facing API: severity ranks low 1, medium 2, high 3,
  critical 4; a failed run is any finding at or above the
  caller's threshold; the verification line shapes are
  pinned by tests.
- Packs (core/37-run-checks/packs/*.json, loaded with
  include_str!, the repo's bundled data pattern): nine
  packs, 60 rules. The 25 usable workbench seed rules were
  converted field-for-field into hygiene (12), ci (4),
  web (5), and headers (4) packs; the mapping table is in
  packs/PACKS.md. The walk seed rule is excluded: its
  walker_diff primitive needs dual-viewport captures a
  phone run never has. Five language packs (rust 6, go 6,
  python 8, javascript 7, typescript 8) are new pattern
  rules written for this build in the rulebook's spirit;
  PACKS.md also records the patterns that were wanted but
  are not honestly expressible as regexes (a Go empty error
  block, Python print as a debug leftover, and two more).
  The 328-item rulebook itself is panel prose and was not
  converted; its deterministic subset is what the engine
  seeds already encode.
- Settings (core/01-config): checks_enabled (true),
  checks_auto_run (true), checks_fail_severity ("high"),
  checks_disabled_packs (["headers"]). Pack enablement has
  one source of truth, the disabled list: a pack runs when
  it is not listed. Headers' off-by-default rides the
  setting's default value. (Deviation from the first
  design note: packs::enabled_pack_ids as first ported
  filtered on factory defaults and could never enable a
  default-off pack; the filter was dropped and the tests
  updated to the one-list semantics.)
- Wiring (core/07-agent-loop, app-core agent driver): the
  session collects the run's changed files (executed Write,
  Edit, MultiEdit, FileRestore, and MakePdf calls; paths
  from their arguments, de-duplicated in first-seen order)
  and emits them as "changed_files" on the finished action.
  ApplyPatch names no single path and NoteWrite writes the
  notes store, so neither is collected. The app-core driver
  stamps the finished action inside next_action, the funnel
  the record is built from, before the checkpoint persists:
  it reads the changed files from the workspace root the
  run's registry used (retained per agent handle from
  begin), runs the enabled packs, replaces "verification"
  with the report's line, and adds the report as "checks".
  Read failures and root escapes become a RUN-CHECKS-READ
  refusal in the report, never a silent skip. With the
  switches off or no changed files, the finished action
  passes through byte-identical to before.
- JNI (app-core/src/checks_jni.rs, natives in Core.java):
  the eight exports the Checks screen uses, modeled on the
  output rules wire: settings reads, persisting setters
  that fail closed with a diag line, the fail severity
  setter refusing values outside low/medium/high/critical,
  and the pack list with per-pack enabled state.
- Checks screen (app-android ChecksActivity, portrait,
  registered in the manifest): opened from the expanded
  run summary's verification text when the record carries
  a checks object ("See findings"). It lists the run's
  findings (severity, rule title, file and line, message,
  evidence quote), shows refusals in a plain popup box,
  and carries the check settings: master switch, auto-run
  switch, fail severity cycler, and one toggle per pack.
  Without a checks object the verification row behaves
  exactly as before.

## What is deliberately not in this release

- Phase 16's model pass (layer 2) and the
  claims-against-the-ledger checks (layer 1 as specced in
  the plan) are not built. The plan's Phase 16 section
  carries a status note saying exactly that.
- No APK is built or published by this release's landing
  job; that is a separate job. First APK build after this
  merge must confirm the NDK C build of the five tree-sitter
  grammars inside libphoneagent (the host gates compile
  them with the system C compiler; the Android build uses
  the NDK toolchain).
- The headers pack evaluates to nothing on-device today:
  its rules read an HTTP capture a phone snapshot never
  carries. It ships for parity with the engine and is off
  by default.

## Proof

- pa-run-checks: 21 tests (severity ladder and threshold
  edges, the three verification line shapes pinned, all
  nine packs parse and match their metadata, the 26 seed
  rules round-trip, the seed exposed-key rule fires through
  check_files end to end).
- pa-config: 111 tests, including the checks defaults and
  the store roundtrip.
- pa-agent-loop: 288 lib tests, including changed_files
  collection (written twice plus edited, each path once)
  and the empty case.
- pa-android-core: 121 tests, including a full drive: a
  session against a temp workspace whose model stub writes
  a file carrying the exposed-key fixture finishes with
  "Checks failed" verification and the finding on the
  record; the switches-off drive passes the action through
  byte-identical; read refusals are proven for a missing
  file and a root-escaping path.
- Java: javac over the full app sources, 585 classes,
  clean (the screen lane's run; the full gate re-runs it).
- Full workspace gates (cargo test --workspace, clippy,
  fmt) run on ubuntu-server for the landing; results are
  recorded in docs/campaign/0.36.125-landing-state.md.
