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

(Emulator captures, filled in when the proof runs:
the centered card mid-download against a doctored
feed, an outside tap with the card still up, the
completion crossing to the install prompt, and the
pill on a local chat and a remote chat.)
