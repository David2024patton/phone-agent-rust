# DRIFT 0.36.61: the per-reply model stamp binds to the producing model

## What was ordered

David's phone test, 2026-12-26 about 02:49 to 03:03 EST.
He was talking to the API model; the model pill read
"AlphaSi · API". Yet reply after reply was stamped
"Lightweight" under its timestamp, and different replies
carried different stamps while he talked to the one API
model. His words: "it keeps showing lightweight model
said the reply vs AlphaSi on some. I kept [seeing]
different ones."

This release closes no parity ledger item.
PARITY-LEDGER.md is untouched.

## Root cause, in plain words

The stamp under a reply was never recorded anywhere.
Nothing stored which model produced a given reply. At
render time the screen made the line up from whatever
was selected right then: the live meta row read the
screen's current model selection, and a reopened thread
read the model recorded on the thread as a whole. A
thread created under the on-device model kept its thread
level model pointing at the local entry, whose display
title is the tier nickname "Lightweight". So after the
conversation moved to the API model, that thread's
replies still rendered "Lightweight", and because the
live row and the restored row read two different
sources, two replies in one thread could show two
different stamps while only one model had answered any
of them. The stamp was a guess made at display time,
not a fact recorded at production time.

## The fix

The stamp is now bound where the reply is produced, in
one new module that owns the binding, ServedStamp
(app-android, with the store side in app-core threads):

- ChatEngine captures the stamp for each turn from the
  provider that actually served it. A turn the loaded
  entry served itself stamps that entry's own stamp line
  (ModelEntry.stampLine). A turn the router handed to a
  different remote door stamps the model id that door
  actually served, with that door's display name
  (ServedStamp.ofRoutedRemote); the entry the turn
  started with is never consulted after a switch, so an
  invisible router switch still stamps the true producer.
- ChatRunner stores the stamp on the message record as
  the reply is appended (the record's modelLine field).
  ChatStore and the core thread store round trip it
  untouched, per message.
- Every render, live or restored, reads the message's
  own stamp. MainActivity and ContextSheet no longer
  derive a reply's line from the screen selection or the
  thread's recorded model.
- A local stamp names the real model from its file
  identity (for example "Qwen3.5-0.8B Q4_K_M · Local"),
  never the tier nickname. The stamp was found to carry
  the model name plus its door (the same shape the model
  pill uses), not a thinking level or serving class, so
  no half of it needed removing; the fix makes the name
  it carries true per reply.

## Old messages

Messages stored before stamps existed carry no
modelLine. The honest display rule: they render no
model line at all, rather than borrowing the thread's
or the screen's current model and possibly lying. No
migration rewrites old records; a stored thread gains
truthful stamps only on replies produced from this
release on. Harness written failure notes, which no
model produced, likewise carry no stamp.

## Tests

- ServedStampTest (plain JVM seam test, run with the
  javac gate): 11 checks, all pass. API reply stamps
  "AlphaSi · API" and never "Lightweight"; local reply
  stamps "Qwen3.5-0.8B Q4_K_M · Local" from the file
  identity, not the tier nickname; a router switched
  reply stamps the switched door's served model
  ("other/model-2 · Other Door"), not the model the turn
  started with; a router local fallback stamps the local
  model; no entry stamps nothing.
- Core store test save_load_round_trip_keeps_message_
  model_line in app-core threads: a message's modelLine
  survives save and load untouched, and a message stored
  before stamps existed loads with no line.
- cargo test --workspace: 1510 passed, 0 failed
  (98 test suites). First two runs of the gate died on
  this VM's infrastructure (a linker bus error, then a
  disk quota error in the shared target dir); the third
  run completed green and is the counted run.
- cargo clippy --workspace --all-targets: exit 0
  (pre-existing warnings only, none from this change).
- cargo fmt --all -- --check: exit 0.
- Full tree javac: exit 0, 369 classes, log read
  directly (first run's 4 errors were the same disk
  quota failure mid compile; the rerun is clean).

## Server release build

Built on ubuntu-server from a clean copy of this tree
(/mnt/alphaflux-data/lulu/build-0.36.61-tree, log
build-0.36.61.log on the same volume):

- phone-agent.apk, 140,134,659 bytes on the build's
  verify listing,
  versionName 0.36.61, versionCode 104 (placeholder,
  final code assigned at landing).
- 8 native libraries under lib/arm64-v8a, every one
  readelf checked: ELF64, AArch64, clean.
- Signer unchanged: certificate SHA-256 begins
  175b1863 (full digest 175b186342955d25f3c7ca77066e
  ec911ab4bc260a2b5b8438f8bd45ec85cb7d).

## Emulator proof

Own AVD clone harness61 on ubuntu-server (adb serial
emulator-5840 during this run), against the stub API
door in scratch (stub_03661.py, serving exactly one
model, "AlphaSi", through provider "API" on
localhost:18261, reached by adb reverse). dumpsys
verified before captures: versionCode 104,
versionName 0.36.61.

One thread, three producing sources checked:

- Two API questions answered by the stub. Both replies
  render "AlphaSi · API" under their timestamps, live
  and after a force stop and relaunch
  (captures 61-05-api-reply, 61-07-api-reply2,
  61-24-thread, 61-43-restored-final). The stub wire
  log (61-stub-log.jsonl) shows the two chat completion
  calls that produced them.
- The pill was then switched to the on-device model.
  With the pill reading "Qwen3.5-0.8B Q4_K_M · Local",
  the two API replies above still render
  "AlphaSi · API" (capture 61-10-local-ready,
  61-26-local-pill): the exact arrangement that used to
  mislabel them.
- A local reply in the same thread (the on-device
  Qwen3.5-0.8B, 1296 seconds on the emulator's software
  CPU) renders "Qwen3.5-0.8B Q4_K_M · Local" under its
  timestamp (capture 61-39-local-done), and still does
  after relaunch (61-43-restored-final). The app's own
  diagnostic log recorded the binding as it happened:
  "served stamp: Qwen3.5-0.8B Q4_K_M · Local".
- The stored thread record (61-thread-final.json)
  carries the producing model per message: both API
  replies store modelLine "AlphaSi · API"; the local
  reply stores modelLine "Qwen3.5-0.8B Q4_K_M · Local";
  user messages store none.

Two honest notes on the proof run. First, the local
reply's visible answer text is empty: the small model
spent its whole output budget on its thinking block
(diag: generate result ok=true, thought=true). The
reply completed and was stamped by the producing
model, which is what this release is about; answer
quality of the 0.8B model is not claimed here. Second,
mid proof another release lane updated the app on this
AVD to its own build and overwrote the provider store;
the 0.36.61 build was reinstalled (same signer, data
preserved, versionCode 104 re-verified) and the stub
provider record restored before the local half ran.
The thread record and its API stamps survived the
interruption untouched, which is itself part of the
restored history evidence above.

## Landing state

Two commits on release/0.36.61 (build, then records),
pushed, draft PR opened, receipts comment posted.
Parks here: no ready, no merge, no publish.
