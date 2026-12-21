# DRIFT 0.32.0: three fixes from David's phone session

David's report, 2026-12-21 18:21 EST, from his phone
(T807W, still running 0.28.0): the 0.31.0 update
downloaded and Android refused it with
INSTALL_PARSE_FAILED_UNEXPECTED_EXCEPTION; the
workspace emblem "needs to be bigger right here";
and tapping a suggestion card (or typing the first
message on the home composer) only opened the room
without sending anything.

## Fix 1: the update file was a mix of two updates

### Root cause (evidence, not the first guess)

The first guess was "the stream ended early and
stream-end was treated as success." The evidence
says otherwise. The downloader engine already
refused to declare an update ready unless the
finished length exactly equaled the expected byte
count. The defect is provenance: the partial
download file, `updates/update.apk.part`, was not
bound to the update it belonged to.

Telemetry from David's phone (pulses on
ubuntu-server, read firsthand for this build):

- About 14:54 phone time, an update download ran
  to roughly 53 of 104 MB and the app restarted,
  leaving about 57 MB of that update (0.29.0,
  104,568,726 bytes) in update.apk.part.
- At 18:19:23 the 0.31.0 pop-up was accepted. The
  download resumed the stale part with a Range
  request and appended 0.31.0's tail onto 0.29.0's
  head. Progress showed 54 of 104 MB, then 86 of
  104 MB, then "update ready: 0.31.0" one second
  later: only about 47 MB was fetched because the
  rest was already on disk from the wrong update.
- The mixed file's final length was exactly
  104,576,918 bytes, so the size gate passed, the
  file was renamed ready, and Android's installer
  refused the corrupt interior.

All three builds (0.29.0, 0.30.0, 0.31.0) display
as "104 MB", which hid the swap in the progress
readout.

A second, latent gap was real in the code: when
the expected byte count was 0 (unknown), a clean
stream end was treated as success. The feed always
carries the count, but an update whose size cannot
be checked must never be declared ready.

### What changed

- app-core/src/download_jni.rs: the part path is
  now `updates/update-{versionCode}-{expectedBytes}.apk.part`.
  Before the download, every other `update*.apk.part`
  in the folder (including the old unversioned
  name) is deleted, each with a diagnostics line
  naming the file and its byte count. The JNI entry
  and Core.java's declaration gained the version
  code parameter.
- core/03-downloader/src/engine.rs (download_update
  only; the model download path is untouched):
  expected_bytes == 0 returns DlError::Incomplete
  with a log line; a part longer than the expected
  size is discarded and the download restarts;
  log lines record "expecting {expected} bytes,
  {have} already on disk", each resume with its
  attempt number, "complete at {actual} of
  {expected} bytes", and "stopped at {actual} of
  {expected} bytes" on a final mismatch.
- app-android Updater.java: passes the feed's
  versionCode through; refuses to start when the
  feed gives no byte count; after a successful
  download and before onUpdateReady, verifies the
  file (exists, length equals the feed's bytes,
  PackageManager.getPackageArchiveInfo parses it
  and its package name equals this app's). On
  failure it logs "update file refused: {reason}",
  deletes the file and every leftover part, and
  shows "The update downloaded but did not check
  out, so nothing was installed. Try the update
  again." The same parse guard runs at the top of
  install() itself.

### Tests

core/03-downloader/tests/engine_tests.rs, 12 tests
(was 9): update_with_unknown_size_is_refused
(replaces update_with_unknown_size_completes_at_stream_end);
update_short_stream_resumes_and_completes_at_exact_size
(200 with the first 100 of 250 bytes, then 206 with
the rest; ranges [None, Some(100)]; the log carries
"resuming at 100 of 250");
update_short_on_every_attempt_never_completes
(part preserved at 150 bytes, error, no final file);
update_oversized_part_is_discarded_and_restarted
(300 garbage bytes seeded, final equals the real
payload, first request carries no Range).

### Emulator proof

A local proof feed (python http.server on the
emulator host, the app's feed_url setting pointed
at http://10.0.2.2:8931/version.json) offered
versionCode 41 with a file of exactly the right
byte count (104,581,014) whose last megabyte was
zeroed. The launch pop-up fired, Update now was
tapped, and the app's own diag log recorded:

    update download: expecting 104581014 bytes, 0 already on disk
    update download: complete at 104581014 of 104581014 bytes
    update file refused: the file does not parse as an app package
    update status: The update downloaded but did not check out, so nothing was installed. Try the update again.

The updates folder was empty afterward: the bad
file was deleted and no installer intent fired.
Capture 187 shows the app back on its home after
the refusal (the toast had faded; the diag trail
above is the durable record). The feed_url setting
was restored and the proof server removed after.

Not driven on the emulator: a short-body feed
burning through all 30 retries (the engine tests
cover the behavior; the live run would take
minutes of retry sleeps for the same verdict), and
the stale-part discard line (the emulator's
updates folder held no leftover part; the discard
is covered by the engine's oversized-part test
and the JNI sweep is a five-line read).

### The honest caveat for David's phone

His phone runs 0.28.0, whose updater still resumes
the shared part file. Whether a part file remains
on his phone, and which version's bytes it holds,
is not visible from here. The 0.32.0 install on his
phone is therefore itself a live test of the old
code: if it fails the same way, hand him the APK
file directly; once 0.32.0 is on, the fixed
updater governs every later update.

## Fix 2: suggestion cards send

Root cause: HomeActivity.onSuggestion put the card
text on the launch intent as EXTRA_DRAFT_TEXT, an
extra nothing in the app read (its own doc comment
admitted MainActivity did not read it yet), so the
text vanished and the room just opened. The home
composer path (onComposerSend) had the sibling
defect: it saved the typed message into a new
thread and opened it, but nothing ever started the
reply, so the first message sat unanswered until a
second message was sent.

What changed:

- HomeActivity: EXTRA_DRAFT_TEXT is deleted. Both
  callbacks now share openNewChatSending(text): the
  thread is created empty with the current model
  pick, the active Pal applied through the same
  guarded call ChatRunner uses, the Code thread
  marking applied when the home is in Code mode,
  and the text carried as MainActivity.EXTRA_RUN_TEXT.
  The message is no longer pre-appended and the
  title is no longer set here; the send paths do
  both.
- MainActivity: the model-load completion callback
  now consumes pendingRunText for both surfaces:
  Code threads start the agent run (the existing
  behavior), plain threads call runner.send(text),
  the exact call the composer send button ends in.
  The EXTRA_RUN_TEXT doc comment now covers both.
- HomeSurface: the Host contract comments say the
  text starts a new chat as its first sent message.

Emulator proof: captures 185 and 186. One tap on
"Create a Python hello world and run it" landed in
a new chat (the emulator's home was in Chat mode
with the free Kilo model selected) with the card
text as the blue user bubble and a complete reply
under it. 185 caught the reply mid-stream
("Answering..."), 186 shows the finished exchange
from the top.

## Fix 3: hero emblem bigger

The badge was a hard-coded 96 dp constant
(HomeSurface.BADGE_TILE). It is now the named
setting hero_emblem_size_dp in pa-config (shipped
default 192, double the old size), carried to the
shell through Core.nativeMultimodalConfigJson as
heroEmblemSizeDp and read in HomeSurface.badge()
with the same try/catch shape HeroEmblemView uses;
a missing or unreadable config falls back to a
192 dp mirror constant. EmblemTwin and
HeroEmblemView are untouched, so every motion
contract (idle steps, working steps, voice level,
tap compress, the hero_motion_enabled switch and
reduced motion) is unchanged; the twin draws
inside fractions of its view box, so the bigger
box scales it proportionally.

Emulator proof: capture 184, the workspace home
with the emblem at the new size, the layout
holding (headline, subtitle, all four cards, and
the composer on screen). Capture 187 shows the
same home after the update refusal proof.

## Gates

- cargo test --workspace: 987 passed, 0 failed
  (984 at 0.31.0, plus 3 net downloader tests;
  the config and multimodal config tests were
  extended in place).
- cargo clippy --workspace --all-targets: no code
  warnings (the per-crate manifest lint-inheritance
  notes predate this build).
- cargo fmt --check: clean.
- readelf sweep of the finished APK: six libraries
  (libggml-base, libggml-cpu, libggml, libllama,
  libmtmd, libphoneagent); NEEDED entries are
  sibling libraries and libc/libm/libdl only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the diff: no matches.
- APK: 104,581,014 bytes, 276,586 bytes under the
  104,857,600 limit.

## Honest gaps

- All proof is emulator-side. The closing proofs
  are David's phone: the 0.32.0 install itself,
  a card tap there, and his eye on the emblem.
- The card tap was proven in Chat mode against a
  free remote model. The Code mode branch rides
  the pre-existing agent-run consumption of the
  same extra and was not separately driven.
- The corrupt-file refusal was proven against a
  file with a destroyed tail (the package manager
  could not parse it at all). A file that parses
  but belongs to a different package is covered by
  the package-name check in code, not driven live.
