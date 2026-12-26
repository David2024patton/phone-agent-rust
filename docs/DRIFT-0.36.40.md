# DRIFT 0.36.40: Task-level budgets, part 2 of NG15
(cost enforcement, the ModelPrices port)

## NG15 closes with this release

Part 1 (0.36.31) shipped the token and minute budgets
and carried the cost fields in the budget record from
birth. Part 2 is this release: the cost side is
computed from real usage and enforced by the same
check, in the same order, with the same plain reason
shape as the token and time limits. The ledger row
flips CLOSED and the open count drops to 69 on this
branch's edit.

## The ModelPrices port (16-cloud-brain)

Two new files in `core/16-cloud-brain`:

- `prices_table.rs`: the original's static rate table
  (ModelPrices.kt), all 39 rows verbatim and in the
  original order, as named data, not code.
- `prices.rs`: the lookup and the math. `cost_for`
  walks the original's roads in the original order:
  local models first (the `local-model:` prefix or
  the caller's local signal; price zero), then the
  models.dev catalog (a hit needs both the input and
  the output price; cache prices come from the
  catalog's published cache prices divided by the
  input price, else the settings multipliers), then
  the static table (names normalized the original's
  way, first row whose prefix contains or is
  contained by the name wins), then the name
  heuristics. `estimate` splits uncached, cached,
  and cache-write input the original's way;
  `estimate_at` and `estimate_split` carry the
  DeepSeek off-peak half-price rule (weekends, and
  weekday hours outside 01:00-03:59 and 06:00-09:59
  UTC). The catalog facts gained the two cache price
  fields, parsed from `cost.cache_read` and
  `cost.cache_write`.

The heuristic rates and the default cache
multipliers are named settings in `core/01-config`
(`model_price_*`): cache read 0.25, cache write 1.0,
small 0.15/0.60, large 5.0/25.0, pro 1.5/6.0,
default 0.50/2.0 USD per 1M tokens. Table prices are
data in the table file, the way the original keeps
them.

## Wiring (07-agent-loop)

- The wire outcome gained the usage split the shell
  already reports (prompt, completion, cached,
  cache-write), on both the step report and the
  compaction report.
- The session stamps the serving provider and model
  at begin and loads the bundled catalog snapshot
  once. After each step report, `price_usage` prices
  the split through `cost_for` and `estimate_at`,
  logs the priced line (counts, per-1M rates, the
  road, the amount), emits the `task_cost_priced`
  pulse, and adds the amount to the task budget
  beside the token spend. A report with no split
  prices nothing: a lone total cannot be split
  honestly after the fact.
- Compaction reports price the same way when the
  call succeeded, matching the original, whose
  compaction usage lands in the same budget.
- The check order is unchanged (tokens, then cost,
  then time), so a reached cost limit pauses with
  "Estimated cost limit reached", the checkpoint
  carries the cost, and the resume pre-check reads
  the persisted cost before any new request is sent.
- The Context sheet's Limits note now says token,
  cost, and time limits are all enforced.

## The defect the proof run found, fixed in this release

The first emulator runs priced nothing: the report
reached the session with no usage split, so spend
fell back to the context-size estimate and cost
stayed $0.0000. Root cause, proven in layers: the
native stream session records the door's usage (a
Rust probe fed the stub's exact SSE bytes and got
the counts back), and RemoteProvider parses them,
but ChatEngine's step path (executeStep, the path
agent runs use) never snapshotted the provider's
counts into the lastTurn fields the step report
reads; the chat path (execute) does. The step path
now clears those fields at step start and snapshots
them in its done callback, mirroring the chat path.
Filed as dataset entry DA-2026-12-26-02, committed
and pushed in the same cycle.

## Emulator proof (harness40, versionCode 84)

Stub door on the host (adb reverse), model
stub/claude-opus-4, every reply reporting prompt
200000 / completion 20000, priced on the table road
at $15 in and $75 out per 1M, so one step costs
exactly $4.50:

- Cost limit $1.00 saved through the Context sheet
  Limits tab (thread record shows taskLimitCostUsd
  1). One message, one stub request, and the run
  paused: diag "task cost priced: 200000 prompt,
  20000 completion ... adds $4.500000", "task budget
  usage: 220000 tokens, $4.5000 cost", "the task
  budget paused the run: Estimated cost limit
  reached". The run record carries state paused,
  limits cost_usd 1, used_cost_usd 4.5,
  used_tokens 220000, reason "Estimated cost limit
  reached". The chat shows the Paused bar with
  Resume and Stop.
- Force-stop and relaunch: the Unfinished job
  dialog offers the run; on the next message the
  session resumed from the checkpoint seeded with
  the persisted totals ("already used 220000
  tokens, $4.5000") and paused again before sending
  a request ("the resumed task's budget is already
  reached ... the run pauses again before sending a
  request"). The stub log shows no new request.
- Limit raised to $100 and saved; a fresh run then
  priced its step the same way ($4.50 against the
  $100 limit) and completed with the stub's reply
  on screen, its record done with used_cost_usd
  4.5.

One proof note: raising the limit on the thread
does not rewrite a live paused session's captured
limits; the in-place Resume pre-check reads the
limits the task began with (that is the part 1
design: limits are per task, taken at begin). The
raised limit governs the next task begun on the
thread. The resumed run above was settled as
stopped by the second force-stop's launch sweep
before it could be resumed again, so the completion
leg ran as a fresh task under the raised limit
rather than as that same run resumed; the
persistence leg itself is proven by the checkpoint
resume at the $1 limit.

Proof environment note: another campaign lane's
emulator (harness41) came up on this lane's first
adb port (5740) minutes after harness40 did, and
the two devices cross-talked through the shared
port for the first proof attempt (screens changing
with no input from this lane). This lane moved
harness40 to port 5780 and redid the setup there;
the receipts in scratch/proof-0.36.40 are from the
5780 device unless a file name says otherwise.

## Honest gaps

- The session prices against the bundled catalog
  snapshot (setting catalog_snapshot_date,
  2026-12-20). The shell's refreshed feed catalog
  does not reach the agent loop, so a model whose
  price changed since the snapshot prices at the
  snapshot, the table, or the heuristics.
- Cache token counts are accepted on the wire
  (cached, cache_write) but the stream parsers and
  RemoteProvider do not surface them yet, so cached
  input is currently priced at the full input rate
  in practice. The pricing math handles the split
  the moment a door's counts arrive.
- There is no "Cost unavailable for this model"
  record reason: in this port every model prices
  somewhere (local zero, catalog, table, heuristic).
  The original's null price exists only for its
  ChatGPT subscription provider, which does not
  exist in ours (KG7 open).
- The original's reverse-contains table quirk is
  ported faithfully: a bare "gpt-4o" matches the
  gpt-4o-mini table row first when the catalog road
  misses, because "gpt-4o-mini" contains "gpt-4o".
  The catalog road prices it at real list prices
  when the model is published there.
- Subagents do not exist yet (KG19/KG26), so there
  is no subagent budget propagation; the limits
  note's "including subagents" wording is the
  original's, carried over from part 1.
