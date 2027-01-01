# DRIFT 0.36.146: updater percent bars and parallel download

Two surface jobs in one release: the percent moves onto
the bar itself wherever a true percent exists, and the
update APK downloads in parallel ranged parts. Both were
shaped on the original app's updater display and download
behaviour, with the numbers kept honest: a surface with
no true percent shows no number, and the parallel road's
measured gain on today's feed path is small and recorded
as small.

## What landed

- One percent widget pair. PercentBar (the drawn bar with
  the percent printed on it) and ProgressPercent (the pure
  math: percent from done and total, the label shapes, the
  indeterminate decision) serve every surface: the update
  dialog and the Settings Updates row, the model download
  bar and its notification, and the environment install
  bar. The environment bar is determinate only while
  packages download; the phases that carry no byte count
  stay numberless. Verifying and installing stay
  indeterminate with no number, because Android reports
  no install percent. ProgressPercentTest pins the math.
- Parallel ranged download in core/03-downloader
  (parallel.rs). A 1-byte range probe decides the road:
  a 206 answer proceeds in parts; a 200 answer or a probe
  error falls back to the single-stream engine, which is
  untouched. Each part downloads into its own file beside
  the .part file, resumed from its own length with a
  bounded Range request; at completion the parts join
  into the .part file and the feed SHA-256 verification
  runs exactly as before. An existing .part file is
  adopted by splitting it into part files, so no byte is
  wasted or double counted. Pause, resume, and cancel
  keep the single-stream semantics; the JNI wiring hands
  the parallel road the same stop flag.
- Named settings, nothing hard coded:
  update_parallel_enabled (true), update_parallel_parts
  (4), update_parallel_part_bytes (16,777,216),
  update_parallel_min_bytes (8,388,608),
  update_parallel_progress_poll_ms (100).

## The honest measurement

Against the live feed (https://pulse.itak.live/feed/,
153,573,785 bytes at measure time), curl, 2027-01-01:
single stream 93.1 s from ubuntu-server (1,648,679 B/s)
and about 85 s from this VM (1,804,976 B/s); four
parallel ranged streams 85.3 s and 87 s; eight streams
85 s. The serving path caps the aggregate at about
1.8 MB/s from both test networks, so parallel parts gain
only about 9 percent there today. The win appears on
paths that shape per stream. Range support on the live
feed was verified before the build (206 with
Content-Range). Full numbers in
app-captures/captures-0.36.146/evidence.txt.

## Proof

Emulator proof on harness146 (fresh AVD cloned from
harness141): the branch build (versionCode 137) and a
feed-repackaged twin (138, packaging only) against a
local rate-limited proof feed. The feed log shows the
parallel road on every run: the 1-byte probe, then four
206 part downloads of 38,405,735 / 38,405,732 bytes
summing to the file's 153,622,937. The four part files
grew in lockstep, joined into update.apk at the full
byte count, and the persisted record reached phase
"ready", which it only does after the SHA-256 matches.
Four full downloads completed (background service road
and in-activity road). Captures show the percent on the
bar at 22, 17, and 62 percent, and the shipped 0.36.142
build downloading the same feed as the A/B contrast: its
bar carries no number.

## Rebase adaptation (landing)

The branch was built on 0.36.142 records (c9bc779) and
rebased onto main 49870ac (0.36.145, part E) at landing.
Two conflicts, both plain unions, no behaviour change:
app-android/VERSION took this release's 137 / 0.36.146;
LinuxEnvActivity keeps both sides, part C's deployView
field beside the new progressBar field, with the deploy
row and the bar wiring both standing. Nothing in this
release touches part D's stored usage shapes or part E's
cache surface; MainActivity's auto-merge kept the new
PercentBar field beside part E's CacheFooter rendering.
Full gates re-ran on the rebased tree: cargo test --workspace 2,876 passed / 0 failed / 2 ignored, clippy and fmt exit 0, javac 664 classes, all 19 standalone Java suites pass (ProgressPercentTest 17 checks).

## Remainders (recorded, not fixed here)

- The Pause tap is unprovable on the emulator. Five
  attempts across both download roads did not land a
  pause; the A/B control (the shipped 0.36.142 build on
  the same AVD against the same feed) ignored the
  identical tap identically, and the button, its handler,
  and the pause machinery are code this release did not
  touch, so the miss is in the emulator drive. The pause
  seam itself is proven in the Rust suites
  (pause_keeps_every_part_and_resume_finishes). The
  on-device Pause tap is David's to confirm on his phone.
- One pre-existing defect, flagged by the build lane and
  left untouched by this release's brief:
  UpdateDownloadService publishes the paused sentinel as
  a failure.
