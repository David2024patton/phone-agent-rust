# DRIFT 0.36.111: updater state honesty, the Resume that showed before any pause

David's order from his own phone use, 2026-12-27 12:59 EST:
when a user starts an update download, the card first shows
a Resume state and then flips to downloading. Wrong. A fresh
download starts in the downloading state. The Resume label
and action may appear only after the user actually paused
that download. This is the same state machine behind the
0.36.21 remainder ("Download paused at 0 of 0 MB" rendered
for a state nobody paused). This release fixes the state
machine, not the string. It is a defect fix, not a parity
ledger item; no PARITY-LEDGER row moves.

## Root cause

The updater had no paused phase. UpdateState carried idle,
offering, downloading, verifying, ready, installing,
refused, failed. "Paused" was a guess the rendering layer
made from a negative: in UpdatePrompt.render, a DOWNLOADING
phase whose Eff.running flag was false rendered the paused
body and a Resume button. Eff.running is
Updater.downloadRunning, a live in-process flag.

A fresh download passes through exactly that shape. The
user taps Update now; the offer dismisses, onAction runs
Updater.check() (which only spawns a worker thread), and
showDownloading opens the card in the downloading shape at
once. At that first render the worker has not claimed the
download yet: it still has to fetch the feed before it sets
downloadRunning, writes the DOWNLOADING record, and calls
the native download. The persisted record still says
offering. UpdatePrompt.effectiveNow fell back to the
caller's DOWNLOADING phase but left running=false, so the
first frame rendered the paused body and the Resume
button. A poll tick later, running flipped true and the
card flipped to downloading. That flip is the defect.

The same inference spoke for every still downloading
record: process death, a surface opening in the claim
window, a record left behind by another flow. All of them
were labeled a user pause, with counters that could read
0 of 0 MB for a download that had in fact completed.

## The fix

Paused is an explicit phase now, on both sides of the seam:

- core/03-downloader gains update_state, the state
  machine: phases including Paused; start_fresh enters
  Downloading directly and can never yield Paused;
  pause refuses every source phase except Downloading;
  resume refuses every source phase except Paused;
  resume_visible is true only in Paused. Transitions
  report event names and counts only through the log
  callback (update_state_fresh_start, update_state_pause,
  update_state_resume), the Beacon diagnostics shape.
- The engine gains a real pause: download_once_with_stop
  and download_update_pausable consult a stop flag once
  per buffer of bytes landed and end with DlError::Paused,
  connection dropped, part file preserved at its exact
  byte count, no rename. The existing download and
  download_update entry points keep their behavior (their
  stop flag never fires). Byte count and checksum
  verification are untouched.
- app-core download_jni holds the process-wide pause
  flag: nativeUpdateRequestPause sets it, and every
  nativeDownloadUpdate entry clears it first, so a resume
  (a fresh call that Range-resumes the part file) never
  inherits a stale pause. A paused ending returns the
  "update download paused" sentinel, which the shell maps
  to the paused phase and nothing else.
- Java UpdateState gains PHASE_PAUSED and the guarded
  transitions pauseDownload (downloading only) and
  resumeDownload (paused only). Updater.requestPause is
  the only writer of the paused phase: the user's Pause
  tap on a running download. The download worker, on the
  paused sentinel, keeps the PAUSED record instead of
  writing FAILED. Updater.check() logs the resume event
  when it claims a paused record and the fresh-start
  event otherwise. The automatic foreground check treats
  a paused record as a standing state, so the cadence
  never auto-resumes a download the user paused.
- UpdatePrompt: the downloading fallback in effectiveNow
  now carries running=true, so a fresh download's first
  rendered frame is the downloading shape. The running
  shape gains the Pause pill. The paused shape (paused
  body, Resume button) renders only for PHASE_PAUSED.
  A downloading record with nothing running and no pause
  renders the new stopped shape: stopped body, Continue
  download button, no Resume anywhere. When a pause lands
  while the locked centered card is open, the poll crosses
  the surface to the ordinary sheet's paused shape.
  SettingsActivity's Updates row mirrors the same three
  readings: downloading, paused (tap to resume), stopped
  (tap to continue).

No new timeout, label value, or threshold is introduced;
the new copy lives in the same named constants as the
existing update copy in UpdatePrompt, and no value is
hard coded in the Rust machine.

## Tests at the seam

core/03-downloader/tests/update_state_tests.rs, 11 tests:
a fresh start enters downloading and never yields a
Resume state (from offering and from idle); a pause
yields Resume only after a real pause; a resume returns
to downloading and hides Resume; pause refuses every
phase except downloading; resume refuses every phase
except paused; a still downloading record (the process
death shape) is not a pause; verify and ready hide
Resume; transitions emit event names only; the pausable
engine stops a mid-transfer download paused with the
part file preserved and no rename, and completes
normally when never paused. The pre-existing engine
tests pass unchanged.

## Join note for 0.36.112

Release 0.36.112 (background download foreground service)
lands after this release in numeric order and joins onto
this corrected state machine: the card restore reads the
phases defined here, including paused, and its foreground
service work must enter downloading through the same
fresh-start transition and pause only through
Updater.requestPause.

## Proof

PENDING at build time; the gate counts, APK receipts,
and the emulator drive outcome (or the exact PHONE-PROOF
remainder) are recorded in the landing note,
~/workspace/phone-agent-rust/scratch/0.36.111-landing-state.md,
and in the records update to this file before parking.
