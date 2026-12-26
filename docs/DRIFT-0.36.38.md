# DRIFT 0.36.38: NG36, the foreground update check cadence
and the changelog links

## What was ordered

Ledger item NG36: the original auto-checks for updates
on foreground with retries and renders changelog links;
ours checked once at launch and showed plain text notes
with no foreground-check class. Build one for one, per
the prep note at parity-prep-2026-12-22.md, Gap 36.

## The cadence (the original's ForegroundUpdateChecks)

New class ForegroundUpdateChecks.java, a direct port of
the original's 23 line class (data/update/
ForegroundUpdateChecks.kt):

- One foreground run makes at most three attempts,
  sleeping the named retry delays before each: 0 ms,
  10,000 ms, 30,000 ms.
- A run whose last successful check finished inside the
  60,000 ms success cooldown returns without any network
  call. Only success earns the cooldown; a failed run is
  retried in full on the next foregrounding.
- A second run requested while one is in flight returns
  at once (an AtomicBoolean stands in for the original's
  Mutex.tryLock).
- The instance is app scoped (a shared singleton), so the
  guard and the cooldown survive activity recreation,
  the way the original holds them in its app scoped
  UpdateManager. The clock and the sleeper are injected,
  mirroring the original's constructor injection.
- Every run, skip, attempt, and retry writes a
  diagnostics line, and a run that actually starts fires
  one telemetry pulse (update_check_foreground) to the
  Beacon collector.

HomeActivity wiring: onCreate no longer checks. Every
onResume schedules a run after the named initial delay
(the original delays 2,000 ms inside repeatOnLifecycle
RESUMED, then calls checkOnForeground); onPause cancels
a run that has not matured yet. The prompt for a given
available version is shown once per process: the old
per-launch boolean became a shown-version name, so a
different newer version still prompts.

Automatic-check semantics live in Updater as
checkOnceAutomatic, in the original's check() shape: a
download or verify in flight counts as success; a
persisted ready or refused record counts as success and
is not refetched by the cadence layer; a failed fetch
logs to diagnostics only ("Automatic update check
failed: ..."), shows nothing, and returns false, which
is what drives the retries. Up to date counts as
success. fetchInfo was refactored onto the same
blocking fetch (fetchInfoSync) so the manual and
automatic paths parse the feed identically, and the
InfoCallback gained a default onInfoDetail carrying the
byte count and the release page URL.

## The settings

Four named settings in core/01-config beside the
existing update block, defaults pinned in
updater_defaults_match_java:

- update_foreground_initial_delay_ms = 2000
- update_foreground_retry_delays_ms = [0, 10000, 30000]
- update_foreground_success_cooldown_ms = 60000
- update_release_base_url = https://pulse.itak.live/feed/

The shell reads them once through the new JNI wire
Core.nativeUpdateForegroundJson. The Java fallback
constants are the original's own defaults, used only if
that JSON cannot be read at all.

## The feed field and the changelog surface

The feed gains one field, releaseUrl: app-core
update_info.rs passes it through (two new tests), the
Updater carries it to the prompt, and release.sh writes
it on publish from this release on. The link cannot
exist without the field; that was a feed-schema gap as
well as a UI gap, exactly as the prep note said.

UpdatePrompt's Available shape now renders, in the
original's UpdateDialog shape:

- "Version %s is ready." plus the size as "%.1f MB"
  (bytes / 1,048,576, one decimal) when the feed gives
  a byte count.
- A "What's new" heading over the notes; blank notes
  render "No release notes provided."
- The notes rendered by the new ChangelogLinks builder:
  markdown links ([label](url)) become tappable spans
  showing the label, bare http(s) URLs become tappable
  spans, and relative targets resolve against
  update_release_base_url. Taps open through ACTION_VIEW
  (URLSpan under LinkMovementMethod). The original's
  legacy parseLinks pair was not ported; the prep note
  records it as dead-weight compatibility code, and the
  live path is the markdown renderer this mirrors.
- A "Release page" link line under the notes, opening
  the feed's releaseUrl (relative values resolve
  against the same base). The Failed shape offers the
  same link as "Open release page" when a release URL
  is attached, the original's Error state LinkLine.
- Download progress in the original's format: the card
  body reads "%.1f / %.1f MB" and the Updater status
  line uses the same one-decimal mebibytes (Updater
  .mbText), replacing the integer decimal MB lines.

showState surfaces (a recreation reattaching to a
record) carry no release URL, because the persisted
record does not store one; the fresh-offer surface is
the one that renders the links. Recorded here so the
seam is visible, not silent.

## Fence and shared-file overlap (for the coordinator)

NG35 (install methods) is another lane's release. The
install path is untouched: Updater.install,
verifyUpdateFile, the signer and SHA-256 gates, and
UpdateState were not modified. Shared files the NG35
lane also touches, and what changed in them here:

- Updater.java: fetchInfo refactored onto fetchInfoSync,
  InfoCallback gained the default onInfoDetail, the new
  checkOnceAutomatic and mbText were added, and the two
  download status strings changed format. No install or
  verify lines changed.
- SettingsActivity.java: the manual check's info callback
  moved to onInfoDetail and passes bytes and releaseUrl
  into UpdatePrompt.show. No install-method surface was
  touched (none exists yet on this base).
- UpdatePrompt.java: rendering only.

## Build note (lane setup, not a code defect)

The first server build used build-0.36.27.sh, the
pre-merge script, which omits libllama-common.so and
libpa_chat_templates.so; the APK crashed at launch with
UnsatisfiedLinkError. The merged script
(build-0.36.27-merged.sh) carries both libraries. The
build was redone from the merged script; the shipped
proof APK has all eight libraries, signer SHA-256
175b1863..., versionCode 82. No dataset entry: the
defect was in this lane's choice of build script, not
in the product code, and nothing in the repo changed
because of it.

## Gates

- cargo fmt --check: exit 0.
- javac full tree (aapt2 link plus javac over the whole
  shell and the generated R): 358 classes, 0 errors;
  warnings only, the pre-existing kinds.
- cargo test --workspace: 98 suites, 1,386 passed, 0
  failed, read directly from the run log. The run was
  made on ubuntu-server in the server build tree (the
  same source) after this VM's service restart killed
  the local run mid-compile twice; the local target
  cache and the sibling lanes' restarts left the local
  machine too starved to finish in lane time.
- cargo clippy --workspace --all-targets: exit 0, same
  server tree and target dir.

## Proof (emulator harness38, port 5620, server-built APK)

Setup: AVD clone harness38 at
/mnt/alphaflux-data/lulu/emu38 on ubuntu-server, own
port 5620. Server-built branch APK installed with a
full (non-incremental) install; dumpsys shows
versionCode 82, versionName 0.36.38. A fixture feed at
/home/server/feed-0.36.38-proof (python server on port
8938, every request logged with a timestamp) served
version.json; the app instance's settings.json pointed
feed_url at http://10.0.2.2:8938/version.json.

Drives, all read directly off the feed request log and
the on-device diag.log:

1. Cold launch: exactly one feed request, and the diag
   lines show the attempt at resume +2 s ("foreground
   update check attempt 1 of 3", then "update available:
   0.36.99", "succeeded on attempt 1"). The prompt
   appeared with no manual tap (capture 38-prompt).
2. Background, re-foreground 52 s after the success: no
   new feed request; diag records the skip ("last
   success 52203 ms ago is inside the 60000 ms
   cooldown").
3. Re-foreground after the cooldown expired: exactly
   one new feed request, and the prompt count in the UI
   tree stayed at one (no duplicate prompt for the same
   version).
4. Feed server killed, foreground after cooldown: three
   attempts at 01:15:12, 01:15:22 (+10 s), and 01:15:52
   (+30 s), each logged "Automatic update check failed:
   ... Connection refused" in diag only; the UI tree
   held zero "Update available" surfaces. Feed restored,
   immediate re-foreground: success on attempt 1, so the
   failures earned no cooldown.
5. Prompt contents (feed bytes 104857600): the body
   reads "Version 0.36.100 is ready. 100.0 MB", the
   "What's new" heading stands over the notes (capture
   38-prompt2). Tapping "Release page" opened Chrome at
   https://example.com/releases/0.36.100 (the feed's
   releaseUrl; diag records the open). Tapping the
   markdown link label "Guide" opened
   example.com/guide (capture 38-guide-link). Tapping
   the bare URL opened example.org/bare (capture
   38-bare-link). Tapping the relative link "Rel"
   opened pulse.itak.live/feed/notes/rel.md, resolved
   against update_release_base_url (capture
   38-relative-link; the 404 is the real feed door
   answering a path that does not exist, the resolution
   is the proof). With notes set empty, the prompt read
   "No release notes provided."
6. Manual Settings check, feed at the current version:
   the toast "Alpha83 is up to date" showed (capture
   38-manual-uptodate). With the feed down: the toast
   "Update check failed. You may be offline." showed
   (capture 38-manual-failed). Manual outcomes stay
   user-visible, unlike the automatic ones.

Captures: app-captures/captures/38-prompt.png,
38-prompt2.png, 38-guide-link.png, 38-bare-link.png,
38-relative-link.png, 38-manual-uptodate.png,
38-manual-failed.png. Feed fixture and logs stay on the
server at /home/server/feed-0.36.38-proof.

What is not proven: a tap on Update now from the new
prompt (that is the download and install flow, fenced
to NG35's surface and unchanged here), and the Failed
shape's release link rendering (the shape is only
reached through a failed download; the link line is
wired in the same render pass as the Available one and
was not driven live).
