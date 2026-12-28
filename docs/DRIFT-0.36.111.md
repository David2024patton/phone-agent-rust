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

Gates (server run is the gate of record; the local run
failed on this VM's disk quota, infrastructure only):
cargo test --workspace 1,774 passed / 0 failed, 117
suites, exit 0 (the 11 new update_state seam tests are
inside the 1,774); clippy --workspace --all-targets
exit 0; fmt --check exit 0; full-tree javac exit 0,
409 classes. Logs on the server in
/mnt/alphaflux-data/lulu/gates-0.36.111-logs, summary
ends ALLDONE.

APK receipts (server release build, exit 0): APK
142,559,568 bytes, under the 146,800,640 byte feed cap;
sha256
2428170ee5f09598d5b94ebbce7b70b332654f97a83091c5802a1da63bbee339;
aapt badging package net.itak.phoneagent, versionCode
154 (the proof build code), versionName 0.36.111;
apksigner Signer #1 certificate SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
matching the recorded signer; readelf clean on all 8
arm64-v8a .so (no TEXTREL, every NEEDED in the APK or a
system library); strings sweep zero for AndroidHarness
and Sanuu7; the new update_state event names are present
in the dex.

Emulator proof on harness111 (adb port 6374, proof lane
2026-12-27 about 18:03 to 18:15 EST; dumpsys verified
versionCode 154 / versionName 0.36.111 before captures;
stub feed on the server offering versionCode 155 whose
APK is the 0.36.111 build itself, throttled, Range
supported; captures in /mnt/alphaflux-data/lulu/emu111/proof/
on the server):

- Run 1, fresh start: the offer showed, Update now was
  tapped, and the first captured frame and every frame
  after it (frame-00 through frame-08) showed
  "Downloading update" with a Pause action and no Resume
  text at any point. PASS: a fresh download starts in
  the downloading state. The download then ran to
  completion on the wire (stub log served_to 142559568)
  and reached ready.
- Run 2, pause and resume: fresh offer again, frames 0
  to 2 again downloading with Pause and no Resume. A
  real user Pause tap crossed the card to "Update
  paused", body "Download paused at 52.2 of 136.0 MB",
  with the Resume download button (capture
  p2-10-paused.png); the stub log shows the APK request
  aborted at 54,853,632 bytes, matching the paused
  count. PASS: Resume appears only after a real user
  pause, with a real byte count, never 0 of 0 MB. Diag:
  update_state_pause_requested, update_state_pause.
- Resume tap: the wire resumed with Range
  bytes=54730752- from the preserved part file, the
  state record returned to downloading, diag showed
  update_state_resume with progress climbing to 135.6
  of 136.0 MB, the download completed at 142,559,568
  of 142,559,568 bytes, phase ready, and the install
  flow opened. PASS: resume completes.

Two rendering findings travel with the release; neither
changes the FIX 1 claims above, and each carries an
explicit disposition from the park-tail / pre-gate lane
before this release is marked ready to land (silent
landing of either is not acceptable):

- FINDING 1: after the Resume tap, the open card kept
  rendering the paused shape in every UI dump taken
  during the resumed download (captures
  p2-21-resumed-downloading.png and
  p2-22-downloading-after-resume.png, about 25 seconds
  apart), while the state record already said
  downloading and diag progress was climbing. The state
  machine and the wire were correct; the visible card
  did not cross back to the downloading shape before
  completion moved the app to the install flow.
  DISPOSITION: see the disposition section below, added
  by the park-tail / pre-gate lane.
- FINDING 2: in both runs, the downloading card's
  progress text read "0% downloaded: 0.0 / 136.0 MB" in
  every dumped frame while bytes were in fact climbing
  on the wire (run 2 reached 52.2 MB by the pause). The
  paused card then showed the correct count, so
  progress was tracked; the downloading shape's own
  text did not update in the dumped hierarchy during
  this drive.
  DISPOSITION: see the disposition section below, added
  by the park-tail / pre-gate lane.

PHONE-PROOF remainder: David's end test on his own
phone remains the final proof for this fix (the defect
was first seen on his phone at 2026-12-27 12:59 EST):
a fresh update download starts in the downloading
state, Resume appears only after he actually pauses,
and resume completes. The emulator proof above does
not replace that end test.
