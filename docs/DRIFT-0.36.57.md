# DRIFT 0.36.57: the Pro creation skill (Phase 22 addenda two and three)

## What shipped

- New module core/29-pro-creation (pa-pro-creation), tiny
  one-job files: basis.rs (the research basis and the
  unresearched marking), proposal.rs (one proposal and its
  JSON shape), create.rs (the gates and the settle rule),
  skill.rs (the skill text, compiled in from the library
  playbook file so the two can never drift).
- The skill itself: core/13-skills/playbooks/pro-creation/
  SKILL.md, registered in the builtins table (the library
  now ships twelve built-ins; the two count tests moved
  from eleven to twelve). Its procedure is research,
  distill, draft, in that order, with the caps, the
  Examples forcing rule, and the guardrails written out.
- The write road: creation gates in order are the forced
  Examples check (the plain refusal: "Examples are
  required. A Pro made by the creation skill must show
  worked examples of good work in its specialty, and this
  proposal has none. Nothing was written."), the settings
  caps from core/01-config, and Pal::validate in
  core/15-pals. The write appends one new record through
  pa_pals::save; a proposal whose id is already taken is
  refused by validation, so creation never overwrites.
  Nothing here touches a crew record, the approvals
  ladder, or the BLOCKED floor; the new Pro carries the
  strictness its proposal carried as a plain record field.
- Settings in core/01-config: pro_creation_mode ("ask"
  default; any unknown value reads as ask), pro_creation_
  basis_max_chars (2000), and the creation caps mirroring
  the editor caps (name 60, description 240, persona
  2,000, instructions 8,000, examples 16,000, thinking
  habits 2,000, starters 4 at 200). Defaults are pinned by
  a new config test.
- The pro_create tool in the skills family (app-core
  skills_jni): world-acting class, so it rides the
  approvals ladder like skill_manage. The creating Pro is
  the active Pro; its capabilities decide the researched
  marking. A run's proposal is always Pro-initiated: the
  tool never takes a david_word flag from arguments.
- Shell: ProCreation.java (the native face and the outcome
  shape), ProCreationActivity.java (the proposal form:
  draft fields, research findings, wanted crew, the Web
  capability mark, the David's word mark, a strictness
  cycler, and the propose button), a "Propose a new Pro"
  button on the Pros list, and the manifest entry. In ask
  mode a held proposal shows its basis and strictness in a
  dialog, then opens in the Pro editor prefilled through
  the existing openDraft road; saving creates the Pro and
  backing out drops the proposal. Refusals show in a plain
  popup with the core's wording.
- Telemetry and diagnostics: the creation module returns
  plain words notes with event names (pro_creation.held,
  pro_creation.created, pro_creation.refused,
  pro_creation.unresearched); the JNI wire logs them
  through the app diag channel, whose tail rides the
  Beacon pulse. Notes carry event names and Pro names
  only, never the draft's long text.

## Gates

Run on ubuntu-server in the byte-identical build tree
(build-0.36.57-tree, md5-checked against the worktree for
the new files), because this VM was saturated by the
parallel campaign:

- cargo test --workspace: exit 0, 1,500 passed, 0 failed,
  102 suites (log test-0.36.57c.log on the server). The
  new crate carries 13 tests: basis marking (web with
  findings, no web, web without findings, note cap),
  proposal round trip, settle rules for both modes plus
  David's word plus an unknown mode value, empty Examples
  refused with nothing written, over-cap refused with
  nothing written, ask holding a prefilled draft, auto
  creating through the store at the proposal strictness,
  and creation never overwriting an existing Pro.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --check: exit 0 (local and server).
- Full-tree javac (local, log read directly at
  scratch/javac-0.36.57.log): exit 0, 370 classes,
  8 warnings, all the pre-existing kinds. The first local
  attempt failed on a pre-existing unmappable character in
  AgentDriver.java under a US-ASCII locale; the pass above
  ran with UTF-8 encoding, and the server release build's
  own javac also passed.
- Server release build (build-0.36.57.sh, the
  build-0.36.27-merged.sh pattern, target dir moved to the
  RAID because the server root disk sat at 99 percent):
  APK 140,167,427 bytes (cap 146,800,640), sha256
  b6f702a6f36322729410f4c6cea6babc35d2993666ba9e5470b9a746abc51964,
  aapt2 badging versionCode 101 /
  versionName 0.36.57, signer SHA-256 175b1863...
  unchanged, all 8 native libraries present, readelf
  sweep clean (NEEDED: siblings plus libm, libdl, libc
  only, on every library).

## Proof

Emulator harness57 (own AVD clone on ubuntu-server, port
5720, Android 14 / API 34), APK installed fresh and
dumpsys verified versionCode 101 before the drives.
Captures in app-captures/captures/57-*.png:

- 57-03: the Pros list showing the new "Propose a new
  Pro" button.
- 57-05: a Pro proposes the Rust Reviewer specialist;
  the held dialog shows "Research basis: Researched:
  Good Rust reviewers check ownership first, distrust
  unwrap, and show a compiling fix." and "Strictness:
  Confirm risky actions".
- 57-06: the proposal opened in the Pro editor
  prefilled: name, description, instructions, and
  Examples all carried in, with the live counts.
- 57-07: after Save Pro in the editor, the Pros list
  shows "Yours: 1 of 24" and the Rust Reviewer card at
  "Strictness: Confirm risky actions", the proposal's
  own rung (1).
- 57-08: a second proposal with an empty Examples
  section refused in a plain popup: "Examples are
  required. A Pro made by the creation skill must show
  worked examples of good work in its specialty, and
  this proposal has none. Nothing was written."
- 57-09: a proposal from a creator with the Web
  capability unchecked held with the basis "Unresearched:
  the creating Pro has no Web capability, so the creation
  skill could not research this specialty. This draft is
  built from the creator's own knowledge, nothing more."
  The proposal was discarded after the capture.

## Honest gaps

- The auto mode settle and David's word door are proven
  by core tests, not by an emulator drive: the shell form
  always runs under the loaded setting, which defaults to
  ask, and no settings surface in the app flips
  pro_creation_mode yet. Flipping it in the settings file
  and driving auto mode is a follow-up drive.
- The pro_create tool's run-time drive (a model in a live
  run calling it against a stub door) was not driven;
  the tool is wired into the skills family's schemas,
  class table, and dispatch, and its executor is the same
  propose_json road the shell form drove end to end.
- The wanted-crew field is recorded on the proposal JSON
  only, exactly as specced; nothing displays it after a
  creation, and seating follows the pull-in road, which
  is a separate release.
- The local cargo test on this VM never finished under
  the campaign load; the workspace gates above ran on the
  server in the identical tree, the pattern earlier lanes
  used. Javac and fmt ran locally as well.
- David's first skill-made Pro on his own phone is the
  closing proof and is his to give.

## Ledger

This release closes no parity ledger item.
docs/PARITY-LEDGER.md is untouched.
