# DRIFT 0.36.112: background update download

Defect fix, ordered by David from his own phone use
(2026-12-27 12:59 EST). This is the recorded 0.36.11
remainder: DRIFT-0.36.11 Part 2 stated plainly that the
update download did not move into a foreground service,
and that after a process death the surfaces labeled the
state as paused at the part file's byte count. David
ordered that remainder built.

## How the download ran before

Updater.check() ran everything on a plain anonymous
thread in the app process: feed fetch, dedupe against
the persisted UpdateState record, the native download
(Core.nativeDownloadUpdate, core/03-downloader's
download_update, resumable part file), then the byte
count and SHA-256 verification inline, then ready. No
foreground service, no wake lock, no notification.
Switching to another app left the process killable;
when Android killed it, the thread and the in-process
live fields died with it. Only the persisted record
and the part file survived, so the returning card
showed paused at the part file's byte count, with
Resume as the action.

## What was built

- UpdateDownloadService (new shell module,
  app-android/src/net/itak/phoneagent/
  UpdateDownloadService.java): a foreground service
  (dataSync type, declared in the manifest, riding the
  already declared FOREGROUND_SERVICE,
  FOREGROUND_SERVICE_DATA_SYNC, WAKE_LOCK, and
  POST_NOTIFICATIONS permissions). It owns the
  download's lifetime while it runs: startForeground
  with the progress notification, a wake lock for the
  transfer, and a worker thread running the download.
- The hand-off: Updater.check() keeps every existing
  gate in its existing order (dedupe and reattach,
  refused and ready replays, the missing fingerprint
  refusal, the missing byte count refusal, the
  fingerprint stash), then hands the download to the
  service instead of running it on its own thread. The
  claim flag hands over with it; the service owns the
  running flag until it finishes. The resumeVerify
  path (a verifying record with its finished file on
  disk) still verifies in place, since there is no
  download to protect. With the named switch
  update_download_enabled off, check() runs the
  download on its own thread exactly as before.
- Unchanged, deliberately: the Rust download engine
  and its part file naming and resume, and the
  verification. Verification moved only in shape:
  Updater.verifyFile is now a static Context entry
  that the in-app path and the service both call, with
  the same checks in the same order (byte count,
  SHA-256, package parse, signer). Outcome publishing
  (ready, refused with reason, failed with reason) is
  shared the same way through Updater.publishReady,
  publishRefused, and publishFailed, so a background
  completion lands on the surfaces exactly as an
  in-app one does. When no activity is bound, the
  persisted record is the outcome and the returning
  card renders it.
- Progress: the engine callback updates Updater's
  live fields on every tick, as before, and the
  notification updates at the named cadence
  (update_download_progress_notify_ms, default 1000)
  with text worded by core/29-update-download through
  Core.nativeUpdateDownloadNotification, so the
  notification and the card format progress the same
  way. No new counting path: done bytes are the
  engine's own progress numbers, and the persisted
  record still derives done from the part file.
- core/29-update-download (new crate,
  pa-update-download): the hand-off seam. A snapshot
  and event machine (start, progress publish,
  verify started, verified, refused with reason,
  failed with reason) with invalid transitions refused
  in plain words, the restore view a returning card
  renders (downloading with the service not running
  reads paused at the disk bytes), the notification
  wording and percent math, and the service
  configuration shape. Nineteen host tests cover the
  seams. Named settings in core/01-config:
  update_download_enabled (default true),
  update_download_channel_id ("update_download"),
  update_download_notification_id (2, distinct from
  the model download's 1), update_download_progress_
  notify_ms (1000), update_download_wake_lock_max_ms
  (3600000, the model download's own one hour bound).
  The shell reads them once through
  Core.nativeUpdateDownloadServiceJson, with fallback
  constants equal to the defaults, the
  ForegroundUpdateChecks pattern.
- Debugging and telemetry from birth: every hand-off
  step writes a diagnostics line, and the service
  fires one Beacon pulse per hand-off event
  (update_download_started, update_download_done,
  update_download_failed, update_download_refused;
  names from the crate config). Event names and
  counts only: no URL, no fingerprint, no contents.

## Named finisher join with 0.36.111

Release 0.36.111 (updater state honesty) lands before
this release in numeric order and corrects the
updater state machine (a fresh start is downloading;
Resume only after a real pause). This branch was
built against the current tree's state shape and does
not touch that state machine. At this release's
landing, the finisher must confirm the card restore
reads 0.36.111's corrected state machine state
through the same UpdateState record and
UpdatePrompt.effective path this service publishes
to: the service writes phases only through
UpdateState and the shared publish helpers, so the
join is a read-back check, not a merge of two state
machines. Recorded in the landing note as well.

## Honest gaps

- No PARITY-LEDGER row flips in this release: the
  0.36.11 remainder was a scope honesty note, not a
  ledger row.
- The service cannot survive a force stop or a
  system kill of a foreground service; in that case
  the pre-existing honest shape stands (record plus
  part file, paused at the disk bytes, Resume
  resumes). That is a platform limit, stated here,
  not a silent gap.
- A system restart of the service with no hand-off
  extras starts nothing: the record and part file
  stand and a fresh check resumes, as before.

## Phone proof

The on-phone drive is David's end test, as with every
campaign release. Exact steps:

1. Install build 155 (0.36.112) over the current app.
2. Point the feed at a build newer than 155 (or use
   the next real release on the feed), open the app,
   and tap Update now on the update card.
3. While the download runs, press Home and open
   another app. The Alpha83 notification should show
   the update download advancing (percent and MB).
4. Stay in the other app until the notification is
   gone (the download finished and verified in the
   background).
5. Return to Alpha83. The update card should show the
   update ready to install, at the finished state,
   with no Resume offer and no restarted download.
6. Tap Install and confirm the system installer
   hands over as before.

Emulator proof on harness112 (run in this lane,
2026-12-27, captures in scratch/proof-0.36.112):

- Installed the server built APK; dumpsys verified
  versionCode 155, versionName 0.36.112 before any
  capture.
- A stub feed door on the server (throttled to about
  3 MB/s, Range honored, requests logged) offered
  0.36.113, code 156, the same APK bytes and SHA-256.
  The app was pointed at it through the feed_url
  setting and adb reverse.
- The offer card showed (cap-02), Update now was
  tapped, and the diag read "download owned by the
  foreground service"; dumpsys showed
  UpdateDownloadService isForeground=true,
  foregroundId=2, on the update_download channel.
- The app was left to the Settings app (cap-04). The
  part file stood at 113,836,032 bytes mid-download
  with Settings in front, and the download completed
  while the app stayed backgrounded: the stub log
  shows the full 142,592,336 bytes served in 45.3 s,
  the diag pair reads "update download: complete at
  142,592,336 of 142,592,336 bytes" then "update
  ready: 0.36.113", and the persisted record read
  phase ready with Settings still the top activity.
  Verification therefore ran and passed in the
  background, unchanged.
- Returning to the app handed the verified file to
  the install flow at once (cap-05): the system
  installer leg stopped at the unknown apps
  permission page, and backing out showed the
  pre-existing install permission refusal wording
  (cap-06). That gate is the install leg's existing
  behavior, not the download's; the download leg's
  finished state is the ready record above.
- The service stopped itself after completion
  (dumpsys services empty for the app afterwards).

Gates (server run on the synced tree, serialized
discipline, CARGO_BUILD_JOBS=2): cargo test
--workspace 1,782 passed, 0 failed, across 118
suites; clippy --workspace --all-targets exit 0; fmt
--check exit 0; full-tree javac exit 0 with 410
classes, log read directly. Local gate attempts died
three times on this VM's disk quota under the
parallel lanes (os error 122), which is why the gate
of record is the server run. Server APK: 142,592,336
bytes against the 146,800,640 cap, SHA-256
09a567a1..., signer SHA-256 175b1863... unchanged,
readelf clean on all 8 libraries, strings sweep zero
hits for the old names, badging versionCode 155.
