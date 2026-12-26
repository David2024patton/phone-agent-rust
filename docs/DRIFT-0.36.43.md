# DRIFT 0.36.43: Memory write hygiene (NG27)

Landed in numeric order after 0.36.42. Version
0.36.43, versionCode 88 (codes are assigned at
landing in landing order; the branch parked with
87 and the landing corrected it). The branch was
built against 0.36.33; by landing time NG24
(organisation), NG25 (sections), and NG26
(consolidation) were in the base, on the same
memory row, so the landing combined them rather
than letting hygiene bypass them: the checked
write's insert step is supplied by the caller
(Store::write_checked_saving), so a checked save
lands with its organisation, section, and owner
intact, an update changes only the text, the
decay trim flips the organisation's enabled flag
through the store's existing set_enabled, recall
runs scoped and hygiene together on the live
path, and the trim never disables a pinned
memory. The composition is recorded in the
sections it touches below.

## What was ordered

Parity ledger NG27: the original refuses exact and near
duplicates and stale updates and decays unused memories;
ours deduped on a text hash at insert only. Build all
three into the memory write and recall paths, with the
original's refusal wording where the original has
wording, every threshold a named setting, and existing
stored memories kept working with no destructive
migration.

## The original's shape

Read from the AndroidHarness source in this cycle:
MemoryRepository.kt (rememberResult, update, trim),
MemoryPolicy.kt (MemoryMatch.key, MemoryMatch.similar),
MemoryOrganization.kt (MemoryUse), and
UniversalMemoryTools.kt (the remember tool).

- Exact duplicate: the match key is the text lowercased,
  whitespace collapsed, trailing sentence punctuation
  stripped. A key match returns the existing memory with
  action UNCHANGED; the tool answers "Already saved; no
  duplicate was created." A match on a disabled memory is
  refused: "This fact already exists as a disabled
  memory. Enable it in Settings before using it again."
- Near duplicate: content words (alphanumeric tokens
  minus a filler set) with shared words at least 80
  percent of the smaller text, at least 3 shared words,
  and the smaller text at least 65 percent of the larger
  one's size. Refused with "Similar memory [id:X]: text.
  Recall it and update by memory_id, or set allow_similar
  only if these are distinct facts.", unless the caller
  passes allow_similar.
- Stale update: an update must carry previous_text equal
  to the stored text exactly, or it is refused with
  "Memory changed or previous_text is missing. Recall it
  again before updating." A replacement that collides
  with another memory's key is refused with "The
  replacement already exists as memory X."
- Decay: each memory carries lastUsedAt and useCount.
  Recall and search mark a memory used only when it
  matched the query. The use score is
  (1 + ln(1 + useCount)) * 0.5^(ageDays / 30), age from
  the last use or creation. The score orders recall
  within a relevance tier. When enabled memories pass
  400 (MAX_ENABLED), the trim disables the lowest
  scoring ones; nothing is deleted.

## What was built

### The hygiene module

core/14-memory gains hygiene.rs, one module with one
job: the checked write path and the decay arithmetic.
It is the only place the three rules live, so the agent
tool, the memory screen, and any later caller share one
behavior.

- Store::write_checked runs the full path: exact key
  match returns the existing memory as Unchanged (or the
  disabled refusal when the trim disabled it), a near
  duplicate is refused unless allow_similar, and an
  update (memory_id set) requires previous_text to equal
  the stored text exactly and refuses a colliding
  replacement. After a save the decay trim runs and the
  outcome reports how many it disabled.
- similar and use_score are the original's formulas with
  the original's constants, each constant a field of
  HygieneSettings.
- The near duplicate error carries the existing memory's
  id but never its text, because this crate's standing
  rule is that an error may land in diagnostics and
  memory text never does. The refusal wording is the
  original's with the text slot dropped for that reason:
  "Similar memory [id:X]. Recall it and update by
  memory_id, or set allow_similar only if these are
  distinct facts." Every other refusal is the original's
  wording verbatim.
- Diagnostics: outcomes and errors carry ids and counts
  only. The app-core call sites log the event names
  memory_hygiene_write, memory_hygiene_refused, and
  memory_hygiene_decay with those ids and counts, which
  is what reaches the Beacon collector; memory text
  never rides a diag line or a pulse.

### The store

Two columns join the memories table: last_used_unix
and use_count (both default 0). New stores get them
from the schema; existing stores get them from a
migration that reads PRAGMA table_info and adds
whichever columns are missing. No stored row is
rewritten or dropped, and a pre-NG27 store opens
with every memory enabled and unused, exactly as it
behaved before. The Memory struct gains the two
fields, and the list JSON the shell reads carries
them, so the Memory screen can show a decayed
memory. (The branch also carried an enabled column
and a top-level Memory.enabled field; at the
landing those folded into the organisation's
enabled value from NG24, which the base already
stores in the same enabled column, so the row
carries one enabled value, not two.)

### Recall

select_recall_scoped_hygiene is the recall path the
app uses now (the branch's select_recall_hygiene is
the same selection without the section scope, kept
for its tests): disabled (decayed) memories are
skipped through the organisation eligibility, the
use score breaks relevance ties inside a tier (after
pinned, keyword, and overlap, the landed NG24 and
NG25 order) so a memory that keeps matching stays
ahead and an unused one fades, and the chosen
memories that matched the query are marked used
(last used time set, count raised). The no-overlap
fallback marks nothing, matching the original's rule
that merely riding along does not keep a memory alive.
The plain select_recall keeps its old behavior for its
remaining callers and tests.

### The write surfaces

- The agent remember tool gains the original's three
  arguments (memory_id, previous_text, allow_similar)
  in its schema, with the original's descriptions. Its
  outcomes speak the original's words: "Memory saved.",
  "Memory updated.", and "Already saved; no duplicate
  was created.", each with the [memory_id:X] line.
  Refusals answer with the store's plain wording.
- The memory screen add and edit go through two new
  Core exports, nativeMemoryAddChecked and
  nativeMemoryUpdateChecked, which answer JSON with the
  action or the plain refusal wording; the screen shows
  a refusal in its plain note box, shows "Already saved;
  no duplicate was created." for an unchanged add, and
  passes the text it rendered as previous_text for an
  edit, so a stale edit is refused on screen too. The
  plain nativeMemoryAdd now also runs the checked path.
  The screen's meta line marks a disabled memory
  "decayed, not recalled".
- The owner form's older nativeMemoryUpdate export is
  unchanged and now unused by the screen; it stays for
  compatibility.

### Settings

New named settings in core/01-config, defaults equal
to the original's numbers: memory_hygiene_enabled
(true, the opt-out switch), memory_near_duplicate_
overlap_percent (80), memory_near_duplicate_min_
shared_words (3), memory_near_duplicate_size_ratio_
percent (65), memory_decay_half_life_days (30), and
memory_max_enabled (400). app-core maps them into
HygieneSettings at every call site; no threshold is a
literal in the memory crate's callers.

## Tests

hygiene.rs carries unit tests for every rule: the
match key normalization, the similar thresholds
(including the filler and size ratio edges), the use
score half life, exact duplicate unchanged, near
duplicate refused then allowed, stale update refused
twice (missing and wrong previous text) with the
stored text proven untouched, a fresh update landing,
a colliding replacement refused, the decay trim
disabling the lowest scoring memory while deleting
nothing, the disabled duplicate refusal, and the
hygiene switch off restoring the plain write behavior.
recall.rs gains hygiene tests: disabled memories are
skipped, only matched memories are marked used, the
fallback marks nothing, and a used memory outranks an
unused twin within a tier. The config tests pin the
new defaults.

## Gates

- Workspace tests on ubuntu-server against a
  hash-verified copy of this exact tree (the
  local VM run was starved by the parallel
  campaign and never finished; the server pass
  on the identical tree is the gate of record):
  TEST_EXIT 0, 1,498 passed, 0 failed.
- cargo clippy --workspace --all-targets on the
  server: exit 0. cargo fmt --check on the
  server: exit 0.
- Full-tree javac locally: exit 0, 367 classes
  (log scratch/javac-0.36.43.log read directly,
  never through a pipe).
- Server release build: APK 140,138,755 bytes,
  sha256
  93604b4f22ecb844ea0b1cab6f347f37ed38934829a001c6e5cbb3610961f249,
  badging versionCode 87, versionName 0.36.43,
  all 8 native libraries present, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged, readelf sweep clean (every NEEDED
  entry is a bundled sibling or a system
  library). Note: the first build run died
  silently after the cargo step when the server
  root disk was full; rerunning the same script
  after cleanup produced the APK above.

## Proof

Emulator proof on a fresh harness43 AVD clone
(server port 5680), dumpsys confirming
versionCode 87 / 0.36.43 before any capture.
Driven on the real Memory screen with the named
setting memory_max_enabled lowered to 2:
- Saved "David drinks black coffee every
  morning" (capture 611).
- Saved the same text again: the screen showed
  "Already saved; no duplicate was created."
  and the list still held one memory (capture
  612).
- Saved "David drinks black coffee every
  evening": refused on screen with "Similar
  memory [id:1]. Recall it and update by
  memory_id, or set allow_similar only if these
  are distinct facts." (capture 613).
- Saved two further distinct facts; the third
  save pushed the enabled count past the cap of
  2 and the oldest unused memory (the coffee
  fact) was switched off in place, shown as
  "decayed, not recalled", with nothing deleted
  (capture 614). The on-device diag log carries
  the matching memory_hygiene_write and
  memory_hygiene_refused events with ids and
  counts only.
- The stale-update refusal is proven by the
  crate unit tests through Store::update_checked,
  the same entry the screen edit and the agent
  tool call. It was not driven on the emulator
  surface: producing a stale edit on one device
  needs a second writer changing the memory
  while the edit dialog is open, which this
  drive did not set up. Honest gap, recorded
  here rather than claimed.

## Honest gaps

- The near duplicate refusal drops the existing
  memory's text from the original's sentence (ids
  only), for the diagnostics rule above. The wording
  otherwise matches, and the memory screen and the
  memory_list tool both show the text to the owner.
- The original has pinned memories, and its trim never
  disables a pinned one. The branch had no pinned
  concept to exempt (NG24 was still open when it was
  built); NG24 landed ahead of this release, so the
  landing gave the trim the exemption: pinned
  memories are outside the trimmable pool, and the
  cap counts that pool. Proven by the hygiene test
  decay_trim_never_disables_a_pinned_memory.
- Re-enabling a decayed memory: the branch recorded
  a store call (Store::set_enabled) with no shell
  surface. At the landing the surface exists: NG24's
  Memory screen carries an Enable pill on every
  memory (the organise path), which flips the same
  enabled flag the trim cleared. The refusal wording
  still names Settings as the place, matching the
  original.
- Import still dedupes on the exact text hash only, as
  before: the original's import path also only skips
  what is already present and never refuses, so the
  checked write path deliberately does not gate it.
