# DRIFT 0.36.136: two different screens again

David's order, 2026-12-31 14:38 EST, with a screenshot
of a conversation filled with twelve stacked "Switched
to Code mode" / "Switched to Assistant mode" divider
lines: "I don't like the transition for code and
assistant. Lets go back to 2 different screens." And:
"When you are on pros and click code it goes to a new
screen."

This release reverses 0.36.131 (seamless mode
switching inside an open conversation) at David's
order. The static frame (0.36.134, which he called
perfect) and room memory (0.36.135) stay.

## What was wrong

Two things, both consequences of the 0.36.131 shape:

- A conversation could change its mode where it
  stood. Every flip wrote a divider message into the
  thread, and a testing session stacked them a dozen
  deep: the conversation read as a log of hat changes
  instead of a conversation.
- Assistant and Code were one home surface in two
  modes. Landing on the other mode rebuilt the
  surface in place (remove, build, add), so a tap on
  Code from Pros arrived as a freshly built screen:
  the "new screen" David named. One surface also
  meant one composer and one state shared by both
  rooms' home screens.

## What shipped

- Assistant and Code are two different screens, each
  its own destination in the frame. ShellPolicy maps
  the five bar sections onto five destinations; the
  0.36.134 home destination carrying two modes is
  gone. AppShell lands a home section by showing
  that room's own screen; Pros, Crews, and Settings
  swap in as modules exactly as before, and Back at
  a module still returns to the home screen the user
  last stood in.
- HomeActivity builds each room's screen once, in
  its own mode (HomeSurface.build names the mode
  instead of reading the stored one), and afterwards
  only its visibility changes. The stored home mode
  still records the room on show, so a cold start
  lands where the user left. A model pick rebuilds
  both built screens in their own slots so neither
  pill names a stale pick; room switches never
  rebuild.
- HomeSurface's live seams (composer input, lock
  face, dictation controller) are per room now. Two
  live surfaces made the old single statics wrong: a
  lock refresh or a microphone grant could land on
  the hidden room's surface. Each build registers
  its seams under its room; the host points the live
  set at the room on show (HomeSurface.activate).
- The in-conversation mode flip is removed whole:
  MainActivity.switchConversationMode, the stored
  divider write and its room-record bookkeeping,
  ModeSwitchPolicy (class and standalone suite),
  BottomNav's ModeTapHandler, and ChatLog.addDivider
  are all deleted. The conversation bar's Assistant
  and Code stops are plain navigation again, as on
  every other surface; a tap on the conversation's
  own room is no move. A conversation's mode is
  fixed at its creation: resolved from its record
  when it opens, and the pause settle still writes
  the creation mode once for a thread born on the
  screen, never a change after.
- Room memory (0.36.135) rides the new shape
  unchanged: a section-navigation landing on a room
  is a room entry (AppShell.showHomeScreen), Back
  landings restore nothing, and ReopenLast's room
  road, the per-room records, and the bring-forward
  shape are untouched.

## Stored dividers

Threads on David's phone carry mode_switch divider
entries from his 0.36.131 testing. They are left in
storage, untouched: no migration rewrites a thread
file. Every reader now treats the role as a
non-message: both history builders skip it (as they
already did, so it never reaches a model), and the
conversation renderer skips it too, so the lines no
longer show. The recognition moved from the deleted
ModeSwitchPolicy into ChatStore
(ChatStore.isModeSwitchDivider), because the role
word is a fact of the stored record now; ChatStore
needs the Android runtime, so the recognition is
pinned by the emulator proof's seeded thread rather
than a standalone JVM suite.

## What the proof caught

The first emulator run caught the arrival landing:
a fresh shell created with a module section named
(a conversation's bar tap on Pros) marked the bar
for Pros but left the home screen in the socket,
because the shell's constructor recorded the named
section as its current section and the landing call
then refused itself on the same-section guard. The
constructor now starts its bookkeeping on the home
screen actually in the socket and lands on the
named section as its last step, the pre-0.36.136
shape, and the host's compensating second call came
out, so the landing has exactly one road. The
before-fix capture is kept in
app-captures/captures-0.36.136/ beside the after-fix
set, and the fix is its own commit on the branch.

## Not in this release

- The Pros and Crews visual rebuild David called
  "AI slop" in the same message is a separate job
  after this one. This release touches their
  navigation correctness only, not their look.
- The conversation screen is still not a destination
  in the frame (the 0.36.134 named remainder stands):
  it stays a drill-in from a room, and its bar taps
  route to the standing shell by intent.
