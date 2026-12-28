# DRIFT 0.36.124: front-door docs fix (README, TODO, DECISIONS)

## What this release is

Docs only. No code file changes. An outside read of main
(Antigravity's corrected report, checked against the tree)
found the top-level README.md, TODO.md, and DECISIONS.md still
describing the Phase 0 scaffold instead of the shipped app.
This release rewrites those three files to describe Alpha83
as it actually is on the base tree, and nothing else.

Base: origin/main at 9f0d65c45c9623e5f5c2650b1d9dbc11846b5387
(STATUS: 0.36.69 shipped, versionCode 113). The version named
in the rewritten README, 0.36.69 with versionCode 113, is read
from app-android/VERSION on that base.

## Per-file disposition

- README.md: rewritten. It now names Alpha83, describes the
  app as a mobile first coding and life assistant with Pros
  and Crews, gives the real architecture (Rust core under
  core/, hand rolled llama.cpp FFI in core/04-inference, the
  Java shell under app-android/, the app-core JNI bridge), a
  module map generated from the actual core/ listing on the
  base (42 folders, one line each), the feed and update path
  (https://pulse.itak.live/feed/, version.json plus the APK,
  the in-app updater and its UpdateState state machine), the
  repo organization, and the manual no-Gradle build shape
  (app-android/build.sh, app-android/release.sh).
- TODO.md: rewritten as a pointer, not deleted. Every Phase 0
  and Phase 1 item in it has shipped, so the checklists are
  retired. It points to docs/HARNESS-PLAN.md (the plan) and
  docs/PARITY-LEDGER.md (the parity record, where open work
  lives by item number). One still-open item is carried over
  by name so it is not lost: the local API (old Phase 15)
  still waits for the owner's go; its home is the placeholder
  crate core/17-local-api and its step is in
  docs/HARNESS-PLAN.md.
- DECISIONS.md: rewritten as a pointer, not deleted. It
  points to where decisions live now (docs/HARNESS-PLAN.md,
  docs/PARITY-LEDGER.md, docs/campaign/ decision notes, and
  the DRIFT files) and preserves the substance of all five
  2026-12-15 decisions still in force, in plain words,
  because that short form is recorded nowhere else: Rust core
  with a thin Android shell (Java, as shipped); llama.cpp
  does the math through the hand rolled FFI; mainline
  llama.cpp pinned at 4530d1c, not the desktop fork; local
  brain by default, cloud optional; the ClosePaw and
  PocketPal design sources.

## Fourth front-door file, named and not edited

PLAN.md still contains scaffold-era claims (it names a
bindings crate for llama.cpp and a shell in a language the
shipped app does not use, in its sections 265, 286 to 289,
330, and 453). PLAN.md is the historical design study behind
docs/HARNESS-PLAN.md, and it sits outside this release's
three-file scope, so it is named here and left untouched for
the coordinator to scope separately.

## Verification (run on the final tree of this branch)

- Alpha83 in README.md: present, 5 occurrences.
- Module map check, programmatic: 42 folders under core/ on
  the base, 42 entries in the README map, sorted lists equal,
  zero missing.
- Version match: app-android/VERSION on the base reads
  VERSION_NAME=0.36.69, VERSION_CODE=113; the README names
  both.
- Java shell check: 206 Java files under app-android/, zero
  files in any other app language there.
- Sweeps over README.md, TODO.md, and DECISIONS.md, all zero:
  the scaffold bindings crate name (0 in each file), the
  scaffold shell language name (0 in each file), the em dash
  character (0 in each file), and the Phase 0 scaffold claim
  phrase (0 in each file).
- Markdown sanity: all three files read top to bottom by the
  lane after writing.
- Scope gate: git diff --stat against the base touches only
  README.md, TODO.md, DECISIONS.md, and this DRIFT file. No
  CHANGELOG entry: this release changes no app code and, per
  the landing proposal in the lane's landing state file,
  consumes no versionCode and publishes no APK, so there is
  no app change for the changelog to record. If the
  coordinator rules otherwise, the finisher converts it.

## Landing note

This release lands in campaign order behind the current
queue. Proposed landing: a merge plus STATUS records only,
consuming no versionCode and publishing no APK, because the
app it describes does not change.
