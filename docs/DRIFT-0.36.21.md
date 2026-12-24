# DRIFT 0.36.21: David's phone fixes, the update download box and the top model pill

Two shell fixes David ordered from his own phone
screenshots on 2026-12-24, taken while 0.36.17 was
downloading: the update download box slipped into
the background when he tapped out of it and blended
into the page, and the model name at the top of the
page stretched wide and named a tier nickname
("Lightweight") instead of the model. Presentation
only: no updater state, download, verify, or picker
behavior changes. No parity ledger rows move; these
are David-ordered fixes outside the sweep, recorded
here the way 0.36.13 recorded his picker fixes.

## Fix 1: the download box stands its ground

- While the persisted record or the live fields say
  a download or its verify is in flight, the update
  surface is SheetUi.centerCard: centered on the
  screen over the dialog dim, framed by a 2 dp
  border running the logo gradient, so the card
  reads as a box standing clear of the page. The
  dialog is locked: setCancelable(false) and
  setCanceledOnTouchOutside(false). An outside tap
  and the back button do nothing.
- The progress bar's fill is the same gradient,
  drawn as the bar's progress drawable (a clipped
  GradientDrawable over a plain track), green on
  the left to blue on the right. Percent and MB of
  total still show, and the Settings Updates row
  still mirrors the state as it did.
- Entry points are unchanged and all land here:
  the launch prompt and the Settings row both reach
  a downloading record through UpdatePrompt.showState,
  which now begins the centered card for the
  downloading and verifying phases. The offer's
  Update now closes the offer sheet, starts the
  check as before, and opens the centered card
  through showDownloading. When the download
  finishes, the locked card gives way: the poll
  crosses the surface back through showState, so
  the ready shape (with Install) and the failed
  shape render on the ordinary sheet, and a refusal
  hands over to the refusal pop-up exactly as
  before. A surface's mode never changes in place;
  crossing dismisses and reopens through the
  record-backed reattach path.
- Cancel is the locked card's one deliberate exit,
  and its honesty is stated plainly: the native
  update download (Core.nativeDownloadUpdate) has
  no cancel hook anywhere in the Java or Rust
  layers, so Cancel closes the card only. The
  download keeps running on its own thread, and the
  card reattaches from the Settings Updates row or
  the next launch. Nothing in the UI claims the
  download stopped. A real download cancel would
  need a native cancel token in the download JNI;
  that is core work, not this shell lane, and is
  recorded here as the named remainder.

## The logo colors, sampled not invented

David's words: "Use the logo colors." The two ends
were sampled from his supplied emblem artwork (the
triangular 83 emblem video, settled frame at 6 s):
the brightest saturated pixels in the left edge
band average to green #5EB3A0 and in the right
edge band to blue #3B85B3 (band means confirmed the
layout: green mean x 283 of 720, blue mean x 437).
They live in UiTheme as COLOR_LOGO_GREEN and
COLOR_LOGO_BLUE with the sampling recorded beside
them. The mid-sweep frame's hot core colors
(#93F3D7 / #92E5F9) were not used: they are the
flash of the passing light, not the emblem's
resting lit edge, and they wash out as UI chrome.

## Fix 2: the slim model pill

- Both top bars change the same way, because the
  pill appears in both and David's screenshot is
  the home bar: MainActivity's modelBox and
  HomeSurface's model chip drop their weighted
  full-width layout for WRAP_CONTENT, and the label
  caps at the shared named UiTheme.MODEL_PILL_MAX_W
  (240 dp), ellipsizing past it. The pill still
  opens the same model picker on tap, in both
  places, and the no-model state still reads
  "No model".
- The label is ModelEntry.pillLabel, one rule for
  both surfaces. Remote: the model name plus
  "API", nothing else (the provider name the chat
  header used to append is gone, per the order:
  name and API are the whole label). Local: the
  model name and quant plus "Local", taken from
  the file's own identity. The bundled catalog
  titles are tier nicknames, so the name comes
  from the download address's file name
  (Qwen3.5-0.8B-Q4_K_M.gguf) for a catalog model
  and from the file name itself for a user-imported
  model (whose title is already the file stem).
  The quant is the file name's final "-segment",
  the segment the model store's pairing rule cuts,
  shown uppercased and only when it has a GGUF
  quant shape (Q or IQ plus a digit, F16, F32,
  BF16), so a version suffix is never dressed as a
  quant; a file with no quant segment reads name
  plus "Local" alone.

## Proof

Run by the landing finisher on a second emulator
instance (AVD harness21, adb emulator-5560, stood
up on ubuntu-server beside the shared harness AVD
so no lane's state was touched), proof build
versionCode 65 verified by dumpsys before captures.
The doctored feed was a throttled local server
offering code 66 whose APK is the published 0.36.18
build, so verification passes for real. Captures in
app-captures/captures, 03621-harness21 names:

- 495: the update offer sheet on Home (the existing
  surface, unchanged).
- 496: the centered downloading card mid-download:
  gradient border in the logo colors (green left,
  blue right), gradient progress bar, "4% downloaded:
  6 of 134 MB", Cancel. The page behind is dimmed
  and the card stands clear of it.
- 497: after a tap outside the card, the card is
  still up (16%). 498: after a Back press, the card
  is still up (18%). The card cannot be clicked or
  backed out of.
- The first download was force-stopped at 89 MB by
  another lane's adb command landing on this
  instance (logcat 07:42:24, recorded in the landing
  note). Re-offered and resumed from the .part file,
  it completed: diag "update download: complete at
  134252522 of 134252522 bytes", then "update ready".
- 505: completion crosses to the install prompt:
  the system install-permission gate for Alpha83.
  The card converted back to the sheet path and the
  install intent fired, as designed.
- 507: a remote chat header pill reads
  "stub/file-model · API" at fit width, with a live
  round trip through the stub provider.
- 508: the home top bar pill reads "Qwen3.5-0.8B
  Q4_K_M · Local". 509: a local chat header pill
  reads the same. Name, quant, and kind, at fit
  width, in both places the header appears.

Two remainders observed during the proof, neither
in this release's scope, recorded plainly:

- After the install was refused at the system gate,
  the surface fell back to a card reading "Download
  paused at 0 of 0 MB. Tap Resume download to
  continue from there." The download had in fact
  completed and verified; the 0 of 0 counters and
  the paused wording are the pre-existing update
  state machine speaking through the new card shape,
  and the counters are wrong for that state. The
  state machine is untouched by this release.
- The home top bar can show a stale "No model"
  after a model finishes downloading elsewhere in
  the app, until HomeActivity is recreated; the
  label rule itself reads the current entry
  correctly on a fresh surface (508). The same
  staleness was observed in the 0.36.17 landing.
  Refresh timing is untouched by this release.
