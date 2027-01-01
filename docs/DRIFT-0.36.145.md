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

- Wire capture: part D's, landed in 0.36.144 (see
  the comparison under Decisions and divergences).
  This branch was first built against its own
  capture (u64 counts plus a cache_reported flag,
  with wide fallback name chains in the four
  parsers: many alias spellings in the details
  objects and flat on the usage object, Anthropic
  message_start and message_delta folding with the
  ephemeral creation buckets summed, Gemini's
  cachedContentTokenCount, Responses' input details
  with flat fallbacks). At the rebase onto part D
  that duplicate capture was dropped whole: the
  four parsers, the stream usage JSON, and
  RemoteProvider's parse are main's, unchanged, and
  the counts this release renders are the ones part
  D captured and stored. What this release adds at
  the wire is only the consumption: the rows, the
  compaction outcome's presence fact, and the
  compaction report's usage object, below.
- The Java chain: RemoteProvider parses the splits
  beside the token counts in part D's keyed-only
  form (each -1 when the door did not report it),
  and ChatEngine snapshots them with the turn's
  counts at both generate sites through part D's
  snapshotUsage (a local turn leaves them
  unreported). AgentDriver's compaction report
  gains the usage object the step report always
  carried, built by a helper in the step report's
  own keyed-only shape (the door's own total when
  it reported one, each split present only when
  reported): until now a compaction's reported
  usage read as zeros in the core, an existing gap
  this closes on the way through.
- Outcomes: the step Outcome carries part D's
  presence facts (usage_cached_reported and
  usage_cache_write_reported, Option counts beside
  the u64 counts), and CompactionOutcome gained
  the matching fact (usage_cached_reported,
  Option) in the same idiom, parsed from the
  report's usage object exactly as the step
  outcome's is. The rows key their reported flag
  on it (is_some() at both record sites).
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
- Part D's usage capture, the comparison this note
  waited for. What D stored (0.36.144, PR #141):
  core/16-cloud-brain's Usage carries cached_tokens,
  cache_write_tokens, and reasoning_tokens as Option
  counts (None means the door did not report the
  split, never a zero); the provider stream JSON
  carries each split only when reported
  (cachedTokens, cacheWriteTokens, reasoningTokens,
  keyed-only), RemoteProvider holds them as -1
  sentinels, and AgentDriver's step report carries
  each split only when reported, so wire.rs reads
  them back as presence facts (Option counts) beside
  the always-present u64 counts; the step records
  and the ChatStore reply records store the splits
  in those shapes. What this branch expected (built
  before D landed): u64 counts at every seam plus a
  cache_reported bool, its own parsers with wide
  fallback name chains, and rows keyed on the bool.
  What changed at the rebase: D's shape stands
  whole. The duplicate capture was dropped (the
  four parsers, stream.rs, provider_jni, and
  RemoteProvider's parse are main's unchanged);
  the usage rows record from the step outcome's
  presence facts instead of the bool; the
  compaction outcome gained the same presence fact
  and AgentDriver's compaction usage object is
  built in the step report's keyed-only shape; one
  session test's report JSON dropped its dead
  cache_reported key, since the cached key's
  presence now carries the fact. The row, pill, and
  card shapes did not change: they always read the
  stored rows, never the wire. Two honest
  narrowings against this branch's first build: a
  door that reports cache figures only under flat
  alias names outside the details objects (a bare
  prompt_cache_hit_tokens with no details object,
  say) reads as unreported under D's canonical
  extraction, where the dropped chains would have
  caught it; and the dropped capture's parser tests
  went with it (the surviving parser tests are D's,
  pinning the details-object reads and the
  reported-zero case). Widening D's extraction
  chains is a follow-up candidate for a later
  release, not a silent fold-in here.

## Gates

On the pre-rebase head (ubuntu-server, private
CARGO_TARGET_DIR on the RAID, tree hash-verified:
2,110 files, key files sha256-matched): cargo test
--workspace 2,851 passed / 0 failed / 2 ignored
(the 0.36.142 baseline was 2,842; the nine new
tests are the five parser cache tests (chat wire,
two Anthropic, Gemini, Responses), the three
usage_rows tests, and the session row-and-resume
test), clippy exit 0, fmt
exit 0, javac exit 0 with 647 classes (642 at
0.36.142; the five new ones are CacheUsage, its
Row and Summary, CacheFooter, and its click
listener), and all 14 standalone Java suites pass,
including the new CacheUsageTest (37 checks). One
flake on the way: pa-mcp-client's stub_roundtrip
test took a connection reset against its own
localhost stub while three lanes gated at once and
stopped the fail-fast run at 1,628 passed; the
test passes in isolation (4 passed) and the full
no-fail-fast pass above is clean, so it is
recorded here as a load flake, not a defect. Three
defects of this lane's own were caught and fixed
on the way: a session test's pinned pulse list
learned the row-recorded pulse, CacheUsage's
duplicated unavailable constant (the value is
VALUE_UNAVAILABLE now), and the new parser tests'
literal backslash-n stream endings, replaced with
real newlines.

Rebased tree (onto main 63570d4, part D landed;
ubuntu-server, private CARGO_TARGET_DIR on the
RAID, tree hash-verified: 2,164 files, key files
sha256-matched): the rebase touched session.rs,
wire.rs, the three Java usage carriers, and the
report builders, so the full gates re-ran. cargo
test --workspace 2,867 passed / 0 failed /
2 ignored (part D's 2,863 plus this release's
four surviving row and session tests), clippy
exit 0, fmt exit 0, javac exit 0 with 662 classes
(part D's 657 plus CacheUsage, its Row and
Summary, CacheFooter, and its click listener),
and all 18 standalone Java suites pass, part D's
set (ApprovalNoticePolicyTest, FailureGuidanceTest,
RunFactsTest, WritePreviewTest among them) plus
CacheUsageTest with its 37 checks.

## Proof

Emulator proof on AVD harness145 (Pixel 6, android-34,
x86_64) with a proof APK built from the gate tree
(153,590,169 bytes, permanent key). Three local stub
doors over adb reverse (the app refuses plain http to
non-loopback addresses): StubCache reports full cache
usage on the chat wire, StubPlain reports usage with
no cache fields, StubNone sends no usage object at
all. Full narrative in
app-captures/captures-0.36.145/evidence.txt.

David's PDF job ran three times against StubCache.
Every run's record reconciles exactly with the door's
usage table: 7 usage rows, input 149,770, cached
103,216. Run 1 (Package install switch still off):
pkg_install refused as not in the active tool set,
the first Bash hit the known x86_64 emulator linker
wall (the ARM exec proof stays owed to David's
phone, as in part B), the duplicate Bash refused by
the once-per-request rule, MakePdf produced the PDF
(5,268 bytes, verified on disk), and the reply showed
the pill "Cache hit · 68.92%" with the expansion card
carrying the big percent, the served-from-cache line,
"Cache-hit cost this turn: est. $0.0129", the
estimated-reads note, and all 7 per-request rows.
Run 2 (switch on): pkg_install executed and pandoc
landed on disk (bin/pandoc, 280,758,960 bytes, plus
its package record) - the healed missing-tool moment;
MakePdf was then refused by the shipped per-request
action cap of 3, a named setting raised to 8 on the
proof device only. Run 3 ran the full arc in one run
at that cap, PDF produced again, and its pill was
captured in the restored thread, proving the pill
renders from the stored record on reopen, not only
in the live finish path.

StubPlain's run stored 2 rows, both reported=false;
its pill reads "Cache unavailable" - usage arrived,
the cache split never did, and no number is invented.
StubNone's run stored no usageRows at all and its
reply shows no pill. Captures 00-14 in
app-captures/captures-0.36.145/, each read by the
builder before this was written.
