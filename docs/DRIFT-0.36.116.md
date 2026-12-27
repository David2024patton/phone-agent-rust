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

Filled in at park time: gate counts, the server APK
checks (versionCode 159, signer, size against the
146,800,640 byte feed cap, readelf, strings sweep), and
the harness116 captures (bar on the chat screen with the
composer visible and uncovered, each section with the
bar present and its own section marked, and the
unsent-input switch drive). Anything the emulator
cannot complete is recorded here as PHONE-PROOF with
the exact remainder.
