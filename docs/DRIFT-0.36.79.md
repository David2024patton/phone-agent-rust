# DRIFT 0.36.79: Loop extras (KG19)

## What shipped

Parity item KG19, "Loop extras absent: steering
messages between steps, side questions, subagents in
the loop, goals with a judge and auto-continue", is
CLOSED in this branch. The ledger count moves 55 to
54 on this branch's base (recomputed from the ledger
rows: 54 rows stand OPEN with the KG19 row closed).

The bundle was built in the ledger's order, one
module per extra, all in core/07-agent-loop, all
driven through the agent session's command channel
(the same JSON the shell sends over JNI), with every
value a named setting in core/01-config and every
decision on the session trail with `agent_*` pulses
(event names only, never content) for the Beacon
collector.

### 1. Steering (src/steering.rs)

The original (agent/Steering.kt, data/SteeringMode.kt):
messages sent while a run works queue under `steer-`
ids; the loop takes them at its next step, saves them
to the chat as typed, and shows the model a wrapped
copy marked as arriving mid-task. Ours matches:
SteeringQueue (bounded by loop_steering_max_queued,
oldest dropped and counted), SteeringMode from
loop_steering_mode ("auto" reads at the next step,
"after_task" holds for the next turn), the wrap
applied once (already-wrapped text passes through, so
live delivery and rebuilt history agree). Session:
the `steer` command queues, `steer_take` hands held
messages to the next turn, and call_model_payload
drains the queue in auto mode into the stored
messages, sending the wrapped form.

### 2. Side questions (src/side_question.rs)

The original (agent/SideQuestions.kt): a /btw
question replays the main loop's latest request
prefix, only read-only tools may run, a named
exclusion list keeps even read-only tools that act
outside the request out, pending main-task tool calls
close with a placeholder result, and the exchange is
never persisted. Ours matches on the loop's JSON
message shape: allows() gates on the registry's
ToolClass (ReadOnly and PhoneRead pass; NetworkRead
does not, a deliberate tightening noted below) plus
the original's exclusion list and the browser_ and
mcp__ prefixes; close_pending_calls fills missing
results with PENDING_RESULT; request_messages builds
prefix plus kept thread turns (loop_side_thread_max_turns)
plus the wrapped question. Session: `side_question`
builds the request and names the allowed and refused
tools; `side_answer` records the exchange in the
SideThread only. The stored chat messages are never
touched, by construction.

### 3. Subagents (src/subagent.rs)

The original (agent/SubagentRuns.kt, tools/
SubagentTools.kt, SubagentControlTools.kt): the task
tool delegates to a nested agent with its own
context; runs are named, may be background, are
capped by parallelism (2), and are steered by
subagent_status, subagent_wait, and subagent_stop
bound to the owning session. Ours: SubagentBook owns
the records, the parallelism cap
(loop_subagent_parallelism), the finished-run
retention (loop_subagent_keep_finished), stop flags,
delivery tracking for background results, and the
report() text at the original's caps. Session
commands: `subagent_spawn` answers a run_subagent
action with the delegate spec (or a plain refusal:
family off, empty prompt, duplicate id, or a spawn
from inside a subagent, which is refused outright);
`subagent_report` records activity steps and settles
outcomes, promoting the oldest queued run when a slot
frees; `subagent_status` and `subagent_stop` are
session-bound. A delegate runs as its own
AgentSession, so its tool calls go through the same
policy, tiers, standing answers, and the BLOCKED
floor as the parent's: the approvals ladder governs
every subagent the loop spawns, and nothing in this
module widens a permission.

### 4. Goals (src/goal.rs)

The original (agent/GoalJudge.kt): a goal keeps the
agent working turn after turn until a separate judge
check answers one JSON verdict (met, continue,
blocked, improve under keep-improving), with parts,
history, kickoff, and continuation messages. Ours
matches, under David's laws: the judge is a model
verdict, never a timer (this module reads no clock);
auto-continue is goal-driven, started only by a
continue or improve verdict; the only bound is the
goal's turn count (loop_goal_default_turn_limit 20,
loop_goal_max_turn_limit 100), a count the user can
raise with `goal_extend`, never a clock. Blocked
goals wait for the user and resume on their word.
Session commands: `goal_set` (answers the kickoff),
`goal_status`, `goal_pause`, `goal_resume`,
`goal_extend`, `goal_clear`, `goal_check_request`
(answers the judge prompt, the conversation, and the
tool refusal), and `goal_check` (parses the reply,
folds the verdict in, and answers goal_continue with
the saved continuation message, goal_met,
goal_blocked, or goal_limit).

### Shell wiring

- AgentRunner gains one raw door (sendExtra) and a
  method per extra (steer, takeSteering, sideQuestion,
  recordSideAnswer, spawnSubagent, subagentReport,
  subagentStatus, subagentStop, goalSet, goalStatus,
  goalCheckRequest, goalCheck, goalResume, goalClear),
  so a live run carries the same commands; the extras'
  actions are answered there and never injected into
  the model driver.
- LoopExtrasActivity (Settings row "Loop extras")
  opens its own session through nativeAgentBegin and
  drives every extra end to end, showing each action
  answer. The model calls a live run would make (the
  side answer, the delegate's result, the judge's
  verdict) are editable stub fields on that screen, so
  the bundle is exercisable with no model connected.

## Deliberate differences from the original

- Side questions: the original admits any tool its
  isReadOnly flag marks, including network reads. Ours
  admits the ReadOnly and PhoneRead classes only;
  NetworkRead is refused, because a network read
  carries data off the device and a side question is
  the wrong place for it. The refusal text is the
  original's.
- Subagent wait: the original's subagent_wait blocks
  up to 30 seconds. The transport-free core never
  blocks and never reads a clock, so status is the
  wait answer here: it returns the run's real state
  and result when finished. A shell that wants to wait
  polls status; nothing is ever claimed finished that
  is not.
- Subagent records live in the session's book, not a
  durable file: the original persists runs to disk and
  marks live ones interrupted on restart. The book has
  the same interrupt_all rule, but wiring it to a
  store file is not in this release; a process death
  loses the book. Recorded here as the known gap.
- The original's side context replays the exact last
  provider request (byte-identical prefix for the
  prompt cache). Ours rebuilds from the session's
  stored messages, which is the same content the loop
  sends, but provider cache warmth depends on the
  door, not on this core.
- Goal checks in the original can also run cold on a
  bounded transcript. Ours ships the cold system
  prompt and the judge prompt; the warm path is the
  one wired in the session.

## Gates

All green. Gate of record: this VM (local), run
against the exact shipped tree after the server's
test linker stalled for over 25 minutes under a
host load above 450 (the server run had already
compiled the whole workspace and passed the core
packages: pa-agent-loop lib 266 tests, pa-config,
and the KG19 integration file). Local results:

- cargo test --workspace: 1718 passed, 0 failed
  (109 test binaries). After cargo fmt, the two
  touched packages were retested: pa-agent-loop and
  pa-config, 357 passed, 0 failed.
- cargo clippy --workspace --all-targets: exit 0
  (pre-existing warnings only, none in the new
  modules).
- cargo fmt --check: clean after cargo fmt --all
  touched only this release's new files.
- Full-tree javac: exit 0, 0 errors, 390 classes.
- Server release build on ubuntu-server: APK
  142,129,488 bytes, sha256
  c3e0e7fcbe3473f5fa3bc83313edaf61dcae0ab91b80ddf741672e9eeb12a4db,
  versionCode 122, versionName 0.36.79, all 8 native
  libraries present, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  (unchanged), readelf sweep clean (every NEEDED
  entry is an in-APK library or a system libdl,
  libc, or libm).

## Proof (emulator)

AVD clone harness79 on ubuntu-server, port 6054
(free before use), fresh wipe. dumpsys verified
before captures: versionCode=122, versionName
0.36.79. Install: Success. The host was under
extreme load (400 to 770) the whole proof window;
system processes ANRed repeatedly and the app main
thread was verified idle in its looper by debuggerd
during one dialog (environmental, not an app
block). Home rendered, Settings showed the Loop
extras row, and the Loop extras screen opened a
core session (first action call_model). Each extra
was then driven against the screen's stub doors,
captures in app-captures/kg19-*:

- Steering: queue returned steering_queued (2
  waiting, mode auto); take returned steering with
  the trail "steering taken for the next turn: 2
  message(s)". Captures kg19-02, kg19-03.
- Side question: ask ran the side call and the
  screen recorded the stub answer: side_recorded,
  thread_turns 1, trail "side answer recorded in
  the side thread only". Capture kg19-04.
- Subagents: spawn plus stub report returned
  subagent_finished with the formatted report
  (Scout [stub-task-1]: completed, task and result
  lines, status completed). A duplicate spawn of
  the same task id was refused by name in the
  trail. Capture kg19-05.
- Goals: goal_set returned the kickoff text and
  "20 turn(s) allowed, judge checked after each
  turn"; BUILD JUDGE CHECK returned the full
  goal_check judge prompt naming the goal; the
  stub continue verdict returned goal_continue
  (auto-continue driven by the verdict, never a
  clock); the met verdict returned goal_met with
  its reason. Captures kg19-06, kg19-07, kg19-08,
  kg19-09.

PHONE-PROOF (what the emulator cannot prove, end
test on David's phone): (1) steering arriving
during a live model run on the chat screen, since
composer routing is the recorded remainder below;
(2) a real model answering a side question and a
real judge verdict on a live goal, since the
emulator ran the shipped stub doors with no model
downloaded; (3) a subagent delegate actually
executing its own session end to end. Steps: open
a chat, start a long task, send a second message
mid-run and confirm it lands as steering at the
next step; ask a /btw question and confirm the
answer returns without disturbing the task; spawn
a delegate from a task and read its report in the
parent trail; set a goal, let it run, and confirm
the judge verdicts drive continue and met with no
timer involved.

## Honest gaps

- The chat composer does not yet route a message
  sent during a live run to AgentRunner.steer, nor
  surface /btw and /goal in the composer: the doors
  exist on AgentRunner and the working surface is the
  Loop extras screen. Composer routing is surface
  work on the chat screen, not loop work, and is the
  recorded remainder of this bundle.
- Subagent execution itself (running the delegate's
  own session and feeding its steps back) is shell
  work: the core owns the book, the caps, and the
  verdicts; AgentRunner exposes the doors. The Loop
  extras screen proves the loop half against stub
  delegate results.
- The judge model call is likewise a shell door: the
  core builds the check and parses the verdict; the
  screen proves it against stub verdicts.
