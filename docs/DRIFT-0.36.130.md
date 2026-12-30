# DRIFT 0.36.130: the bottom bar loses Chats, gains Crews, and its Assistant and Code stops actually switch

## What this release is

David's order of 2026-12-30 10:26 EST, from his phone
on 0.36.129, his words: "On the bottom nav bar let's
get rid of chats. Let's put a crew button on the left
side of the settings right after the pros and also
the chat and the code button doesn't actually work."

Three changes, one release. Base: main at feec981
(0.36.129 records). Version 0.36.130, versionCode 121.

## The bar's new shape

The bottom navigation bar (BottomNav) now carries
five stops in this order: Assistant, Code, Pros,
Crews, Settings.

- Chats is removed. The home surface itself is where
  conversations live, in its Assistant and Code modes;
  the Chats stop never navigated anywhere (see the
  diagnosis below), it only moved the highlight.
- Crews is new, immediately left of Settings, right
  after Pros. Its icon is the existing drawn ic_nodes
  glyph (connected nodes, the crew mesh), from the
  same drawn set as the other stops; no emoji. The
  Crews stop opens CrewsActivity, the existing crews
  list surface (Phase 22 step 2: every crew, its
  members, Open into the crew chat, Edit, Delete, New
  Crew), previously reached only from the Pros
  screen's Crews button. No new crews UI was built.
  CrewsActivity now also carries the bar, marked on
  Crews, in the same shell shape the Pros and
  Settings screens use, so the bar does not vanish
  when you land there.

The section order and the tap decisions are the pure
BottomNavPolicy's (no Android types), pinned by the
standalone JVM suite BottomNavPolicyTest (27 checks):
the exact order, no Chats anywhere, Crews between
Pros and Settings, a tap on the active section is no
move, Assistant and Code land on the home surface,
Pros, Crews, and Settings open their own activities,
unknown names never guess a move.

## The dead buttons: diagnosed cause

David's report that the Assistant (chat) and Code
stops "don't actually work" was diagnosed in the code
before anything was changed. The cause is in the
in-place path, the one that runs when the bar's host
already is HomeActivity, which is the surface the bar
was built around and the one a cold start lands on:

1. BottomNav.onTap routed Assistant and Code to
   BottomNav.goHome, which, for a HomeActivity host,
   calls HomeActivity.bottomNavGoMode(mode).
2. bottomNavGoMode calls setMode(newMode) only when
   the mode changes, and setMode rebuilt only the
   drawer contents (the mode segment, the primary
   button label, the conversation list body) and
   moved the bar's active mark. It never rebuilt the
   visible surface.
3. The visible surface is HomeSurface, built exactly
   once in buildUi. HomeSurface.build reads
   UiSettings.homeMode at build time, so the surface
   keeps rendering the mode it was built with until
   something rebuilds it. refreshSurface() exists for
   exactly that rebuild and is called by the model
   picker callback, but setMode never called it.
4. bottomNavGoMode then calls closeDrawer(), hiding
   the drawer, which was the only place anything had
   changed.

Net effect on the home screen: tapping Code or
Assistant changed no visible pixel except the bar's
own highlight. The mode change happened inside a
closed drawer, on a surface that was never rebuilt.
The buttons were wired; the switch they made was
invisible. That is the whole defect.

A contributing wrong note: HomeActivity's navSection
field defaulted to the Chats section on any arrival
without nav extras (every ordinary cold start), so
the bar opened marking Chats active while the
surface stood in Assistant or Code mode, and the bar
and the screen disagreed from the first frame.

The arrivals from other screens (a chat, Pros,
Settings) were not dead in the same way: goHome
pushes a fresh HomeActivity whose onCreate reads the
nav extras before buildUi, so those landed in the
named mode. The dead feel was the home surface
itself, which is where the bar is used most.

## The fix

- HomeActivity.setMode now calls refreshSurface()
  after rebuilding the drawer body, so every mode
  switch, from the bottom bar or from the drawer's
  own mode segment alike, rebuilds the visible
  surface in the new mode and lands on screen.
- HomeActivity derives its opening navSection from
  the resolved home mode (BottomNavPolicy
  .homeSectionForMode) whenever no valid section is
  named by the arrival intent, instead of defaulting
  to a fixed section. A stale or unknown section
  name in an intent is logged and falls back to the
  mode's section, never a crash and never a wrong
  mark.
- HomeActivity.bottomNavGoChats is deleted with the
  section it served; nothing references it.

## What did not change

- The drawer's own Chats and Projects list toggle in
  Code mode is a list filter inside the drawer, not
  the bottom bar's Chats stop; it is untouched.
- Navigation still finishes nothing: a section
  switch leaves the current activity on the stack,
  so unsent composer input and in-flight chat state
  survive, and Back returns to them.
- No new settings: the bar's shape carries no new
  configurable value. The order and decisions live in
  BottomNavPolicy's named table, not in layout code.

## Proof

Beyond the workspace gates, a proof build from the
gated tree was installed on a dedicated emulator
clone on the server and every stop on the bar was
tapped in turn, with a capture after each tap:
Assistant, Code, Pros, Crews, Settings. The captures
show Chats gone from the bar and the Assistant and
Code stops switching the surface (the two that were
dead). Captures live in
app-captures/captures-0.36.130/ and are named in the
landing note.
