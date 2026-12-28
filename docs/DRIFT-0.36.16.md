# DRIFT 0.36.16: the onboarding marks (NG38, NG39)

Branch release/0.36.16 off phase1-chat-apk at f575def
(the 0.36.12 squash merge), built in parallel under
David's 2026-12-23 parallel-branches order and merged
last, in numeric order, after 0.36.13, 0.36.14, and
0.36.15. Pull request #3. Java shell only; no Rust
changes. This release closes the two rows the
onboarding investigation in DRIFT-0.36.12 opened.

## The mechanism, verified against the tree

The investigation's claims were re-read in the code
before building, and all held at f575def. There was
no onboarding-complete flag anywhere.
HomeActivity.onCreate (lines 104 to 107) launched
onboarding whenever hasAnyModel() was false, and
hasAnyModel() (lines 132 to 140) inferred "set up"
from a model file whose length equals the current
bundled catalog entry's byte count, a partial file
over zero bytes, or a non-empty ProviderStore.
OnboardingActivity wrote nothing when it finished:
the closing step's Start chatting button (line 697)
called finish() bare, and backing out of the welcome
step reached finish() through onBackPressed.

## NG38: skipping onboarding is not remembered

Two named marks now live in UiSettings, the shell's
own settings store, beside its other named keys:

- onboarding_done (UiSettings.KEY_ONBOARDING_DONE):
  written by an OnboardingActivity.finish() override
  on every first-run exit, so completion, backing
  out, and any finish the flow grows later all write
  the same mark. Pick-only mode is a model picker
  sub-screen, not onboarding, and never writes it.
- The HomeActivity gate reads the mark first:
  onboarding launches only when the mark is absent,
  hasAnyModel() is false, and it has not already
  launched this process.

A genuinely new user has neither mark, nor a model,
nor a provider, and is still offered onboarding.

## NG39: the catalog byte-count comparison

hasAnyModel() still runs the length comparison, but
the first match is now remembered:

- model_seen (UiSettings.KEY_MODEL_SEEN): written the
  first time a model file, complete or partial,
  matches the catalog inside hasAnyModel(), and read
  first on every later call. A later release that
  changes a held model's catalog byte count makes
  the length comparison fail, and the mark keeps the
  user marked. ModelCatalog.isDownloaded, the check
  real model loading uses, is untouched; the mark
  feeds only the onboarding gate.

## Proof (emulator, captures 386 to 392)

The proof build is the branch tree built whole on
ubuntu-server (this VM OOM-kills the fat-LTO link):
APK 133,924,842 bytes against the 146,800,640 cap,
signer SHA-256 begins 175b1863, unchanged. Captures
in app-captures/captures/, each viewed.

- 386: fresh install, first launch. The Welcome step
  is offered, with the notification ask over it. The
  gate still fires for a new user.
- The skip walk: Don't allow on the ask, Get started,
  Skip for now on the model step, the "Don't want to
  connect a provider?" row on the provider step,
  Continue on the privacy step, Start chatting on
  the closing step (which honestly showed "No
  provider connected" and "Notifications off").
- 387: landed on the home surface. The persisted
  store then read, over adb as root:
  <boolean name="onboarding_done" value="true" />
  and no model_seen (no model was ever present).
- 388: force-stop and cold relaunch. Straight to the
  home surface, no Welcome. The frame is
  byte-identical to 387 (same md5).
- 389: pm clear, launch again. Welcome offered
  again, and the prefs held no onboarding_done. The
  gate fires for a genuinely new user after all.
- 390: pm clear, then a model file staged before
  launch: a sparse file at the Powerful tier's exact
  catalog size (files/model-q4_k_m.gguf,
  2,708,804,288 bytes; file name and count from
  core/02-model-store/src/catalog.rs). Cold launch
  landed on the home surface with the pill reading
  "Powerful", and the store then read
  <boolean name="model_seen" value="true" />
  with no onboarding_done: the gate passed on the
  model alone, and the match wrote the mark.
- 391: the NG39 case. The staged file's length was
  changed by one byte, to 2,708,804,289, so the
  length comparison against the catalog count now
  fails, the same failure a catalog byte-count
  change produces at the gate. Force-stop, cold
  relaunch: home surface, no Welcome, the pill
  honestly reading "No model" (the file no longer
  resolves as a catalog model), model_seen still
  true. The mark carried the gate by itself.
- 392: the control. pm clear, the same wrong-length
  file staged, no marks anywhere (no ui_settings
  file existed at all). Launch offered onboarding
  (the notification ask in front). Without the mark,
  the length check still bites; the fix did not
  weaken the check, it remembered its result.

## Honest notes

- The NG39 proof varies the file side of the
  comparison, not the catalog side: no doctored
  catalog build was made. The catalog is produced by
  the Rust core, and the comparison the gate runs,
  file length against the entry's byte count, is the
  same comparison whichever side moves. The staged
  file is sparse zeros; nothing in the proof loads
  it as a model, and the gate and the picker only
  ever stat it.
- One driving artifact, recorded so the next driver
  does not re-hit it: the notification permission
  dialog is the permission controller's own activity
  sitting in the app task. Force-stopping the app
  with the dialog open strands it in front, and the
  next am start delivers into the dead task (result
  code 3) instead of starting fresh. Dismiss the
  dialog (Back) before force-stopping. This cost one
  drive attempt in this release's proof; it is an
  emulator driving artifact, not an app defect.
- Observed and left out of scope, on purpose:
  MainActivity.enterLocalFromState launches the
  first-run flow when a chat opens with no local
  model and no restored remote selection. That is a
  chat-launch behavior (the chat needs a model
  source), not the cold-start gate NG38 and NG39
  name, and this release does not change it.
- The Settings "Setup guide" door opens the
  first-run flow directly, with no pick-only extra.
  Finishing a setup-guide revisit writes the done
  mark. That is correct: the door is a deliberate
  revisit by a user who has already passed the
  gate, and the gate itself never blocks the door.

## Gates on the branch tree

- cargo fmt --all -- --check: clean.
- cargo test --workspace: 1,182 passed, 0 failed.
- cargo clippy --workspace --all-targets: exit 0;
  the only warnings are the standing set (29 missing
  [lints] inherit manifest notes and the one
  pre-existing pa-pals style suggestion). No Rust
  changed in this release.
- readelf sweep of the proof APK: six libraries,
  every NEEDED entry a sibling library or an
  Android system library (libm, libdl, libc). No
  libomp, no libstdc++.
- Signer SHA-256 begins 175b1863, unchanged.
- No-secret grep and em-dash grep over the branch
  diff: clean.

## Records

CHANGELOG.md carries the 0.36.16 entry.
docs/PARITY-LEDGER.md closes NG38 and NG39; the
open count is recomputed against the combined
ledger at rebase, before merge.
