# DRIFT 0.36.134: the static frame, modules in sockets

## What this release is

David's order of 2026-12-31 01:01 to 01:04 EST, in
his words: "It still feels like the bottom nav bar
is changing when I hit each button. That should be
called from 1 module. Bottom nav. The main app
should be static like frames. That pull the modules
into each window. Just like php." And: "Yes that's
being modular. Pulling modules into the sockets."
The same rule is written into the modular-build-
method skill v1.1.0 (references/socket-frame.md):
one static frame built once, shared parts mounted
once in their sockets, content modules pulled into
the content socket, and a rebuilt look-alike frame
counts as a rebuild even at the same size and place.
Geometry is not identity.

Base: main at 9c7d7e7 (0.36.133 records). Version
0.36.134, versionCode 125.

## The problem, read in the tree

0.36.131 made the bar's geometry identical on every
screen, but the hosting was never unified:

- HomeActivity built its own BottomNav inside its
  own shell (the home surface plus drawer).
- PalsActivity, CrewsActivity, and SettingsActivity
  were each a separate activity building its own
  shell and its own BottomNav instance.
- MainActivity (the conversation) built its own too.

Every bar tap that crossed screens therefore tore
the whole window down and rebuilt it, bar included.
The bars matched pixel for pixel and were still five
different bars. David felt the rebuild on his real
phone; the 0.36.131 emulator proof measured geometry
only, which is why it passed a law it had not met.

## What changed

The frame law, applied literally:

- New `AppShell`: the one static frame. Built once
  by its host, it owns a content socket (a
  FrameLayout) and the one BottomNav instance.
  Primary navigation swaps which destination sits
  in the socket; the shell is never recreated and
  the bar is never rebuilt during those switches.
  The bar only moves its active mark.
- New `DestinationModule`: the narrow socket
  contract. A destination hands the shell its
  section name and its root view, and is told
  onShow when it takes the socket and onHide when
  it leaves. Everything else stays the module's own
  business in its own files.
- New `ShellPolicy`: the pure decision half.
  Sections map to destinations (Assistant and Code
  are the home destination's two modes; Pros, Crews,
  Settings are their own); a tap inside the shell
  is a socket swap, a home landing, or no move;
  Back at a swapped-in destination returns home
  inside the frame. Pinned by ShellPolicyTest
  (31 checks).
- HomeActivity is the shell host (manifest now
  singleTop). Its existing home frame (workspace
  surface plus drawer) is the home destination,
  supplied to the shell as a ready view. Its mode
  segment, its bottomNavGoMode, and its launch
  duties are unchanged in behavior; the drawer's
  Settings door now swaps the Settings module into
  the socket instead of opening a window.
- `ProsModule`, `CrewsModule`, `SettingsModule`:
  the whole surfaces of the old Pals, Crews, and
  Settings activities, extracted unchanged in
  behavior into modules behind the socket contract.
  Their onResume refresh and onPause stop jobs ride
  onShow and onHide. Each module's view is built
  once, added to the socket once, and afterwards
  only its visibility changes, so scroll positions
  and in-progress state (including a half-typed
  Settings search) survive switches as left.
- PalsActivity, CrewsActivity, SettingsActivity
  remain as thin wrappers hosting the same modules
  for callers that open them directly (settings
  doors, the quick menu, the titled sign-in open).
  They build the same BottomNav module under the
  module, and own nothing else.
- BottomNav gains a SectionTapHandler: a host that
  owns every tap (the shell) gets each tap first
  and consumes it whole. Outside the frame, the
  bar's Pros, Crews, and Settings taps now route to
  HomeActivity with the section named (singleTop
  delivers it to the standing shell's onNewIntent,
  which swaps the socket in place); Assistant and
  Code keep the established go-home route. Nothing
  is finished on any route, so a conversation left
  behind keeps its unsent composer text and run
  state, as 0.36.131 promised.
- Arrival handling: a cold HomeActivity created
  with a swapped-in section named shows that module
  from the first frame, and the reopen-last-
  conversation step now runs only when the arrival
  section is a home section, so a named destination
  is never covered by a reopened chat.

## Named remainder: the conversation screen

MainActivity is not folded into the frame in this
release. It is a 3,000-line surface with its own
run machinery, composer, and in-flight state, and
folding it into the socket is a release of its own;
forcing it here would have risked exactly the state
losses the frame law exists to prevent. It stays
its own activity, stated plainly. What it does get:
its bar is the same BottomNav module (as before),
its Assistant and Code taps still switch the open
conversation's mode in place (0.36.131, untouched),
and its Pros, Crews, and Settings taps now route
into the standing frame instead of stacking
standalone destination windows. No fake continuity
is claimed for it: crossing between a conversation
and the frame is still a window change, and the
DRIFT for the release that folds the conversation
in will say so when it lands.

## Proof

- ShellPolicyTest 31 checks and BottomNavPolicyTest
  27 checks pass standalone; full gates on
  ubuntu-server (cargo test --workspace, clippy,
  fmt, javac) on the branch head.
- Emulator captures in
  app-captures/captures-0.36.134/: every primary
  destination, one capture caught mid-switch, and
  platform evidence (dumpsys activity and view
  hierarchy) that the shell activity and its bar
  view are the same instance across switches, not
  only matching pixels.
