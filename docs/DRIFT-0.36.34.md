# DRIFT 0.36.34: NG18 part 1, the research and image substrates

## What was ordered

Parity ledger NG18 (Research and image nudges, hidden
mid-turn notes) splits in two, per the prep note at
parity-prep-2026-12-22.md, Gap 18. This release is part
(a): the substrates only. The per-turn SearchSourceBudget
equivalent in core/08-tools-chat, the chat search-depth
selection, and the image-frequency setting (per-chat with
DEFAULT inheriting the global setting) in core/01-config,
with their shell surfaces, proven by counters alone. The
hidden mid-turn notes (part b) and the post-answer nudges
(part c) land in 0.36.35, branched on top of this branch.
The NG18 ledger row stays OPEN with a part-1 note; the
open count does not change in this release.

## What was built

### The source budget (core/08-tools-chat)

New module `search_budget.rs`: `SearchSourceBudget`, one
per chat turn, built from the turn's depth and the
depth's minimum reads. Counting matches the original's
SearchBudget: `used` counts distinct result URLs claimed
this turn; `pages_read` counts distinct pages read. A
web_search result claims its URL as used and counts its
returned passage as a read; a read_url fetch that returns
content claims its page as a read (and as a claimed
source). Claiming the same URL twice counts once.
`owes_reading()` is the shared trigger shape: minReads
greater than 0, used greater than 0, pages_read below
minReads. `snapshot()` hands the counters out as one
JSON object ({depth, min_reads, used, pages_read}).

The budget is shared by handle (`SharedSearchBudget`,
an Arc of a Mutex) through `run_tool_with_budget`;
`run_tool` keeps its exact old behavior with no budget.
web_search claims every parsed result; read_url claims
only on a fetch that returned readable text, never on a
refusal or an error.

### Depth and minimums (core/01-config)

New settings, all named, none hard coded in the budget:

- `chat_search_depth` (global word, default "instant")
- `research_min_reads_deep` (2)
- `research_min_reads_deep_research` (5)
- `research_min_reads_max_research` (8)

New module `chat_experience.rs` owns the vocabularies
and resolutions: depth words normalize to instant, deep,
deep_research, or max_research (unknown is instant, so a
bad value can never invent a minimum); `research_min_reads`
reads the minimum from the named settings, 0 for every
other depth. ToolsConfig carries the same values into
the tools crate, mirroring the 01-config defaults, the
way every other chat tool value already travels.

### Image frequency (core/01-config and the shell)

New global setting `chat_image_frequency` (default
"sometimes"). `chat_experience::effective_image_frequency`
is the original's resolution: a per-chat pick of never,
sometimes, or always wins; a per-chat DEFAULT (ours: an
empty pick) inherits the global word; an unknown global
word resolves to the global default.

The shell surface: ChatStore thread records gain
`searchDepth` and `imageFrequency` fields (empty means
no pick of its own), persisted through the Rust thread
store verbatim and carried on its summaries, with
setSearchDepth and setImageFrequency setters in the
setThinking shape. The chat details sheet shows both
picks as rows that cycle on tap. AgentRunner's begin
JSON now carries `chat_turn` (true for a non-Code
thread), `search_depth` when the chat has a pick, and
`image_frequency` resolved (the chat's pick, or the
global word when the chat is on DEFAULT), plus a diag
line naming the resolution. nativeAgentConfigJson
carries the new globals so the shell reads the same
values the core holds.

### Registry wiring (app-core)

ChatToolsRegistry owns one budget per run, built by
`new_for_depth` from the begin's search_depth when one
rides, else the global setting. Its lookup runs the
budget-aware entry and, after every web_search or
read_url, writes the counters to the diagnostics line
("search budget: depth ..., used ..., pages_read ...,
min_reads ..."). That line is this release's counter
proof surface, and `budget_snapshot()` is the seam the
0.36.35 session checks read.

## Deliberate divergences

- Ours has no web_fetch or browser_read tool names.
  read_url is ours' web_fetch equivalent and is the
  budget's second consumer; the IMAGE_SOURCE_TOOLS set
  in 0.36.35 maps onto web_search and read_url for the
  same reason. The original's third member has no
  equivalent here yet.
- The per-chat DEFAULT word is an empty stored pick in
  ours, not the literal string "default" on disk. The
  resolution treats empty, "default", and any unknown
  per-chat word identically: inherit the global.

## Gates

To fill at build end.

## Proof

To fill at build end.
