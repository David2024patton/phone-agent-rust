# DRIFT 0.36.41: Memory sections and per-agent private memory (NG25)

## What was ordered

Parity ledger NG25: the original separates CHAT, CODE,
and SHARED and supports agent private memory; ours was
one flat pool. Build the sections with recall scoped by
mode, plus per-Pro private memory that only that Pro
recalls, with the shared pool working exactly as before
for existing memories.

## The original's shape

From the original AndroidHarness source
(data/MemoryPolicy.kt): MemorySection is CHAT, CODE,
SHARED, and fromStored defaults to SHARED, with the
code's own note that SHARED keeps existing memories
available after upgrading. MemoryAccess.enabled gates
CHAT and CODE behind their own settings switches under
the master memory switch; SHARED follows the master
alone. MemoryAccess.canRecall(from, target) allows the
same section, always allows SHARED, and allows the
other named section only when the matching cross
switch is on (chatRecallCodeMemory from CHAT,
codeRecallChatMemory from CODE). MemoryAccess.belongsTo
adds the owner rule: a memory with an agentId answers
only to that agent.

## What was built

### The section module

core/14-memory gains section.rs, one module with one
job: MemorySection (wire words, from_stored defaulting
to SHARED), SectionAccess (the five switches and the
enabled and can_recall rules, copied from
MemoryAccess), RecallScope (a viewer's section, agent
id, and access, with the visible check), and
checked_agent_id (trim, empty means the shared pool,
control characters refused, length capped by a named
setting). Telemetry event names for sectioned saves,
private saves, and scoped recall are named constants
in the module; the JNI layer emits them on its diag
channel with section names, owner presence, and counts
only, never memory text or agent id values.

### The store

Two additive columns, added by a pragma-checked
migration in the same shape as the NG24 organisation
migration on the parked 0.36.36 branch: section TEXT
NOT NULL DEFAULT 'SHARED' and agent_id TEXT. The
column names are this lane's alone and the migration
skips columns that already exist, so the two
migrations compose in either landing order and no
existing row is rewritten. Memory carries section and
agent_id. add keeps its signature and lands in SHARED
with no owner; add_sectioned and set_section are the
new writes. A test builds a pre-section database by
hand and proves the old row loads as SHARED with its
text intact, and that reopening is harmless.

### Recall

select_recall keeps its exact old behavior over the
whole pool; the plain chat seam and the agent begin
prep that ride it are unchanged. select_recall_scoped
applies the same ranking, newest-three fallback, and
cap rules inside the viewer's visible set, and selects
nothing when the viewer's own section is switched off.

### Settings

Eight named values in core/01-config, beside the other
memory settings: memory_chat_enabled and
memory_code_enabled (both on), the two cross-recall
switches (both off, the original's defaults), the
three section labels the Memory screen renders, and
memory_agent_id_max_chars (64).

### Wiring

Export entries carry section and agent_id with serde
defaults, so an export written before sections imports
into SHARED with no owner, and a new export restores
both. The remember tool gains optional section and
agent_id arguments. The agent run's MemoryRegistry
takes its default section and Pro from the begin's
optional memory_section and memory_agent_id keys;
absent keys keep the SHARED shared-pool behavior, and
its memory_list answers the run's scoped view. Three
new JNI exports: nativeMemoryAddSectioned,
nativeMemorySetSection, and
nativeMemoryRecallScopedJson; the list JSON rows carry
section and agent_id, plus the section labels.

### The Memory screen

Each row's meta line names its section label and, for
a private memory, the Pro it belongs to. The Add card
gains a section picker and an optional Pro id field
and saves through the sectioned seam. A Move pill per
row changes section and owner (an empty Pro id returns
the memory to the shared pool). A new Recall preview
card shows the exact block one section, or one Pro in
it, would recall for a typed topic.

## Honest gaps

- The chat and agent seams still recall through the
  flat select_recall. No begin or chat call names a
  mode section or a Pro today, so there was no honest
  value to scope them with; the scoped seam is built,
  tested, and driven from the Memory screen's Recall
  preview, and the begin keys exist for the run seam.
  Wiring a real mode or Pro through the shell is the
  landing coordinator's follow-up, most naturally with
  the Phase 21 Assistant and Code modes.
- The original's belongsTo also applies folder-agent
  limits (a folder limited to some agents shows its
  shared memories only to them). Folders are NG24,
  parked on release/0.36.36 and not in this branch's
  base, so that one clause is not reproduced here; it
  composes in RecallScope::visible when NG24 lands.
- The original's explicit cross-section lookup tool
  (lookup with its own refusal lines) is not built;
  cross recall here is the canRecall switch behavior
  inside scoped recall only.
- Section switches have no Settings screen rows yet;
  they are settings-file values like the other memory
  switches' backing values, read live at recall time.
- Emulator proof caught one display defect in this
  lane: a shared memory's row read "Private to null"
  because org.json hands back the word null for a JSON
  null through optString. Fixed in the build commit
  (agentOf checks isNull first) and re-verified on the
  emulator after the fix. The defect class already has
  a dataset archive entry
  (2026-12-25-android-optstring-json-null-coerces-to-text),
  so no new entry was filed.
