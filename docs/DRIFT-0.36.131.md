# DRIFT 0.36.131: keep the split, make switching seamless

## What this release is

David's decision of 2026-12-30 21:26 EST, verbatim:
"Keep the split, make switching seamless." Asked why
Alpha83 carries an Assistant section and a Code section
when Muse combines them, he kept the split (Assistant
keeps its hands in its pockets; Code arms the workspace
tools, the run checks, and the work summary; each mode
carries its own prompt and defaults, which matters on
small on-device models) and ordered the friction gone:
switching between the two inside an open conversation
must cost nothing.

Base: main at 9db7a08 (0.36.130 records plus the
doc-reader study note). Version 0.36.131,
versionCode 122.

## Diagnosis: how mode is stored and switched today

Read from the code before anything was changed.

1. Mode is not one thing today; it is two. The home
   surface's mode is a single global preference,
   UiSettings.homeMode (MODE_CHAT / MODE_CODE in the
   "ui" prefs), switched by HomeActivity.setMode, which
   since 0.36.130 also rebuilds the visible surface.
   A conversation's mode is a different record: a
   thread is a Code thread when its id sits in the
   RunStore "codeThreads" array (RunStore.isCodeThread
   / markCodeThread). There was a mark but no unmark:
   the flag could only ever turn on.
2. The send path branches on that per-thread flag.
   MainActivity.isCodeSend() reads the activity's
   codeThread field, then the runner thread's RunStore
   flag; a Code send runs the agent (AgentRunner, the
   workspace tools behind the approvals ladder), a
   plain send runs ChatRunner (no tool families at
   all, per the 0.36.63 capability line). So "the
   mode governs the next turn" already had a single
   seam to flip: the per-thread flag.
3. What the bottom bar did inside an open conversation
   was the opposite of seamless. MainActivity attaches
   BottomNav with its mark set from the thread's Code
   flag, but BottomNav.onTap for the other mode decides
   GO_HOME, and BottomNav.goHome, the host not being
   HomeActivity, starts a new HomeActivity carrying the
   mode extras and pushes it over the chat. The user
   leaves the conversation to the home surface; the
   chat activity stays on the stack underneath (nothing
   is finished, so the composer text and run state do
   survive, and Back returns), but the thread on screen
   never changes mode. To actually continue the same
   conversation in the other mode there was no path at
   all: the thread's Code flag was set at creation
   (New Code chat, or a Code-mode home send) and never
   moved again.
4. The composer and scroll live entirely inside
   MainActivity's view tree (the input EditText and the
   ChatLog ScrollView). Nothing about a mode flip needs
   to touch them; the only reason a switch could lose
   unsent text or scroll today is that it navigated
   away instead of switching in place.

## The shape built

Per-conversation mode, flipped at the existing seam,
in place:

- RunStore.setCodeThread(ctx, id, boolean) joins
  markCodeThread: one write path that adds or removes
  the id in the codeThreads array. markCodeThread now
  delegates to it. Existing threads keep working
  untouched: a thread with the flag is Code, without
  it is Assistant, exactly as every read already
  assumed.
- BottomNav gains one seam: a ModeTapHandler a host
  may set. When set, a GO_HOME decision (a tap on the
  other mode's stop) is offered to the handler first;
  the handler answering true consumes the tap and the
  bar moves its own mark. Hosts that set no handler
  (HomeActivity, Pros, Crews, Settings) behave exactly
  as before.
- MainActivity sets the handler. Its
  switchConversationMode(toCode):
  - resolves the open thread (the runner's, else the
    agent runner's, else the one loaded at open). On a
    fresh chat with no thread yet, only the activity's
    codeThread flag flips and the bar's mark moves:
    there is no thread record to hold the flag or a
    divider. The first send then runs under the flipped
    flag through the same isCodeSend() branch, and the
    pause settle in onPause writes the flag into the
    thread's RunStore record once the thread exists
    (it writes only when the two disagree, which a
    flip on an existing thread never leaves behind,
    since that flip writes the record at the tap).
  - refuses while a reply or a run is in flight
    (busy, or the runner busy), with the plain status
    line "Finish or stop the current reply before
    switching modes." A mid-flight flip would change
    what isCodeSend() answers for the settling reply's
    own bookkeeping; the switch waits for the turn to
    settle instead. The tap is consumed either way, so
    the user is never bounced home by accident.
  - flips the RunStore flag and the activity's
    codeThread field, appends the divider to the
    thread, saves the thread, and renders the divider
    in place. The activity is not recreated, the
    message list is not rebuilt, the composer is never
    touched (its text, selection, and focus survive),
    and the scroll is left exactly where it was (the
    divider follows the live edge only when the user
    is already at the bottom, the ChatLog.addDivider
    rule).
  - the home surface's global mode is deliberately
    not changed: the split the user is standing in is
    this conversation's, and the next new chat still
    starts from the home mode as before.
- The divider is a stored thread message with the
  dedicated role "mode_switch" and the plain words
  "Switched to Code mode" or "Switched to Assistant
  mode" (ModeSwitchPolicy, pure, pinned by the
  standalone ModeSwitchPolicyTest suite). It renders
  as a centered muted line with a rule on each side,
  in place live and on thread restore alike. It is
  not a reply: MainActivity.renderThread keeps it out
  of the latest-reply and run-record positions, and
  both history builders (ChatRunner.buildHistory and
  AgentRunner.buildHistoryPairs) skip it, so it never
  reaches a model as a turn. The thread store round
  trips the role untouched (only its search index
  filters roles, to user and assistant, which is
  correct: a divider is not a searchable message).
- Safety is unchanged by construction. The switch
  writes one flag and one divider; it grants nothing,
  changes no rung, and touches no tool setting. The
  next turn reads the flag through the same
  isCodeSend() branch as always: Code turns run the
  agent with every tool call still governed by the
  approvals ladder and the BLOCKED floor, and
  Assistant turns run the plain chat path, which
  installs no workspace tools at all. Switching to
  Assistant therefore stops workspace tools from
  running for later turns in that conversation, and
  switching to Code exposes a turn to exactly the
  checks a born-Code thread's turns get.

## Scope addition: one bottom bar, never moving

David, 2026-12-30 21:31 EST, with screenshots from his
phone on 0.36.129: "Also the app bottom nav is not
working correctly. Its not keeping its [position] and
once you click code it switches back to the old bottom
nav bar etc. when you click on an option you should
never see the bottom nav move. It stays in place and
everything in the view should change." The addition
folds into this release, on the same surface.

His law, as built here:

1. One bottom bar: a single shared component and
   layout on every surface that shows it (home,
   conversation, Pros, Crews, Settings), same items,
   same order (Assistant, Code, Pros, Crews, Settings),
   same height, same label and icon treatment.
2. The bar never moves: a tap changes only the content
   above the bar and the active mark. No rebuild,
   re-layout, shift, or flicker of the bar itself,
   including across the in-place mode switch above.

What the code actually held, read before changing it:
the bar component was already single (BottomNav,
attached by all five surfaces, its order and decisions
in BottomNavPolicy since 0.36.130), and four of the
five hosts attach it identically, as the last child of
an unpadded vertical shell whose content takes the
weighted space above it. The one outlier was the
conversation screen: MainActivity added the bar inside
its content column, which carries PAD_ROOT (16 dp)
padding on all four sides, so the conversation's bar
rendered inset on both sides and floated above a
bottom pad, at different bounds and a different
baseline from the bar on home, Pros, Crews, and
Settings. Moving between a conversation and any other
surface visibly swapped the bar itself, which is the
defect family in David's screenshots. (His phone runs
0.36.129, whose bar also still carried the pre-0.36.130
shape; the geometry split is the part of the family
that survived into this tree, and the part this
release closes.)

The fix: MainActivity's layout is now the shared
shell shape. An unpadded vertical shell holds the
padded content column at weight 1 and the one
BottomNav under it, exactly as HomeActivity,
PalsActivity, CrewsActivity, and SettingsActivity
build theirs, so the bar's bounds are identical on
all five surfaces. The contract is written into
BottomNav's own header: a host attaches the bar in
the shell shape or does not get one, so the defect
cannot come back screen by screen. Nothing about the
bar rebuilds on navigation anywhere: a tap restyles
the active mark only (BottomNav.setActive touches
cell backgrounds, tints, and typefaces, never layout),
and the in-place mode switch does not touch the bar
beyond that mark.

Proof addition: the capture set gains two stops at
the same framing, Settings with the bar and Pros with
the bar, and the bar's pixel bounds in the two frames
are compared and reported, alongside the switch
sequence captures.

## Named settings

No new settings. The switch is a direct user action
on a visible control, not a behavior to gate, and
every value it uses (the two divider wordings) lives
in the pure ModeSwitchPolicy next to the decision it
belongs to, pinned by its test. Nothing is hard coded
in layout or activity code.

## Proof

Emulator proof on a dedicated AVD clone, captures in
app-captures/captures-0.36.131/: a conversation opened
in Assistant, one message sent; unsent text typed and
left in the composer; Code tapped on the bottom bar,
the same conversation still open, the unsent text
intact, Code the active mode; the composer cleared, a
message sent, the thread showing the divider and the
new reply under Code; Assistant tapped, the same
thread switched back.
