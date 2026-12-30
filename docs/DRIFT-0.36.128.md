# DRIFT 0.36.128: loading behind the splash, emblem at twice the size

## What this release is

David's order of 2026-12-29 18:44 EST, his words: "it
should be doing everything like loading etc while the
logo is displayed on the app if it needs extra time
also can you make the logo the animated logo the
splash screen larger maybe by maybe times two."

Two parts. Part 1: the cold-start splash stays up
while startup loading runs, and the app enters only
when it is actually ready. Part 2: the animated emblem
on the splash displays at twice its previous size,
through a named setting.

Base: main at e6c510b (0.36.126). Version 0.36.128,
versionCode 119. Release 0.36.127 lands ahead of this
one in the serial chain; this branch restacks onto its
merged head before landing (both touch the privilege
launch surface).

## Part 1: the gate

OpeningActivity's handoff now runs at the LATER of
(a) the animated emblem finishing its pass and
(b) startup loading reporting ready. The decision is
OpeningGate, a pure state machine with no Android
types: emblemDone() and loadingReady() each return
true exactly once, for the call that completes the
gate. OpeningGateTest (app-android/tests/, standalone
JVM suite in the house pattern) pins the later-of
rule, the exactly-once handoff, and that repeated
marks are harmless.

Emblem-side exits, all pre-existing roads, now feeding
the gate instead of the handoff directly: clip
completion, a tap (ends the pass; the emblem's frame
stays up while loading finishes), playback error, the
clip failing to open, and the playback fallback
(FALLBACK_HANDOFF_MS, the clip length plus 2500 ms)
for a stall with no error. One road bypasses the
gate on purpose: if the opening UI itself fails to
build, forceHandoff hands off at once, as before the
gate existed; a broken splash has no emblem to hold
and nothing to protect.

Loading-side: a waiter thread in OpeningActivity
blocks on Alpha83PrivilegeAutoStart.awaitLaunchRaise()
and posts the ready mark to the gate. The raise it
waits on was started in App.onCreate, before the
splash activity exists.

## The latch

Alpha83PrivilegeAutoStart gains launchRaiseLatch, a
CountDownLatch created when raiseFromPairing starts
its thread and counted down in that thread's finally.
Every exit the raise can take lands it exactly once:
verified up, verified down, no pairing stored, the
starter's failure returns, and the thread's catch for
thrown failures. awaitLaunchRaise() returns at once
when no raise is in flight (the launch check was
already up, or no raise was started this process). It
reports only that the landing happened, never the
result; surfaces read the outcome from checkJson and
the recorded prefs, as before.

The gate carries no timeout of its own, per the
brief: readiness and failure are both exits. How each
gating step can exit:

- Port discovery (PrivilegeDiscovery.discoverPort):
  bounded by its 4000 ms wait, then the configured
  fallback port is tried.
- The starter (PrivilegeStarter.startWireless):
  bounded by the named pairing timeout read from
  Core.nativePrivilegeConfigJson; every failure
  returns a Result with a reason word.
- The raise thread as a whole: any Java-level exit,
  including a thrown Throwable, lands the latch in
  the finally.
- Known limit, stated plainly: a hang below the Java
  layer inside the starter's native call would hold
  the latch, and with it the splash. No Java finally
  can catch that. This is the same class of limit the
  raise already had; before this release the app start
  simply never waited on it. The splash waiter is
  interrupt-aware (an interrupt ends the wait and the
  caller proceeds), and the activity's own destroy
  path drops a pending handoff.

A raise that lands down counts as ready. Its failure
surfaces inside the app exactly as it did before this
release: the recorded state and, where 0.36.127's
policy warrants it, the privilege launch notice on
the first resumed screen. Nothing about the notice
rules changes here.

## Startup inventory (read from the code)

App.onCreate, synchronous, before any activity
exists, so before the splash can show. These precede
the splash by construction and cannot gate it:

- Core.setup: native core setup. Unguarded; a throw
  here fails the process before any splash, as before
  this release.
- PrivilegedControl.registerAppContext: unguarded,
  same standing.
- MemoryKey.open: guarded; a failure leaves memory
  unavailable and is diag-logged.
- SkillsKey.open: guarded the same way.
- CatalogStore.refreshIfStale: synchronous call;
  staleness work rides its own internals.
- RunStore.sweepInterrupted: the interrupted-run
  sweep (run survival: detected by ownership, never
  by a clock).
- Activity lifecycle callbacks registered (the
  privilege launch notice's maybeShow rides
  onActivityResumed).

App.onCreate, asynchronous:

- The privilege bridge launch entry
  (Alpha83PrivilegeAutoStart.onAppLaunch): its
  synchronous half measures the tiny check and raises
  the local carriage; the shell-identity raise from
  the persisted pairing runs on its own thread. THIS
  is the step that gates the splash exit, through the
  latch above. It is the one async step whose result
  used to arrive after the home screen appeared: the
  launch notice reads exactly this landing on the
  first resume.
- OcrModels.ensureAsync: background provisioning of
  the OCR model pack. Does not gate, by David's own
  standing rule: models the harness needs download
  themselves after install, in the background, with no
  user action; holding the splash on a download would
  punish every cold start for a one-time fetch, and a
  document that needs OCR retries at use.
- GithubProvisioning.syncAsync: background token
  provisioning. Does not gate; the next sign-in state
  change retries it, and nothing on the home screen
  waits on it.

HomeActivity.onCreate, performed in the handoff pass
itself, synchronous main-thread work that builds the
screen the user lands on. None of it spills past the
home screen's appearance, so none of it gates:

- Core.setup (idempotent repeat), the crash handler,
  ModelCatalog.load, UiSettings.homeMode, buildUi.
- The onboarding gate (launchOnboarding when no model
  or provider is held and onboarding is not done).
- ReopenLast.maybeReopen: the last-conversation
  restore (0.36.114). One cold-start read after the
  onboarding gate; a no-op when the switch is off,
  nothing was remembered, or the conversation is
  gone.
- The app_start pulse and the heartbeat start.

Observed, not fixed here: App.onCreate calls
Alpha83PrivilegeAutoStart.onAppLaunch twice (once
near the top, once near the bottom, each with its own
guard and comment). The raise itself is once-per-
process (raiseAttempted), so the second call re-runs
only the tiny check and the carriage start. It is
recorded here because this release's inventory walked
past it; the duplicate belongs to the bridge surface
0.36.127 owns, and this release does not touch it
beyond the latch.

## Part 2: the emblem size

New named setting opening_emblem_scale_percent in
core/01-config, default 240: twice the 120 percent
the splash shipped at in 0.36.39 (David's "maybe
times two"). It rides the existing shell settings
wire, Core.nativeMultimodalConfigJson key
openingEmblemScalePercent, built in
app-core/src/multimodal_config.rs from pa-config like
every other value there. OpeningActivity reads it in
the same shape HomeSurface reads heroEmblemSizeDp,
with FALLBACK_EMBLEM_SCALE_PERCENT (240) mirroring
the shipped default for an unreadable config. The
fit-to-screen shrink is unchanged: at 240 percent of
the 720x1280 clip's natural size, most screens shrink
the emblem to fit, keeping the aspect, so the visible
result is an emblem bounded by the screen rather
than by the old scale. No layout literal carries the
size.

## What did not change

- Cold start still shows only the animated emblem:
  OpeningTheme's black starting window and transparent
  system splash icon (0.36.39) are untouched, and no
  static logo frame precedes the clip.
- The clip itself is unchanged (4.50 s, the 0.36.39
  trim).
- HomeActivity's flow at handoff is unchanged,
  onboarding gate and last-conversation restore
  included.
- The privilege launch notice rules (0.36.127) are
  unchanged; this release only changes WHEN the app
  enters relative to the raise landing, not what the
  landing shows.

## Proof

Cold-start captures and the slow/failing-step drive
are recorded in the landing note
(docs/campaign/0.36.128-landing-state.md). Both ran
on the harness128 emulator: the size contrast reads
straight off the diag line (864x1536 at the old 120
percent under 0.36.126, 1045x1857 content-fit at 240
percent under 0.36.128, same device and display
override), and the hold was shown by ending the
emblem pass with a tap while a fixture raise was
still walking its slow road: the splash stayed up on
the emblem's frame until the raise landed
verified_down, then the app entered.
