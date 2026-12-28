# DRIFT 0.36.99: Usage and stats screen (KG44)

## What shipped

Parity item KG44, "Usage and stats screen absent", is
CLOSED in this branch with a part note: the screen is
built and every figure it shows is sourced from the
records the app already keeps, and the figures listed
under Honest gaps below cannot be sourced from those
records today and are shown on the screen as
unavailable, never as zeroes dressed as data. The
ledger count moves 55 to 54 on this branch's base
(f7ef1b3, the 0.36.53 head).

The original's shape, read from ui/stats/StatsScreen.kt
and ui/stats/StatsData.kt in the study clone: a period
picker (Today, 1 week, 1 month, Lifetime) over
local-calendar windows; a hero card with total tokens,
request and session counts, an estimated cost from the
ModelPrices list-price table, and a cache hit rate; an
AI code changes card (edits, lines added and removed);
a token breakdown (fresh input, output, cache reads,
cache writes); a by-model list sortable by tokens,
price, or requests; and a how-usage-is-counted card.
Its data is a per-request usage table (provider, model,
input, output, cached, cache write, request counts,
peak splits, each row dated) plus a code activity table.

Ours, in this release:

- core/30-usage-stats (new crate): the one read path.
  window.rs computes the original's local-calendar
  windows from the instant and the device UTC offset
  the shell passes in (this crate never reads a clock);
  aggregate.rs computes every figure from the gathered
  records; model.rs holds the input and output shapes.
  No new store, no duplicated record: the aggregation
  is a pure read over the existing thread and run
  records.
- core/01-config: the period lengths and the by-model
  cap are named settings: usage_stats_today_days (1),
  usage_stats_week_days (7), usage_stats_month_days
  (30), usage_stats_max_model_rows (20). A day count
  under 1 falls back to the original's length, never
  to an empty window.
- app-core usage_jni.rs: nativeUsageStatsJson. The
  shell gathers and passes one JSON document; the
  aggregation lives in the crate.
- UsageActivity (new): the period chips, the hero card
  (total tokens or Tokens unavailable, turns, sessions,
  agent runs, estimated cost or Unavailable, cache hit
  rate Unavailable), the activity breakdown (messages,
  turns, runs, steps, run time, total tokens), the
  by-model list, and the how-usage-is-counted card
  naming every gap. An empty period shows an honest
  empty state. The Settings Usage row now opens this
  screen instead of the slot page.
- The shell passes thread records reduced to identity
  fields plus message roles and timestamps. Message
  text is never gathered for this screen, and nothing
  about the screen leaves the device. Telemetry pulses
  (usage_stats_opened, usage_stats_period) carry event
  names only, never figures, through the app telemetry
  channel (Beacon, pulse.itak.live).

## Per-figure source map

| Figure | Source |
|---|---|
| Total tokens | Sum of taskBudget.used_tokens over run records started in the window |
| Estimated cost | Sum of taskBudget.used_cost_usd over the same records |
| Sessions | Distinct thread records with a message timestamped in the window (Lifetime: any message) |
| Turns | User-role messages timestamped in the window |
| Messages | All messages timestamped in the window |
| Agent runs | Run records started in the window |
| Steps | Sum of stepsUsed over those runs |
| Run time | Sum of durationMs over those runs |
| By-model rows | Thread records grouped by (providerId, modelId else modelFile); sessions, turns, and messages from the threads; tokens and cost joined from run records through threadId |

## Honest gaps (the part note on KG44)

- Input and output token split: run records carry one
  combined used_tokens total. The screen shows the
  split as unavailable. Closing this needs the run
  record to carry the split the provider reported.
- Cache reads, cache writes, cache hit rate, and peak
  splits: no record carries cached or peak token
  counts. Shown as unavailable.
- Provider request counts for plain chats: a plain
  chat turn persists no usage anywhere (the provider
  keeps only its last usage in memory). The screen
  counts turns and agent runs instead, and says so.
  Token and cost totals therefore cover agent runs
  only; when a window holds no budget-carrying run,
  the totals read Unavailable, not zero.
- AI code changes (edits, lines added and removed):
  tool records carry names and results but no line
  counts, so the original's code changes card has no
  sourced counterpart and is not faked; the counting
  card names the gap.
- By-model attribution: a run's tokens land on its
  thread's current provider and model fields, because
  messages and runs on this base carry no per-turn
  served-model stamp. The screen states this under the
  by-model list.
- Sort control: the original sorts by-model rows by
  tokens, price, or requests. Ours sorts by tokens
  then messages (price and request sorts would rank
  by figures that are partial or absent here).
- Undated activity (a message timestamp of 0) counts
  only in Lifetime, never in a dated period, matching
  the original's refusal to invent dates for older
  session totals.

## Deliberate differences

- The hero's second count is Turns, not Requests, for
  the reason in the gaps above.
- The breakdown card shows activity the original does
  not (steps, run time) because those are the run
  record fields our records actually carry.
- Windows are computed in the core from a UTC offset
  passed by the shell; the original reads the device
  zone directly. Across a daylight saving change
  inside a 30 day window the two can differ by an hour
  at the window edge.

## Gates and proof

Filled in at park time in the PR receipts comment and
the landing note: cargo test, clippy, fmt, javac
counts, the server APK numbers, and the emulator proof
on harness99 (seeded history figures matched against
the seeded records, plus the fresh-install empty
state). Whatever the emulator cannot prove stays
PHONE-PROOF here with exact end-test steps.

PHONE-PROOF remainder: on David's phone, open Settings,
tap Usage, and confirm (1) the figures for the current
week match the chats and agent runs on the phone,
(2) switching periods re-counts, and (3) a phone with
budget-carrying runs shows a token total and an
estimated cost. No other phone proof is owed for this
release.
