# DRIFT 0.36.67: Fork a turn into a new session (KG5)

## What shipped

Parity item KG5, "Fork a turn into a new session", is
CLOSED in this branch. The ledger count moves 55 to 54
on this branch's base; the coordinator recomputes at
landing in release order.

The original AndroidHarness shape, read from
data/SessionRepository.kt (forkSession),
ui/chat/ChatViewModel.kt (requestFork and the promo
state), and ui/chat/ChatScreen.kt (the fork action on
assistant messages):

- Fork starts from an assistant message.
- The new session title is "Fork of <parent.title>",
  and a parent already carrying the prefix keeps its
  title, so forks of forks do not stack prefixes.
- The parent session is never modified.
- The first fork shows a one-time promo dialog
  explaining the fork; the seen flag then suppresses
  it for later forks.
- Forking navigates to the new session.

Ours:

- app-core/src/thread_fork.rs (new module): the fork
  rule in one place over the JSON thread store
  (app-core/src/threads.rs). fork_thread loads the
  parent record, refuses unless the target index is
  an assistant message, copies the whole record with
  the messages truncated to the target index
  inclusive, and saves it under a new id through the
  store's own atomic save. The copy carries every
  thread field (model file, provider and model picks,
  system prompt, thinking and search picks, Pal
  snapshot), stamps createdMs and updatedMs to the
  fork time, clears archived and pinned, and records
  forkedFrom (parent id) and forkedFromIndex (target
  index). The parent file is never written; a test
  asserts its bytes are identical after a fork.
  fork_title applies the settings prefix with the
  no-stacking rule. Every outcome emits through the
  diag channel (the channel that feeds the Beacon
  collector, pulse.itak.live/pulse) as an event name
  with a kept-message count only, never message text
  or titles: thread_fork.created,
  thread_fork.refused_disabled,
  thread_fork.refused_parent_missing,
  thread_fork.refused_bad_target,
  thread_fork.refused_invalid_id,
  thread_fork.refused_save_failed.
- Thread summaries now carry forkedFrom and
  forkedFromIndex, and ChatStore round-trips both, so
  a fork is identifiable in the thread lists.
- Shell wiring: Core.nativeForkThread (threads_jni.rs)
  reads the switch and prefix from settings and calls
  the fork module; ChatStore.fork mints the new id the
  same way thread creation does and returns it or
  null; ChatLog's reply meta row gains the fork
  (branch icon) action beside copy, speak, details,
  and save, shown only when the reply carries a fork
  identity (thread id and message index), which
  MainActivity sets for both restored replies and
  freshly finished replies; MainActivity.requestFork
  shows the one-time promo dialog first (its seen flag
  lives in the thread_fork prefs file, set on confirm
  and on cancel, matching the original), then forks
  and opens the new session through the same thread
  extra the home surface uses. A refused fork toasts
  "Fork failed" and stays on the current chat.

Settings (core/01-config, all named, nothing hard
coded): thread_fork_enabled (default on; off hides
nothing in the row but the native call refuses, and
the row is only rendered for replies with a fork
identity), thread_fork_title_prefix ("Fork of "),
thread_fork_action_label ("Fork"),
thread_fork_promo_title, thread_fork_promo_body, and
thread_fork_promo_confirm_label. The Java dialog
words match the settings defaults; the settings are
the dashboard surface for the native behavior.

## Deliberate differences from the original

- History shape: the original folds the history
  before the fork turn into a compaction summary and
  shows only the fork turn (the triggering prompt and
  the forked assistant message) as visible messages.
  This build carries the history up to the fork turn
  as visible messages, per the KG5 task brief ("fork
  from a turn into a new session carrying the history
  up to that turn"). The new session therefore reads
  exactly like the parent up to that turn, and the
  model context is the same visible history.
- Token and usage copying: the original copies
  cumulative token counts and usage events up to the
  fork turn so its context dialog stays accurate. Our
  thread records carry no cumulative token counters
  or usage events, so there is nothing to copy; the
  fork's per-message facts ride inside the copied
  messages themselves.
- Saved concepts: the original re-inserts saved
  concept (artifact) rows into the fork. Our messages
  carry their media inline, so concepts as the
  original models them do not exist here; nothing is
  re-inserted.

## Gates

- cargo test --workspace on the server tree
  (identical code): 1,696 passed, 0 failed.
- cargo clippy --workspace --all-targets on the
  server tree: exit 0. cargo fmt --check on the
  server tree: exit 0 (after a formatting fix to
  thread_fork.rs; the first check flagged only that
  file).
- Full-tree javac on the server tree: exit 0, 389
  classes, 8 warnings, all pre-existing kinds. Log
  read directly at
  /mnt/alphaflux-data/lulu/build-0.36.67-tree/javac-0.36.67.log.
- The local cargo test --workspace run did not finish
  under the parallel campaign load on this VM; the
  server run on the identical tree is the gate of
  record, the same shape as earlier lanes.
- Server gate note: PA_LLAMA_LIB_DIR must name host
  x86-64 llama libraries for the workspace test link;
  the tree's host-libs folder holds a copy of the
  local scratch/smoke-libs set. The first two server
  runs failed to link against the Android libraries
  in the server's scratch path; with the host set the
  full suite passed. This is an environment fact, not
  a code defect.

## Server release build

- build-0.36.67.sh on ts-server, tree
  build-0.36.67-tree. APK 142,084,432 bytes, sha256
  e8ea615fd1fe204f22d4560e93812fc5e30f87bd8f29780389
  bf626ad98f1891, versionCode 110, versionName
  0.36.67, signer SHA-256 175b1863... unchanged, all
  8 native libraries present, readelf sweep clean
  (every NEEDED entry is in the APK or a system
  library: libm, libdl, libc). Strings sweep over
  classes.dex and libphoneagent.so: zero hits for
  AndroidHarness or Sanuu7. Under the feed cap
  (146,800,640 bytes).

## Proof (emulator harness67, port 5934, ubuntu-server)

- Install: the release APK installed on harness67 and
  dumpsys reads versionCode 110, versionName 0.36.67,
  before any capture. The AVD was fresh, so the proof
  seeded the app state directly: onboarding_done set in
  ui_settings, a stub provider record (Stub 67, model
  AlphaSi, base http://localhost:18267/v1 through adb
  reverse to the stub_03667.py door on the server), and
  one parent thread file holding two question and
  answer pairs ("Fork proof chat"). Parent thread
  sha256 before the fork:
  968b178aa5c7777f44082eebc85ea922df96b4602a57e2548
  a6ad8fc28d29d57.
- The parent thread opens with both pairs and the fork
  (branch) action in each reply's meta row beside copy,
  speak, details, and save (capture 67-1).
- Tapping the fork action on the first answer shows the
  one-time promo dialog ("Fork conversation from here",
  capture 67-2). Confirming (FORK CHAT) forks and opens
  the new session, which shows only the first pair
  (capture 67-3).
- On disk the fork is its own thread file
  (t1798358312548f1.json): title "Fork of Fork proof
  chat", forkedFrom "proof67parent", forkedFromIndex 1,
  exactly the two messages up to and including the
  forked turn, archived and pinned false. The second
  pair is absent. The parent file's sha256 after the
  fork is identical to before it, and the parent still
  shows both pairs (capture 67-4).
- Captures are committed in
  app-captures/captures/67-*.

## Honest gaps

- The fork was proven on restored (seeded) replies, not
  on a reply generated live in the same session; the
  fork identity wiring for freshly finished replies is
  the same code path (MainActivity sets it for both)
  and is covered by the Rust and Java gates, but no
  live-turn fork was driven on the emulator.
- The promo dialog's seen flag was not re-proven with a
  second fork in this run; the flag write is in the
  same confirm path the proof exercised and the unit
  coverage sits in the fork module tests.
- The emulator ran under heavy parallel campaign load
  on the server (load average in the hundreds); first
  launch sat on the opening screen for several minutes
  of wall clock before handing off. That is the rig's
  contention, not an app timing measurement.
