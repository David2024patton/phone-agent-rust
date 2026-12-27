# DRIFT 0.36.65: regenerate a reply, switchable answer versions, retry with another model (KG3)

## What was ordered

Parity ledger item KG3: "Regenerate a reply, with
switchable answer versions and retry-with-another-model"
(Record: MAPPING-LEDGER line 400). In the original, the
reply action row carries Regenerate; regenerating (or
retrying after an interruption) can run that one turn on
a different model from the picker, without changing the
chat's own model and with silent fallback disabled, so
the answer really comes from the picked model. Answers
replaced by a regenerate are kept as versions of that
turn, and a switcher under the answer (previous and next
around a version count) browses them and swaps the
picked one back into the thread, without replacing
later history.

The 0.36.61 law governs the stamps: every version stamps
the model that actually produced it. A version produced
by a different model shows its own stamp, truthfully.

## What shipped

- The version store (app-core `versions.rs` and
  `versions_jni.rs`): one record per version of one
  turn's answer, grouped by the asking message's
  timestamp. A record carries the answer text, the
  stamp captured when that version was produced, and
  its own timestamp; exactly one record per group is
  current (the one the thread holds). Archiving prunes
  the group to the named cap, oldest archived first,
  and never drops the current record. Deleting a thread
  deletes its versions. Seven store unit tests cover
  the round trip, per-version stamps, the current flag,
  the prune, and the rejections.
- Regenerate (ChatRunner.regenerateLatest): the current
  answer is archived first, under the stamp the screen
  captured for it when it was produced; only then does
  it leave the thread and the last question run again.
  When the archive fails, the answer stays and nothing
  runs: a regenerate never loses the answer it would
  replace. A trailing failure note is not an answer and
  is never archived; it takes the plain resend path, as
  before. Media turns regenerate through the media path
  with their stored attachments, Pal tool turns through
  the agent loop, exactly as a resend does.
- The switcher (ChatLog version row, AnswerVersions and
  AnswerVersionSwitch on the Java side): under the
  latest reply's meta row, the Regenerate and Retry
  with another model actions, and, when the turn holds
  two or more versions, previous and next buttons
  around the count label (the named count format). The
  pure switch math is pinned by a plain JVM test
  (AnswerVersionSwitchTest, 17 checks). Picking a
  version swaps its text and timestamp into the
  thread's latest reply, marks it current, and reopens
  the thread; the version that was showing stays stored
  as an archived version, so switching is lossless both
  ways. The restored latest reply renders its stamp
  from its own version record, so a version produced by
  another model keeps that model's stamp after a switch
  and after a restart.
- Retry with another model (MainActivity): the picker
  opens in its threadless form, so a pick writes no
  thread override and no recents entry. The picker
  sheet itself writes a remote pick into the global
  selection before reporting it; the retry flow
  snapshots the global selection when the picker opens
  and writes the snapshot back when the turn settles,
  so the lend leaves the global selection exactly as it
  found it (the proof caught the leak and the rollback;
  DA-2026-12-27-11). The picked entry loads, the
  regenerate runs pinned against routing (no silent
  fallback, so the answer really comes from the picked
  model), and when the turn settles the chat's own
  entry is restored and reloaded. When the picked model
  fails to load, the chat keeps its own model and its
  current answer, and the regenerate does not run.
- Stamps: a live settle records the reply as its turn's
  current version under the model line computed for
  that reply at production time (the served line after
  a routed switch, the loaded entry's line otherwise),
  before the cost suffix joins it. A regenerate
  archives under that captured stamp, never under
  whatever model is selected by then. This is the
  0.36.61 ServedStamp binding read at the same seam;
  when 0.36.61's per-message modelLine is present the
  two records agree, because both are captured from the
  producing turn.
- Settings (core/01-config): answer_versions_enabled
  (on; off removes the version row, stored versions are
  kept), answer_versions_max_per_turn (10, the current
  version included), answer_versions_regenerate_label,
  answer_versions_retry_model_label,
  answer_versions_count_format,
  answer_versions_previous_label,
  answer_versions_next_label. No value is hard coded in
  the feature modules.
- Telemetry: Beacon pulses carry event names only,
  never content: answer_version_current,
  answer_version_archived, answer_version_regenerated,
  answer_version_switched. Refusals and store failures
  log through the diag channel with their reasons.

## Deliberate differences from the original

- Versions exist for the latest turn only. The
  original archives a replaced answer only when it is
  the latest turn's (its archive checks the latest user
  message), and its switcher hangs under the latest
  answer; ours matches that scope exactly. Regenerating
  an older reply is not offered, the same as the
  original keeps no versions for older turns.
- Switching reopens the thread view instead of swapping
  the visible answer in place. The stored swap is the
  same; the reopen is how this shell re-renders a whole
  thread, and it guarantees the meta row, the stamp,
  and the switcher all render the version that is now
  current, from the store, with no stale view state.
- The original's switcher also opens a preview sheet in
  read-only contexts (saved answers, shared views).
  Ours has no such read-only thread surface, so the
  switcher lives only under the live latest reply.
- The original's retry picker is limited to favourites
  and recents. Ours opens the full model picker (which
  carries its own Favourites and Recent tabs), in its
  threadless form.

## Tests

- AnswerVersionSwitchTest (plain JVM seam test):
  17 checks, all pass. Position follows the current id,
  steps clamp at both ends, an unknown id has no
  position and no step, a single version never moves,
  and the label rides the named format with a plain
  fallback for a broken format.
- versions.rs store tests: 7 tests in the workspace
  suite (per-version stamps survive the round trip,
  saving a new current clears the old, set_current
  moves the flag, the archive prune drops the oldest
  archived and never the current, a zero cap keeps only
  the current, unsafe ids and missing fields are
  refused, delete_thread removes only that thread's
  records).
- Gates (server run on ubuntu-server against the
  hash-verified identical tree is the gate of record;
  the local VM's workspace test was OOM-killed at exit
  137 during compile, an infrastructure limit, and the
  first two server test attempts were killed mid
  compile by infrastructure SIGTERMs under load 300 to
  500 from the full campaign running at once):
  cargo test --workspace exit 0, 108 suites, 1,698
  passed and 0 failed, the 7 versions store tests
  among them; clippy --workspace --all-targets exit 0;
  cargo fmt --all -- --check exit 0; full-tree javac
  exit 0, 396 classes, log read directly. Locally, the
  two crates this release touches also ran green on
  this VM (pa-android-core 72 passed, pa-config 75
  passed), local clippy and fmt exit 0, and local javac
  on the final tree exit 0 (396 classes). The server
  gates javac ran on the tree before the three
  proof-driven Java fixes; each fix was then compiled
  by the local javac gate and by the server release
  build's own javac step on the final sources.

## Server release build

Built on ubuntu-server from the hash-verified tree
(/mnt/alphaflux-data/lulu/build-0.36.65-tree, logs
build-0.36.65*.out on the same volume); the final APK
came from the last rebuild after the proof fixes:

- phone-agent.apk, 142,145,872 bytes (cap 146,800,640),
  versionName 0.36.65, versionCode 108 (placeholder,
  final code assigned at landing).
- 8 native libraries under lib/arm64-v8a, every one
  readelf checked: ELF64, AArch64, clean.
- Signer unchanged: certificate SHA-256 digest
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d.

## Emulator proof

Own AVD clone harness65 on ubuntu-server (adb serial
emulator-5914), against the stub API door in scratch
(stub_03665.py, serving two models, "AlphaSi" and
"BetaTwo", through provider "API" on localhost:18265,
reached by adb reverse; every answer carries a running
counter, "Stub API answer N from <model>."). dumpsys
verified before captures: versionCode 108, versionName
0.36.65. One thread, six versions produced end to end:

- First answer on AlphaSi renders with the version row
  under it (Regenerate, Retry with another model) and
  the stamp "AlphaSi · API" (capture 65-16).
- Regenerate replaced the reply in place: the live
  column shows only the new answer, and the switcher
  reads "Version 3 of 3" after the second regenerate
  (capture 65-40). The first proof build stacked the
  new reply under the old one in the live column (the
  stored thread was already correct); the fix drops
  the old block from the column before the replacement
  streams (ChatLog.dropAfterLastUser).
- The switcher was then walked both ways: previous
  moved from version 4 of 4 to 3 of 4, rendering that
  version's own text, timestamp, and stamp (capture
  65-45); next restored version 4 of 4 (capture
  65-46). The first switcher build crashed on open of
  a versioned thread (a row view added twice,
  DA-2026-12-27-09) and then on the chevron tap itself
  (the version listener delegating to itself,
  DA-2026-12-27-10); both fixes are in this build and
  the walk above ran on it.
- Retry with another model, picking BetaTwo in the
  picker: the turn answered "Stub API answer 6 from
  BetaTwo.", stamped "BetaTwo · API", switcher at
  "Version 6 of 6", and the header pill back on
  "AlphaSi · API" (capture 65-52). The persisted
  provider store read active_model AlphaSi right after
  the settle (the rollback of DA-2026-12-27-11).
- Force stop and relaunch: the thread restores with
  the pill on AlphaSi and the current version still
  showing its own BetaTwo stamp (capture 65-53). The
  stored receipts agree: the thread record holds only
  the current answer (65-thread-final.json), the
  version store holds all six records with exactly one
  current and each version's own stamp
  (65-versions-final.jsonl), and the stub wire log
  shows the chat calls that produced them
  (65-stub-log.jsonl).

Two honest notes. First, the emulator ran under the
whole campaign's load (host load average in the
hundreds): cold starts repeatedly drew the system's
"isn't responding" dialog, which cleared after a
hands-off settle; nothing in the app blocked, its main
thread sat idle in its looper in a debuggerd snapshot
taken during one dialog. Second, the stub answers are
one line each; long answers, code blocks, and media
turns were not re-proven on the emulator.

## PHONE-PROOF (what the emulator could not prove)

On David's phone (the 0.36.65 APK, sideloaded):

1. In a chat answered by the on-device model, tap
   Regenerate under the reply. Expected: the reply is
   replaced in place by a fresh answer, and a switcher
   appears under it reading "Version 2 of 2".
2. Tap the switcher's previous button. Expected: the
   first answer comes back with its own time and model
   line; the switcher reads "Version 1 of 2". Tap
   next: the newer answer returns.
3. Tap "Retry with another model" and pick a different
   model than the chat's own. Expected: the new answer
   carries the picked model's name in its model line;
   after it settles, the header pill shows the chat's
   own model again, and a new chat started afterwards
   also opens on the chat's own model, not the retry
   model.
4. Force stop the app, relaunch, reopen the chat.
   Expected: the version you left current is showing,
   with its own model line, and the switcher count is
   unchanged.

## Landing state

Two commits on release/0.36.65 (build, then records),
pushed, draft PR opened, receipts comment posted.
Parks here: no ready, no merge, no publish.
