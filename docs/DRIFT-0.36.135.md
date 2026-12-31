# DRIFT 0.36.135: the rooms remember their conversation

David's report, 2026-12-31: "Ok the bottom nav is perfect
now. But.... The rooms need to remember what chat
conversation we were currently on. Right now once you
click out and go back it gives you a fresh chat".

(The first sentence is also the 0.36.134 verdict: the
static frame passed his real-phone shake-down the same
morning. Recorded in the landing note.)

## Diagnosis

The app already had a remember-and-reopen mechanism
(0.36.114), and this path never touched it:

- The record was ONE global id: UiSettings'
  lastOpenedThread, written by every conversation open
  path (the drawer lists, search hits, the New Code chat
  button, MainActivity's onCreate and onPause). One id
  for both rooms, so the last conversation opened
  anywhere overwrote the other's.
- The decision was pure and already right: the core's
  decide_start (app-core/src/reopen.rs) rules on three
  facts, the named switch
  reopen_last_conversation_enabled (default on), the
  remembered id, and the thread's existence, and answers
  a thread route or a home route with a named reason
  (remembered, switch_off, none_remembered, thread_gone).
- The restore ran exactly once per process, at cold
  start: ReopenLast.maybeReopen, called from
  HomeActivity.onCreate behind a one-shot guard.

Returning to a room inside a live process is none of
those: it is a bottom-bar tap in the shell (or a section
intent arriving at the standing shell), and its landing
is AppShell.showHome, the room's home surface, a
fresh-chat surface by design. No step on that path ever
asked the reopen mechanism anything, and even if it had,
the single global record could not have answered "the
conversation I was in, in THIS room" for two rooms
independently.

## What shipped

The same mechanism, extended, not a parallel one:

- Per-room records on the same UiSettings prefs road:
  last_thread_chat and last_thread_code beside
  last_opened_thread. Every open path that already wrote
  the global record now also writes the room record,
  classified by the thread's own mode (RunStore's code
  flag) at the moment of the write: the drawer lists,
  search hits, the New Code chat button, the home
  composer's new-chat send, and MainActivity's onCreate
  and onPause. A mode flip inside a conversation
  (0.36.131) moves the record with the thread: the room
  flipped into remembers it, the room left forgets it.
  A delete clears it from both rooms; the restore's own
  existence check covers deletes by any other road.
- The room road in ReopenLast (maybeRestoreRoom): on a
  room entry, the room's remembered id and the shell's
  store check (the thread exists, is not a crew thread,
  and its own mode still names this room; a stale record
  left by a flip the bookkeeping never saw is forgotten
  on the spot) go through the SAME core decision door
  (nativeReopenDecisionJson) under the SAME switch, and
  a thread route opens the conversation. The JNI seam's
  diag line now reads "reopen: decision ..." instead of
  naming the cold start, since both arrivals ask it.
- The room entry itself is the shell's to name:
  AppShell fires its RoomEntryHost when a landing on a
  home section came by section navigation (a bar tap,
  or a section intent at the standing shell). Back at a
  destination also lands home inside the frame, but it
  is not an entry: the user asked for the room's home
  surface itself, so nothing is restored over it, and
  Back from a restored conversation lands on the home
  surface the frame already shows, which enters nothing,
  so no loop can form.
- The return shape is RoomReturnPolicy's call (pure,
  pinned by RoomReturnPolicyTest): when the remembered
  conversation's screen is still alive and is the
  conversation the user last stood in, it is brought
  forward untouched (a reorder-to-front intent), so its
  unsent composer text and scroll survive exactly,
  riding the tree's standing rule that navigation never
  finishes a conversation screen. App keeps the live
  registry (thread id to screen, plus the front-most
  conversation) beside the runner registry it already
  kept; MainActivity registers on resume and clears its
  own entry on destroy. Any other case opens the
  conversation fresh from the store, the cold start's
  shape.
- Telemetry keeps the roads apart while the decision
  stays one: room returns pulse room_conversation_restored
  and room_conversation_home; the cold start keeps its
  reopen_last_conversation and reopen_home names. Ids
  and reason names only, never content, as before.

## Settings

No new switch. The room return IS the reopen behavior
on a second arrival, so the existing named switch
reopen_last_conversation_enabled governs both roads:
off restores the pre-0.36.114 behavior everywhere, at
launch and on room entry alike. The Settings row that
already carries the switch ("Reopen last conversation")
therefore needs no second row beside it.

## Named remainders

- Crew conversations do not share this mechanism and
  are not covered. They live on their own surface
  (CrewChatActivity), never wrote the remembered record
  at all, and 0.36.114 deliberately excluded crew ids
  from the reopen decision (a crew id remembered there
  would have been routed to the wrong screen). The
  Crews room's landing is the Crews module, whose own
  state already survives inside the frame. Covering
  crew conversations means a record and a restore door
  on that surface, a job of its own.
- A remembered conversation whose screen is alive but
  buried under a different conversation the user stood
  in later opens fresh from the store: the conversation
  returns whole, but the buried screen's unsent text
  does not ride along (it stays in that screen, which
  the registry now points away from, in favor of the
  fresh screen). Bringing a specific buried instance
  forward is not something Android offers a door for;
  the bring-forward covers the just-left case, which is
  the round trip David named.
- The conversation screen is still its own activity
  (the 0.36.134 remainder). The room return reaches it
  by intent, as the cold start always did; folding it
  into the frame remains a release of its own.

## Gates

On the code head f9546f5 (ubuntu-server, private
CARGO_TARGET_DIR on the RAID, tree hash-verified:
1,942 files, key files sha256-matched): fmt exit 0;
clippy exit 0; cargo test --workspace 2,777 passed /
0 failed / 2 ignored across 191 suites (the reopen
decision's own table among them, unchanged); javac
exit 0, 614 classes; every standalone Java suite
passes, including the new RoomReturnPolicyTest
(4 checks) beside ShellPolicyTest (31),
BottomNavPolicyTest (27), ModeSwitchPolicyTest (14),
FailureTextTest (16), PrivilegeNoticePolicyTest (28),
and the OpeningGate, OpeningWatchdog, ServedStamp,
and AnswerVersionSwitch suites.

## Proof

Emulator proof on a fresh harness135 AVD (Pixel 6
profile, Android 14) with a proof APK built from the
gated tree (badging 0.36.135 / 126, permanent signer);
captures in app-captures/captures-0.36.135/ with the
full write-up in its evidence.txt. Onboarding was
walked with skips; the first conversation detoured
through the model step (the standing no-model road),
where the Qwen 3.5 0.8B was downloaded so conversations
could open directly after. Conversation A (Assistant,
thread t1798733526035) was opened and given an unsent
composer draft ("Unsent draft alpha"); leaving to Pros
and tapping Assistant restored the SAME MainActivity
instance (activity record d72d4f0 before and after)
with the draft intact and the run still Thinking.
Conversation B (Code, thread t1798734139576) was opened
from the Code home, which on first entry restored
nothing and borrowed nothing from the Assistant room;
given its own draft ("Unsent draft bravo"), leaving to
Crews and tapping Code restored the same instance
(a7db732) with the draft intact. Finally, from B,
Assistant restored A from the store (new record
1cf8372, A's message and finished reply state) while
B's instance stayed alive underneath, and the device's
own ui_settings.xml held last_thread_chat =
t1798733526035 and last_thread_code = t1798734139576:
two rooms, two different conversations, remembered at
the same time.
