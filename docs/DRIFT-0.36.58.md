# DRIFT 0.36.58: the name scrub (Alpha83 everywhere it shows)

## What was ordered

A priority insert from David, 2026-12-26: he is about
to send Chris Robinson an APK, and the old name
"AndroidHarness" must not appear anywhere in it. This
release is the scrub only. It closes no parity ledger
item; PARITY-LEDGER.md is untouched and its count is
unchanged.

## What changed

- User agent: HarnessStore.USER_AGENT (shell) and
  USER_AGENT in core/16-cloud-brain harness_pool.rs
  both read "Alpha83" now (they read "AndroidHarness"
  before).
- Anonymous referer: the old value named a third-party
  project page (github.com/Sanuu7/AndroidHarness). It
  is now the named setting harness_anonymous_referer
  in core/01-config, default
  https://pulse.itak.live/feed/ (the project's own
  feed door). The core carries it on HarnessConfig as
  anonymous_referer; the old ANONYMOUS_REFERER bare
  constant is gone. The shell reads the same value
  through Core.nativeProviderConfigJson
  (ProviderPresets.CONFIG_HARNESS_ANONYMOUS_REFERER),
  with ProviderPresets.ANON_REFERER_FALLBACK holding
  the same feed door address for a failed config read.
- Anonymous title: ANON_TITLE in RemoteProvider.java
  and ANONYMOUS_TITLE in harness_pool.rs both read
  "Alpha83" now (they read "Harness" before).
- Visible provider name: the NG9 built-in preset name
  in core/16-cloud-brain presets.rs and
  ProviderCatalog.HARNESS_NAME in the shell both read
  "Alpha83" now. Plumbing ids and stored keys are
  unchanged: the preset id stays "harness", the stored
  key literal stays "harness-keyless", and every
  harness_* setting name stays as it was.
- Stored-value migration: the preset name does flow
  into stored provider records (ProviderForm builds a
  record from the preset and ProviderStore persists
  its name), so existing installs can carry the old
  name on disk. ProviderStore.list now renames, on
  load, any record whose preset id is the built-in
  one and whose name is exactly the old default
  ("Harness") to the current catalog name, and writes
  the rename back. This is the same shape as the
  0.36.8 feed URL migration in core/01-config store.rs
  (old default replaced on load, any other value left
  alone): a name the user picked themselves is never
  touched.
- Live code comments that named the original project
  now say "the original design" instead, with no name:
  core/01-config settings.rs (the compaction comment),
  core/28-reasoning-cel config.rs and lib.rs doc
  comments, and the core/04-inference shim README and
  pa_chat_templates.h header, which the sweep found
  in live code.

## The referer revert note

Plainly: if the free Harness pool ever stops
answering, this referer change is the first suspect.
The free doors may have been attributing (or quietly
allowing) anonymous traffic by the old referer. The
value is one named setting, harness_anonymous_referer
in core/01-config settings, and reverting it is a one
line change to that default. The user agent and title
changes ride the same wire, so check the referer
first, then those.

## The historical docs split

Historical records are NOT rewritten: docs/DRIFT-*,
docs/PARITY-LEDGER.md, the study docs, and the root
ENDGOAL.md, PLAN.md, and STATUS.md keep the old name
where they recorded it. They are the project's own
history and they do not ship in the APK. The scrub
covers everything that ships or shows: app-android
and core carry zero hits for "AndroidHarness" and
zero hits for "Sanuu7" after this release.

## Version numbering

VERSION_NAME 0.36.58, VERSION_CODE 79 on this branch.
This release lands immediately after 0.36.34 (code
78); the coordinator confirms the code at the landing
turn.

## Gates and proof

Filled in at park time in the landing note and the PR
receipts comment: cargo test --workspace, clippy, fmt,
javac, the server release build (all 8 native
libraries, signer unchanged, readelf clean), the APK
strings sweep (zero hits for both strings, commands
and output quoted verbatim), and the emulator proof
on harness58 showing the built-in provider as Alpha83.
