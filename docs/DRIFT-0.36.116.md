# DRIFT 0.36.116: bottom navigation bar

David's feature (2026-12-27 14:45 EST): he circled the
bottom navigation bar in his Muse app screenshot and
wants the same shape in Alpha83: a bottom navigation bar
under the chat carrying the app's primary sections, the
active section marked, sitting above the system
navigation and never covering the composer. Not a parity
ledger item; docs/PARITY-LEDGER.md is untouched by this
release.

## Design

One shared module: BottomNav
(app-android/src/net/itak/phoneagent/BottomNav.java).
Every screen the bar appears on attaches the same
component; there are no per-screen copies. The bar is a
vertical strip (a 1 dp edge divider over a row of five
equal cells) with, per cell, one drawn icon over one
label. The active cell carries the segment-selected
background the home mode segment already uses, with its
icon and label in the text color; inactive cells are
muted. Icons come from the app's existing drawn PNG set
(the same set the home segment and doors use): ic_layers,
ic_chat, ic_code, ic_person, ic_gear. No emoji anywhere.
Section labels and icons live in one named table, the
BottomNav.Section enum; bar geometry lives in named
constants in the module. The top bar, including the
model pill, is not moved or restyled.

## Section mapping

Every named section has a distinct existing surface, so
there are no closest-surface calls and no dead buttons:

- Chats -> HomeActivity, the conversation list home
  (the list lives in its drawer over the workspace
  surface, as built in earlier releases).
- Assistant -> HomeActivity with the home mode set to
  Assistant. Assistant and Code are the home surface's
  two modes (Phase 21); the bar's Assistant and Code
  cells drive the same UiSettings home mode the mode
  segment drives, and the segment and the bar keep each
  other in sync through HomeActivity.setMode.
- Code -> HomeActivity with the home mode set to Code.
- Pros -> PalsActivity.
- Settings -> SettingsActivity.

Hosts and their active marks:

- HomeActivity: the mark is the section the user last
  chose for home (Chats on a plain entry; Assistant or
  Code after a bar tap or a mode segment switch).
- MainActivity (a thread screen): Assistant for a plain
  thread, Code for a Code thread, resolved from the
  intent extra and RunStore.isCodeThread exactly the way
  the screen itself resolves it.
- PalsActivity: Pros. SettingsActivity: Settings.

## Composer and unsent input

The bar is never an overlay. Each host gives it its own
space as the last child of a vertical layout:

- HomeActivity: the home frame (workspace surface, scrim,
  drawer) now sits in a vertical shell with weight 1 and
  the bar under it, so the surface and its composer lose
  exactly the bar's height and are never covered.
- MainActivity: the bar is added to the root after the
  composer column.
- PalsActivity and SettingsActivity: the scroll area
  takes weight 1 in a vertical shell with the bar under
  it.

Navigation never finishes the current activity.
Switching sections pushes the destination over the
current screen (or switches HomeActivity's mode in
place), so a chat screen left behind keeps its composer
text and its in-flight run state in its activity
instance, and Back returns to it untouched. That is the
structural guarantee; the emulator proof below also
drives it.

## Debugging, linting, telemetry

Every tap writes a diag line (section name and host
screen name only) and one Beacon pulse named
bottom_nav_tap (a count, no content). HomeActivity mode
arrivals through the bar write a diag line. The module
ships under the workspace lint and clippy gates like
every other module; the Java side is covered by the
full-tree javac gate.

## Proof

Gates (local full run, gate of record, logs read
directly): cargo test 1,787 passed, 0 failed, 118
suites, TEST_EXIT=0; clippy exit 0; fmt exit 0;
full-tree javac exit 0, 416 classes. Two earlier
attempts were wrecked by a service restart drain (test
binaries killed mid-run and two script instances
interleaving logs); the clean single rerun on the warm
target dir passed everything.

PHONE-PROOF (the emulator remainder, exact): the
server APK build and the harness116 captures were not
completed by park time. The tree (git archive of the
build commit, 1,172 files, BottomNav.java and VERSION
sha256 verified equal to the worktree) is synced to
/mnt/alphaflux-data/lulu/build-0.36.116-tree, and the
release build (build-0.36.116.sh, bash -n clean) sits
behind queue-build-0.36.116.sh, which starts it when
the count of real gate scripts on the server drops to
2 or fewer (serialized gate discipline). The queue
never cleared during the lane's window: gate counts
read 3 to 5 for over three hours, ubuntu-server
rebooted once mid-wait (uptime 32 minutes at 21:55
UTC, which killed the first waiter; a second waiter
was armed and is still running), and SSH was refused
for stretches under load. The AVD clone harness116 is
ready (mkemu116.sh completed, emu116/ready.txt DONE).

Finisher remainder, in order:
1. Confirm the build finished
   (build-0.36.116-logs/queue.log shows "build
   finished", build exit=0). If the waiter is gone,
   rerun queue-build-0.36.116.sh.
2. APK checks on build-0.36.116-tree/app-android/
   phone-agent.apk: dumpsys or aapt2 badging
   versionCode 159, signer SHA-256 175b1863...cb7d
   unchanged, size under the 146,800,640 byte feed
   cap, readelf clean on every .so, strings sweep
   zero hits for "AndroidHarness" and "Sanuu7".
3. Start harness116 (runemu116.sh, adb port 6424),
   install the APK, and capture at phone width: the
   home surface with the bar and Chats marked; the
   Assistant section (bar present, Assistant marked);
   the Code section (bar present, Code marked); a
   thread screen with the bar under the composer,
   composer fully visible and uncovered, the thread's
   mode section marked; Pros (bar present, Pros
   marked); Settings (bar present, Settings marked).
4. Unsent-input drive: on a thread screen type text
   into the composer, tap Pros, then Back, and confirm
   the text is still in the composer. The structure
   guarantees it (navigation never finishes the chat
   activity); the drive is the on-device confirmation.
   The first real check on David's phone is also his
   end test.
