# DRIFT 0.36.31: Task-level budgets, part 1 of NG15
(token and time, persisted across resume)

## NG15 closes in two parts

Ledger row NG15 ("Task-level budgets: cost, wall-clock,
cross-resume") is bigger than one release, exactly as
the prep note's size flag said. It closes in two parts:

- Part 1 is this release (0.36.31): the per-task token
  budget and minute (active time) budget, end to end:
  the limits record, the loop checks, the pause with a
  plain named reason, usage persisted in the checkpoint
  and the run record, and resume semantics that keep
  the spent totals.
- Part 2 is a later release: the cost budget. It needs
  the ModelPrices port (catalog price first, static
  rate table second, name heuristics third, local
  models priced 0) in 16-cloud-brain, and it builds on
  the budget record this release lays down.

The ledger row stays OPEN after this release, with a
note recording part 1; it closes when part 2 lands.
The open count line does not change in this release.

## The budget record, built for part 2 from birth

One record shape carries everything both parts need,
from `core/07-agent-loop/src/budget.rs`:

- `TaskLimits { tokens: u64, cost_usd: f64, minutes: u64 }`:
  the per-task limits. Zero means unlimited for each
  field, so the default record is budgets off. This is
  the original's `TaskLimits` (TaskControl.kt:25) with
  the same validation: tokens at or above 0, cost
  finite and at or above 0, minutes in
  0..=task_budget_max_minutes (the named settings cap,
  default 525,600, one year, the original's constant).
- `TaskBudget`: the shared counters for one task,
  seeded from a record and read back into one:
  used tokens, used cost in USD, accumulated active
  milliseconds, and the trip reason. `add(input,
  output, dollars)` takes the priced cost as an
  Option, the original's shape: part 1 passes None (no
  pricing port yet), so the token counter moves and
  the cost counter keeps whatever a resumed record
  already carried. The `check()` order and the three
  verbatim reasons are already the original's full
  set: "Token limit reached", then "Estimated cost
  limit reached", then "Time limit reached", each
  compared with >=. Part 2 only has to feed prices
  into `add`; no schema change, no record migration.

Elapsed is active run time, the original's rule:
prior segments' elapsed (seeded on resume) plus this
segment's time since the budget was built, never the
wall-clock age of the chat.

## Where the limits live and where they are set

The limits are per-task record fields, not global
settings, matching the original. The chat's thread
record (ChatStore) carries `taskLimitTokens`,
`taskLimitCostUsd`, and `taskLimitMinutes`, saved
before budgets existed as absent keys that load as 0.
The Context sheet's Limits tab, which until now
rendered the original's three fields as labeled
slots, now carries the real fields: "Total tokens",
"Estimated cost - USD", and "Active time - minutes",
under the original's intro ("Optional limits for the
whole task, including subagents. Leave blank for
unlimited.") and its note ("Pauses before the next
request or action. In-flight work may exceed a limit.
Cost uses catalog prices or estimated rates. Raise a
reached limit before resuming."). A field that is not
a positive number or blank refuses the save in a
plain popup with the original's validation words,
"Enter a positive number or leave blank.", and the
sheet stays open. One added note states the part 1
truth in plain words: token and time limits are
enforced now, and the cost limit is saved with the
task and takes effect when cost pricing lands. The
tab's Used line reads "Used: %s tokens - $%s - %s
min" from the run record's real budget record when
one exists, and names the pause reason under it when
the record carries one.

AgentRunner stamps the thread's limits onto the
begin call as `task_limits` only when at least one is
set; all zero stamps nothing, and the core reads the
run exactly as it did before budgets existed.

## The checks and the pause

The session holds one TaskBudget for the whole run.
Checks land at:

- the loop head, in `advance`, after a step's usage
  lands and before anything the reply asks for runs;
- the head of a tool batch, by that same loop-head
  check: tokens only land on model outcomes in this
  loop, so a usage event that crosses the limit on a
  tool-call step pauses before any call in that batch
  executes;
- the head of compaction, in `start_compaction_value`:
  a reached limit pauses instead of spending a summary
  call;
- resume, twice over: a fresh begin carrying a resume
  pre-checks the seeded budget and pauses again before
  sending any request when a limit already stands
  reached, and an in-place resume command after a
  budget pause pre-checks the same way.

A trip lands the run in the existing Paused state
with action "paused", the verbatim reason, the
tripping step's reply text when it carried one, and
the budget record. The shell's driver already parks
on a "paused" action, and AgentRunner copies the
budget record and the reason into the RunStore run
record (`taskBudget`, `taskBudgetReason`), so the
record shows the plain reason and the spent totals
after the run is gone.

## Persistence across resume

Every non-terminal action's checkpoint now carries
the `task_budget` record beside the step counts and
the tool ledger, through the same sealed checkpoint
store (14-memory) the run already resumes from.
app-core's `prepare_resume` reads the record back
into the resume object (`budget_used_tokens`,
`budget_used_cost_usd`, `budget_elapsed_ms`), and the
session seeds its budget from it. A fresh (non-resume)
run zeroes the counters, matching the original; an
older checkpoint with no budget record resumes with
zeroed budget usage. Usage is therefore persisted on
every action the loop emits, which covers the
original's on-commit writes; the original's extra
2,500 ms background tick exists here as the named
setting `task_usage_persist_interval_ms` (default
2,500) for the shell heartbeat, and this release's
proof does not depend on it because every step lands
an action and a checkpoint write.

## Reconciliation with David's standing rules

Stated plainly, per the lane order:

- Budgets in the original default OFF and are
  user-set per task. Ours match: every limit defaults
  to 0 (unlimited), the fields live on the per-chat
  record, and nothing runs with a budget the user did
  not set.
- A budget that trips ends the run segment with a
  plain named reason in its record. That is the
  original's behavior and the budget doing its job:
  the run lands in Paused, named, resumable, never
  silently killed. No hidden clock kills anything:
  the minute budget is a user-set limit checked
  between actions, and it is the only time-based stop
  this release adds.
- The existing per-turn token budget
  (`agent_turn_token_budget`, default 100,000) stays
  exactly as it was, its own named setting with its
  own finish behavior, separate from the task budget.
  When both stand, the task check runs first at the
  loop head, so a reached task limit pauses (resumable)
  rather than the per-turn rule finishing the run.
- Nothing hard coded: the validation cap and the
  persist interval are named settings
  (`task_budget_max_minutes`,
  `task_usage_persist_interval_ms`); the limits
  themselves are per-task data. Debugging, linting,
  and telemetry from birth: every usage add lands a
  trail line with the running totals, a trip lands a
  trail line naming the reason and the totals, and a
  trip emits the `task_budget_paused` pulse on the
  run's pulse channel, the same channel that feeds
  Beacon at https://pulse.itak.live/pulse.

## What this release is not

- No cost enforcement: no price lookup, no ModelPrices
  port, no "Cost unavailable for this model" record
  reason. The cost limit field is stored and carried,
  and the cost check is written and unit-tested
  against priced adds, but part 1 feeds it no prices,
  so a cost limit alone never pauses a run in this
  release. That is part 2.
- No subagent budget sharing to test against: this
  loop has no subagents yet (KG19/KG26). The budget
  object is the one shared counter set by design, so
  a future subagent path adds into the same record.
- The fallback/reroute path has no separate budget
  check of its own; a rerouted step returns through
  the same loop head, where the check stands.
- Live usage persists on action boundaries, not on a
  mid-step timer tick: a kill landing mid-step keeps
  the totals as of the last landed action, which is
  the same receipt the checkpoint resume already
  gives for steps and plan state.

## Defect found by the proof drive, fixed in this release

The first proof drive failed: a token limit of 100 saved
in the Limits tab (diag and thread file both confirmed
taskLimitTokens 100) was ignored by the next run, which
finished normally, and the thread file afterwards showed
the limits back at 0. Cause: two writers own the thread
record. The sheet edits it through its own ChatStore
load and save, while the send path hands
AgentRunner.start() the long-lived in-memory ThreadData
loaded when the chat opened. start() saved that stale
copy wholesale and built the begin from it, so the
begin carried no task_limits and the save clobbered
the sheet's values. Fix: start() refreshes the three
limit fields from a fresh ChatStore.load of the same
thread before the save and before buildBeginJson, so
the sheet stays the writer of record and the runner
reads the stored values at the moment they are
consumed. Dataset entry DA-2026-12-25-03. All drives
below ran on the rebuilt APK carrying this fix.

## Gates

Run on ubuntu-server against the identical tree (the
local VM OOM-killed the workspace test compile twice
under the parallel lane load; the server tree was
verified file-identical to the worktree by rsync
dry-run, and the Java fix was rsynced in before the
final run; PA_LLAMA_LIB_DIR pointed at the complete
host smoke-libs-24 set):

- cargo test --workspace (CARGO_BUILD_JOBS=2): exit 0,
  1,396 passed, 0 failed, 98 suites
  (test-0.36.31-server.log).
- cargo clippy --workspace --all-targets: exit 0,
  standing warnings only, none in the touched files.
- cargo fmt --all -- --check: exit 0.
- javac full tree (local, log read directly): exit 0,
  363 classes, 8 standing warnings, 0 errors
  (javac-0.36.31.log).

Server release build: APK 139,929,859 bytes,
versionCode 75, versionName 0.36.31, sha256
cf22c89e284ee3bab3141923d66f9d3e9facd958eb0ed81a5262edc74447ac44,
signer SHA-256 175b1863... unchanged. readelf sweep:
8 .so files, NEEDED entries are sibling libs plus
libm, libdl, libc only.

## Proof

Emulator harness31 on ubuntu-server (port 5630),
server-built branch APK installed, dumpsys confirmed
versionCode 75 / 0.36.31 before the drives. The model
door was the lane stub (scratch/stub_03631.py on the
server, reached through adb reverse on port 18227,
provider Stub27, model stub/file-model). Receipts on
the server in ~/proof-0.36.31 (runs-final.json,
diag-final.log, stub-log.jsonl, captures) and copied
to scratch/proof-0.36.31 locally.

1. Budget trip: with Total tokens set to 100 in the
   Limits tab, a run paused after its first step. The
   run record (r1798258405034-1) reads state "paused",
   taskBudget {limits tokens 100, used_tokens 802,
   reason "Token limit reached"}, taskBudgetReason
   "Token limit reached". A second thread repeated it
   (r1798258821252-1, used 778). The spent figure is
   the loop's own step spend accounting, the same
   number the per-turn budget uses.
2. Kill, relaunch, resume: the app was force-stopped
   with the paused record standing and relaunched;
   the record read back unchanged (used 802, reason
   standing). Resuming through the Unfinished job
   dialog and sending seeded the new begin from the
   checkpoint: diag "task budget in force: 100 tokens;
   already used 802 tokens, 229 ms active", and the
   run paused again before sending a request (the
   stub saw no new POST), new record r1798258517250-1
   carrying the same 802 and reason. After raising
   the limit to 100000 and resuming the second
   thread's paused run the same way, the begin seeded
   778 used, the run completed, and its final record
   (r1798258924863-1) shows used_tokens 1556, the
   carried 778 plus the new segment's spend, under
   limits tokens 100000.
3. Budgets off (default): with all three fields
   blank, a run completed normally (state "done",
   report landed, no budget reason, no "task budget
   in force" diag line). One honest wrinkle: the run
   record still carries a zeroed taskBudget snapshot
   copied from the checkpoint, limits all 0 and used
   0, because the checkpoint always carries the
   record for resume seeding. Behavior is untouched;
   the snapshot is inert data.

One detour, owned: during drive 2 an emulator tap hit
the paused run's Stop control and stopped that record;
the accumulation leg was re-proven cleanly on the
second thread as written above.
