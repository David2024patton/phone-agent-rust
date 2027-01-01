# DRIFT 0.36.145: Linux environment part E, the cache surface

The last release of the environment series. Parts A
to D gave the app an environment, a road to run it,
an approval surface, and a run surface; this release
gives every run reply its cache surface: the
per-request usage rows a run records, the cache pill
on the reply's stamp row, and the expansion card
behind it, shaped on the original app's cache
display and fed only by figures the door itself
reported.

## What landed

- Wire capture in core/16-cloud-brain. The shared
  Usage record gains cached_tokens,
  cache_write_tokens, and a cache_reported flag, and
  each of the four doors fills them its own way, the
  original's extraction rules:
  - Chat wire: the read figure is looked for in the
    details object (prompt_tokens_details, else
    input_tokens_details) under cached_tokens,
    cache_read_input_tokens, cache_read_tokens,
    cached_prompt_tokens, cached_tokens_count,
    prompt_cache_hit_tokens, then on the usage
    object under prompt_cache_hit_tokens,
    cache_read_input_tokens, cache_read_tokens,
    cached_tokens, cached_prompt_tokens,
    prompt_cached_tokens, cache_hit_tokens,
    cachedContentTokenCount. The write figure
    likewise under the cache_creation and
    cache_write names. Reported means a read figure
    was present at all, even a zero one.
  - Anthropic: the usage objects on message_start
    and message_delta fold into held counts, latest
    value per field, and the prompt total is
    composed the Anthropic way, uncached plus cache
    reads plus cache writes (the three never
    overlap). The ephemeral 5m and 1h creation
    buckets sum into the write count when the door
    itemizes them. A side effect worth naming: an
    Anthropic step's prompt count now includes its
    cache reads and writes, where before it carried
    the uncached input only, so the budget's token
    spend and the context sheet count the whole
    input the door processed. The pricing was
    already written for that shape (prices.rs
    subtracts the cached part from the prompt), so
    priced totals do not move.
  - Gemini: promptTokenCount already includes the
    cached part; cachedContentTokenCount rides
    beside it, and its presence alone marks the
    report. Writes read 0.
  - Responses: the read figure from
    input_tokens_details (cached_tokens, else
    cache_read_input_tokens), else the flat
    prompt_cache_hit_tokens; the write figure from
    the details or the flat cache_creation name.
  The stream usage JSON
  (nativeProviderStreamUsageJson) carries the three
  new fields, and StreamSession.usage_full exposes
  the whole record beside the triple.
- The Java chain: RemoteProvider parses the cache
  counts and the reported flag beside the token
  counts; ChatEngine snapshots them with the turn's
  in and out counts at both generate sites (a local
  turn leaves them zero and unreported);
  AgentDriver builds one usage object for both
  report shapes, adding cached, cache_write, and
  cache_reported when the door reported cache
  figures. The compaction report gains the usage
  object the step report always carried: until now
  a compaction's reported usage read as zeros in
  the core, an existing gap this closes on the way
  through.
- Outcomes: wire.rs Outcome and CompactionOutcome
  gain usage_cache_reported, the flag the rows key
  on.
- Per-request rows in core/07-agent-loop: a new
  usage_rows module (one job: the row type, its
  JSON shape, and the array read and write). The
  session records one row per request that reported
  a usage split, on every step report and on a
  compaction's ok path only (a failed compaction
  prices nothing today and records no row, the
  same trust rule). Each row is priced at record
  time through cost_for, the same catalog road the
  task budget prices with: read_cost is the cached
  reads at the read multiplier, input_cost the
  uncached input at the input price plus the
  writes at the write multiplier. The rows ride
  every action as usage_rows once any exist, ride
  the checkpoint, seed back on a resume through
  agent_jni's resume JSON and wire.rs ResumeInput,
  and AgentRunner copies them into the run record
  as usageRows beside the task budget block (the
  action's array first, the checkpoint's as the
  fallback). RunStore's shape comment names them.
- The surface: CacheUsage (pure Java, no Android
  imports) holds the summary math and the words,
  the original's rules: a row is valid only when
  it reported and its counts are consistent
  (positive input, cached inside it, writes inside
  what the reads left); the label is "Cache hit ·
  N%", "Cache missed", or "Cache unavailable", with
  " · partial" when unreported rows stand beside a
  rate; the percent is two-decimal HALF_UP with
  trailing zeros stripped, "100" only for a full
  cache, "<0.01" under a hundredth, and never a
  rounded-up 99.995 shown as a hundred (capped at
  99.99); money is "$0", "<$0.0001", or four
  decimals; one unpriced valid row makes its whole
  cost Unavailable. CacheFooter (runui) builds the
  pill and the card from those words: the big
  percent, "X of Y input tokens served from
  cache", a plain straight bar, the cost line with
  the original's estimated-reads note (hit and miss
  wordings), the unreported-count note, and one
  row per request with its own bar when the run
  made more than one request. While the record
  stands running, the pill speaks of the last
  completed request, the original's running shape.
  ChatLog renders the block on the reply's stamp
  row from MetaInfo.cacheRows; MainActivity feeds
  it on the restored path and places the block
  directly under a finished run's reply, ahead of
  the thoughts row, the original's position.
- The Usage screen's second gap line is reworded:
  run records now carry the rows and each reply
  shows its own; the screen does not total them
  yet. Totalling them there stays KG44's own work.

## Decisions and divergences

- The pill attaches to runs only. A run reply has
  a run record, and the record is where the rows
  live; a plain chat reply has no record and
  stores no per-request usage, so it shows no
  cache pill. Giving plain chat the pill means
  storing usage rows on chat turns too, a named
  remainder, not part of this release.
- The card's cost estimate does not apply the
  DeepSeek off-peak halving that estimate_at
  applies to the task budget total. The card shows
  the plain catalog estimate, the original's
  shape; the budget keeps its own rule. The two
  figures can differ for a DeepSeek door at
  off-peak hours, each honest under its own rule.
- The cost line prices in practice. The original
  shows Unavailable for doors its price table
  cannot price; this tree's price road prices
  every model somewhere (catalog, table, or the
  heuristic fallback), so a valid row's cost is an
  estimate, and Unavailable remains for the cases
  with nothing honest to show: no valid rows, or
  a row the record left unpriced. The line keeps
  the original's "est." prefix and its note.
- CrewChatActivity keeps its own renderer (the
  0.36.139 scope call), so crew replies show no
  cache pill in this release; their runs record
  rows the same way, and the surface can follow
  there later.
- Child and subagent sessions keep their own
  rows: each session accumulates the requests it
  made, and a child's rows land on the child's
  record through the same AgentRunner copy.
- The animation dressing stays the original's:
  no wavy activity line, no spring on the meter.
  The bar here is a straight fill, the chevron is
  the run row's own.
- Part D's usage capture: (filled at rebase time.)

## Gates

(filled at gate time.)

## Proof

(filled at proof time.)
