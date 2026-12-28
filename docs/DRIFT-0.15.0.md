# Drift ledger: v0.15.0, Phase 5 the agent loop

Successor to docs/DRIFT-0.14.0.md. That file's record stands
as the Phase 4 record. This file records what 0.15.0 changed:
the agent loop landed (run lifecycle, the multi-step loop
with the honest empty registry, plan mode and dual planning,
context assembly, compaction under David's standing order),
plus an integration fix that outranked the new surface work:
the blank-list layout fault found by the screenshot walk of
our own app. The 1:1 mapping ledger (docs/MAPPING-LEDGER.md)
was updated in the same cycle; this file carries the shape
notes, the interpretations, the proof, and the honest
remainder.

## The blank-list fault (integration fix, found by the walk)

The screenshot walk of our own app (app-captures set,
captures 02, 03, 05, 23, 27) showed three list surfaces
rendering their frame with a blank middle: the onboarding
step pages, the Add provider preset list, and the model
picker's list. The content existed in the view tree and
measured at full height inside a host laid out at zero
height, so nothing painted and nothing could be tapped.

Root cause, one shared cause for all three: a bare `View`
used as a flexible spacer with LayoutParams(0, WRAP_CONTENT,
weight 1) inside a horizontal row. A content-less View's
default measure returns the full measure-spec size under
AT_MOST, so the spacer claimed the row's entire available
height; the row claimed the entire column it sat in; and
the weighted sibling sharing that column (the ScrollView
carrying the list) was starved to exactly zero height. The
weighted ScrollView pattern and SheetUi's wrap-content
window were innocent; they only looked guilty because the
spacer upstream ate the whole measure budget first.
Evidence, pre-fix, from dumpsys and uiautomator on the
emulator: onboarding pageHost height 0 with its page
measuring 996 by 1285 inside; the picker's options row
occupying everything below the header with the weight-1
ScrollView at 0; the Add provider header row at full height
with the subtitle, search, and preset list pushed below the
window and clipped.

The mechanism is deterministic AOSP measure behavior plus
LinearLayout weight distribution; nothing in the path is
emulator-, GPU-, or density-specific, so the same code on a
real phone should produce the same zero-height hosts.
Plausibly on-device too, not just an emulator quirk. It is
not device-verified either way (no real-phone run was
available this cycle), and no fresh-install onboarding had
been device-verified since the 0.10.0 rewrite, so it was
treated as guilty until verified innocent.

The fix lives at the shared root: SheetUi gains one spacer
factory, SheetUi.hSpacer (width 0 with weight 1, height
fixed at the named constant SPACER_H = 0, with the trap
named in its javadoc), and the three call sites
(ModelPickerSheet.optionsRow, AddProviderSheet.headerRow,
OnboardingActivity.setBottomBar) use it. Nothing else
changed at the sites; the spacer is invisible, so no
intended look changed. The other bare-View spacers in those
files already carried fixed dp heights and were left alone.

Before and after, in the app-captures set: before, captures
02, 03, 05, 23, 27 (blank middles). After, on the fixed
build in the same emulator: 60-picker-fixed.png (search,
tabs, three model rows, footer all render; a row tap fires
its callback, 60-picker-row-tap-result.png),
61-add-provider-fixed.png (subtitle, "Search 22 providers",
preset rows; tapping Custom endpoint opened the provider
form), 62-onboarding-fixed.png (fresh install after pm
clear: all three tier cards render; pageHost now measures
996 by 1982 where it was 0). Regression re-checks of the
sheets that already rendered: 64 (plus sheet), 65 (context
sheet), 66 (permissions sheet), all full.

The launch update prompt also left the stock light-grey
AlertDialog in this cycle: UpdatePrompt now builds on
SheetUi.cardSheet, the dark floating card the rest of the
app uses, with its behavior contract unchanged (exactly one
of Update now / Later runs; back press and scrim tap count
as Later). Its proof capture landed after the release
published: the emulator's installed build (versionCode 22,
carrying the new prompt code) checked the real feed, found
0.15.0, and showed the new shape unprompted:
63-update-prompt-fixed.png, the dark card with the release
notes and the accent Update now pill. No temporary feed or
debug entry point was used at any point.

## What shipped

The loop core (new crate code in core/07-agent-loop,
transport-free, the RouterSession pattern over JNI):

- AgentSession decides; the shell carries out its actions:
  call_model, compact, await_plan_approval, reroute,
  finished, failed, plus pause, resume, stop, and plan
  approve/reject commands. Run states: queued is folded
  into the begin path; running, waiting_approval, paused,
  done, failed, stopped are real and tested, including
  pause during a tool step, resume re-driving the held
  step, stop aborting an in-flight step, and a late report
  after stop settling as stopped.
- Step ceiling (agent_max_steps, 8), per-turn token budget
  (agent_turn_token_budget, 100000), and circle detection
  (agent_circle_threshold, 3 identical consecutive calls)
  end runs with plain-words reports, never silent cuts.
- Failure classes steer the next move: a door limit
  reroutes once, then fails plainly; a window overflow
  forces compaction and one retry; bad output retries once
  with a hidden nudge; a step-level tool error fails with
  its class named.
- The registry is the honest empty one (EmptyRegistry):
  every tool call is answered with the no-tools text and
  fed back, and the run renders it as a tool event with
  that result. Tool definitions reach the model in Phase 6
  with the real registry.
- Grouping: consecutive calls of the same tool fold into
  one box (chat_tool_call_grouping, default on), computed
  in the core and carried on the finished action.
- Plan mode: the session's planning phase produces plan
  steps with proof states (open, claimed, proven). The
  hollow-tick rule is enforced in the core: execution can
  claim a step but never prove it; only a prove with a
  named check sets proven. Plan approval parks the run in
  waiting_approval until the user answers.
- Wire normalization found by the live proof (below):
  tool calls are stored in the session in the nested
  OpenAI wire shape regardless of the shape a shell
  reports, because strict doors reject the flat shape when
  it is fed back in the history.

Context assembly (core/07-agent-loop assembly, caps in
core/01-config): per brain class (local, free, cloud), the
standing parts are charged against their caps in a named
shed order (perception, then memory recall, then the tool
family), the floor over the window refuses in plain words,
and the conversation budget is what remains after the
standing load and the answer reserve. The plan's chat-mode
standing figure holds: identity 400 plus environment 75
plus skills index 150 totals 625 on the local caps, and a
test pins it. The shell stores each run's assembly report
per thread, and the Context tab renders that report's own
numbers (loaded against cap per part, standing total,
conversation budget, window, shed entries named as shed).
The identity the assembly charges is the config's
agent_identity_core with the agent_armor_line appended
(the provenance armor of Phase 5 step 4).

Compaction, as implemented (David's standing order,
2026-12-19): when the conversation estimate passes
compaction_trigger_fraction (0.75) of the window, the
session splits the history (system lead and the newest
compaction_keep_recent_messages, 6, are never folded) and
asks for a summary with its own budget,
compaction_summary_max_tokens (512), a separate cap from
the answer's; the summary call can therefore never eat
the answer's room. A summary that comes back empty or cut
off at the length limit is judged incomplete and retried
once. A second incomplete summary takes the fallback: the
run records the compaction note ("Earlier conversation was
folded to make room. The oldest messages were dropped
after a summary could not be completed; the newest work is
untouched."), drops the oldest foldable messages, and
continues; the note rides the next action, so the shell
and the user see it. Compaction events and outcomes are
diagnostics lines and pulses (agent_compaction), and the
Recovery tab shows the thread's last compaction (when, the
outcome, the attempts) plus the standing rules read live
from the core config.

The shell (Java): AgentRunner and AgentDriver drive the
session through the JNI surface (nativeAgentBegin, Report,
ReportCompaction, Command, Assembly, End, plus
nativeAgentConfigJson for the settings facts); ChatEngine
gained executeStep (one direct step with tool plumbing)
and cancelStep. RunStore keeps run records per thread
(state, plan with proof states, tool events, groups,
verification, compaction outcome) and the Code thread
marks; App holds live runners per thread and sweeps
interrupted records on launch. The Code side of the home
is the run's home: New Code chat makes a code thread, the
Code list shows code threads with their run state on the
rows, and MainActivity renders run items (thoughts row,
plan steps with proof ticks, grouped tool rows, work
summary, verification card) live and restored. Plan mode
and dual planning are real switches in the quick menu;
dual picks are stored provider and model id pairs, set
from the Models & providers plan/execute card (tap sets
the target to the model chat currently runs, long-press
clears it; the picker's own sheet was not aimable at a
target without side effects on the global selection, so
the card does not open it). Plan mode's subtitle says
"Applies to Code runs": plain chat has no loop to plan.

Chat-run drift entries (docs/drift/06-chat-run.md),
disposition for this phase: entries 9 (work summary) and
10 (verification card) landed, driven by real run records.
Entry 13 (running status strip above the composer) landed
as the run bar with Pause, Resume, and Stop. Entry 14
(composer while running) landed in shape: the red Stop
button and the "Queue message" hint render while a run is
active; the queue behavior itself stays named (the ledger's
Message queue row). Entries 1 to 4 (approval card shapes):
the plan approval card landed in the run flow (plan steps,
Run / Do not run); the tool-approval variants (the file
write and command button sets) are Phase 7 machinery and
stay named. Entry 6 (thoughts row) landed for runs whose
record carries a thought, which today means local steps;
the remote thought signal is not reachable through the
engine yet (see Honest remainder). Entry 17 (the cache
pill while running) stays named: the bridge reports no
cache figures, so there is nothing honest to render.

## Live proof (Kilo door, from this VM)

A driver example (core/07-agent-loop/examples/kilo_live.rs)
ran a real AgentSession against the Kilo free door,
keyless, with one tool offered in the request body and the
registry empty. The trail, verbatim from the run:

    ACTION call_model
      trail: agent: context assembled for brain class free:
        standing load 230 of 256000 tokens, conversation
        budget 251674 tokens
      trail: agent: calling the model for step 1
        (executing, about 28 tokens of messages)
      step 1 report: ok=true tool_calls=1
        finish="tool_calls" text=""
    ACTION call_model
      trail: agent: tool call device_status resolved: no
        tool is connected, so the call got the honest
        no-tools answer
      trail: agent: calling the model for step 2
        (executing, about 97 tokens of messages)
      tool result fed back: No tools are connected yet, so
        this call could not be run. Answer with what you
        already know, and say plainly that the tool is not
        available if it matters.
      step 2 report: ok=true tool_calls=0 finish="stop"
        text="I attempted to run the device_status tool, but
        it is not available on this device, so I have no
        battery or storage information to report."
    ACTION finished
    FINISHED state="done", steps used: 2,
    verification: "Checks not run"

Two earlier attempts at the same run failed at step 2 with
door-side 400s (one routed provider rejected the flat
tool-call shape in the fed-back history, "missing field
function"; another rejected an empty function name). The
first failure is what produced the wire normalization
above; after it, the run completed as shown. The Kilo
auto router picks a different provider per request, so
door behavior varies run to run; the loop's own behavior
was identical in all three attempts.

## Honest remainder

- Nothing in 0.15.0 is device-verified yet. The run layer,
  the Code home, plan approval, and the fixed sheets are
  proven by tests, the javac and build gates, and the
  emulator captures named above (60 to 66, including the
  update prompt's new shape in 63). A run on David's phone
  is the remaining proof.
- Thoughts rows: the record's thought flag is set from the
  local bridge after local steps. RemoteProvider's thought
  signal is not reachable through ChatEngine today, so
  remote steps record no thought rather than inventing
  one.
- The compaction record's folded count is stored as 0
  (unknown): the action payload carries no count and the
  trail is drained by the JNI layer. Outcome, attempts,
  and the note are real.
- Stop on a local step lands at the step boundary; the
  local bridge has no mid-generation cut in this build.
  Remote steps can be cut through cancelStep.
- Rerouted steps return text only: the routed path drops
  tool plumbing to role and content pairs, so a rerouted
  step cannot itself call tools in this build.
- Dual planning picks are set by tap-to-current and
  long-press-to-clear on the plan/execute card, not through
  the picker sheet (reason above). Plan mode applies to
  Code runs only; the quick menu row says so.
- Subagent delegation (Phase 5 step 6) is not built; its
  ledger rows stay named NOT-YET. The message queue,
  steering, agent questions, and the floating task pill
  stay named in the ledger with their reasons.
- The session's window for a remote model with no catalog
  window is a stated assumption (8192, diag-logged when
  used), never a silent fact.
