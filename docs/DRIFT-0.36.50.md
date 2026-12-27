# DRIFT 0.36.50: Workspace notes, the second memory system (KG30)

## What was ordered

Parity ledger KG30: "Two memory systems, not one: the
original's workspace notes have no equivalent in ours."
Record: MAPPING-LEDGER Part 4 row 10, NOT-YET. The
original keeps notes that live in the workspace itself,
as files the user can see and edit, distinct from the
saved memory store, and recalls them into runs that
work in that workspace. Build the notes store on the
workspace files, the note tools riding the workspace
tool family and its approvals shape, and recall of the
notes into a run's context for that workspace only.

## The original's shape (from its source)

The original's workspace-notes module
(tools/workspace/MemoryNotes.kt, with the
memory_write, memory_read, and memory_search tools
and the ConfigMemory config block):

- Core notes live at .harness/memory.md inside the
  workspace, hard capped at 8,000 chars. A load over
  the cap keeps the head and the tail around a
  "[truncated N chars of memory]" marker. A write
  appends (blank line separator) or replaces, and an
  over-cap write keeps the tail.
- Topic notes live at .harness/memory/<topic>.md,
  capped at 40,000 chars. A topic name is sanitized
  (lowercase, runs of characters outside [a-z0-9_-]
  fold to one dash, dashes trimmed, max 48 chars).
  Writes require the topic to already be canonical:
  a non-canonical topic is refused, never renamed.
  Reads are lenient and sanitize first.
- The config path also caps the core notes to 120
  lines (maxLines) and skips core files over 64,000
  bytes.
- Recall: for a run in the workspace, the core notes
  are always loaded into the system prompt, and the
  topic files are listed by name only. The agent
  pulls a topic body with the read and search tools
  when it needs one. The saved memory store
  (remember/recall) is a separate system; the
  original's universal recall also searches the
  workspace notes (see Honest gaps).

## What was built

The notes ride the existing workspace tool family
(core/25-tools-workspace), which already owns
workspace-root path safety, the approvals classes,
and the registry wiring. Three new one-job modules:

- notes.rs: the store. Topic sanitize and the strict
  write rule, core and topic relative paths, core
  load with the head and tail truncation marker,
  append and replace writes with the tail kept over
  the cap, the 120 line cap applied on core writes,
  note read, topic listing, and case-insensitive
  search returning "path:line: text" lines trimmed
  to 300 chars with a result cap. Every path goes
  through the family's workspace-root resolution, so
  a note can never land outside the workspace.
- notes_recall.rs: recall_block builds the standing
  "# Workspace notes (.harness/memory.md)" block:
  the core notes (line cap, then char cap) plus the
  topic file names only, never topic bodies. Empty
  when notes are off or the workspace has no notes.
- notes_tools.rs: the four tool runners
  (run_write, run_read, run_list, run_search), each
  returning the family's outcome shape with one
  notice line carrying the event name and a proof
  word only, never note content. Error wording
  mirrors the original, including "refused, not
  renamed" for a non-canonical topic write.

Four new tool specs join the family contract:
NoteWrite (world-acting class, so it asks under the
approval rungs like Write and Edit), and NoteRead,
NoteList, NoteSearch (read-only class). The family
now carries ten specs. Note tools also refuse at
dispatch when the notes switch is off, on top of the
family's per-tool toggles.

Recall wiring: the agent loop assembly gains a
"workspace_notes" standing part, capped by the new
ContextCaps.workspace_notes setting (class defaults:
local 500, free 2000, cloud 2000). It is standing
context, shed at step 3 of the shed order (after
perception and memory recall, before the playbook).
The shell prepares the block in nativeAgentBegin
only for begins that carry the workspace_tools flag,
rooted at the app's one workspace root, and passes
it in under the "workspace_notes" begin key. Chat
(Assistant) begins carry no workspace flag, so they
never receive notes. Executed note tools emit Beacon
pulses from the session under the event names
workspace_note_written, workspace_note_read,
workspace_note_listed, and workspace_note_searched,
and the recall prep logs one diag line with no note
content. The settings surface gains the four note
toggles on the existing workspace tools sheet,
through the same tool_toggle routes as the rest of
the family.

## Settings (nothing hard coded)

All in core/01-config: workspace_notes_enabled
(true), tool_workspace_note_write_enabled (false,
matching the family's other world-acting tools),
tool_workspace_note_read_enabled,
tool_workspace_note_list_enabled,
tool_workspace_note_search_enabled (all true),
workspace_notes_dir (".harness"),
workspace_notes_core_file ("memory.md"),
workspace_notes_topics_dir ("memory"),
workspace_notes_core_max_chars (8000),
workspace_notes_topic_max_chars (40000),
workspace_notes_core_max_lines (120),
workspace_notes_search_max_results (15),
workspace_notes_family_token_estimate (600), and
ContextCaps.workspace_notes. The workspace family
token estimate rises 900 to 1500 for the ten tool
family.

## Gates

Run on ubuntu-server against the identical committed
tree (see Honest gaps for why):

- cargo test --workspace: 1498 passed, 0 failed.
- cargo clippy --workspace --all-targets: exit 0
  (19 warnings, all pre-existing manifest lints).
- cargo fmt --check: exit 0.
- Full-tree javac (log read directly): exit 0,
  367 classes, warnings only.

## Server build and emulator proof

Release APK built on ubuntu-server from the
committed tree: 140,142,851 bytes (under the
146,800,640 feed cap), sha256
6870a867167aee2b9c4715be2f68f4ba6c375b353631280e1478faae4594ba58,
signer SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
(unchanged), all 8 native libraries in lib/arm64-v8a,
readelf sweep clean on all 8.

Proof on a fresh AVD (harness50, emulator-5760) with
a local stub provider door, dumpsys verified
versionCode 94, versionName 0.36.50 before captures:

- Write: a Code run ("please write the note in the
  workspace files") offered Glob, Read, NoteWrite,
  NoteRead, NoteList, NoteSearch and executed two
  NoteWrite calls. Tool results: "Notes updated
  (.harness/memory.md)." and "Notes updated
  (.harness/memory/deploys.md)." Files on disk:
  workspace/.harness/memory.md (34 bytes, "Friday
  deploys use the blue slot.") and
  workspace/.harness/memory/deploys.md (40 bytes,
  "Blue slot runbook: drain, swap, verify.").
  Captures 606, 607, 608.
- Recall: a new Code run in the same workspace sent
  a request whose body contained the core note text
  and the topic file name deploys.md, and did NOT
  contain the topic body. The diag log records
  "workspace_notes: notes recalled for a workspace
  run" and the standing context line naming
  workspace notes. Capture 609.
- Isolation: an Assistant (chat) run sent a request
  with no tools and no note text, no topic name, and
  no notes header anywhere in the body. Capture 610.
- Cross-workspace isolation is covered by unit
  tests in notes.rs and notes_recall.rs (two
  tempdir roots; notes written under one are absent
  from the other's recall block and search).

## Honest gaps

- The local VM cargo gates did not complete in this
  lane: the VM was under extreme contention from
  sibling lanes (load average about 43 on 1.5 shared
  CPUs; one local test run was killed, exit 143).
  The gates above were run green on ubuntu-server
  against the identical committed tree instead,
  matching prior lanes' server-tree practice. Local
  fmt apply ran clean, and the local javac gate ran
  green here (367 classes).
- Recall seam difference: the original loads core
  notes into its system prompt for workspace runs.
  Ours rides the prompt assembly as its own capped
  "workspace_notes" standing part via the begin key,
  only for begins carrying the workspace_tools flag.
  Same reach, different seam.
- The original's universal recall tool also searches
  the workspace notes. Ours does not: recall
  searches the saved memory store only, and
  NoteSearch covers the workspace notes. Recorded
  here as a deliberate seam difference, a possible
  follow-up, not silently dropped.
- The workspace family installs for a run when the
  user message names one of its talents (the
  family's shipped keyword shape) or the active Pro
  asks for it. A Code run whose first message names
  no file or workspace talent starts without the
  family, notes included, until a later message or
  tool call brings it in. That is the family's
  existing install rule, unchanged by this lane.
- The app has one workspace root today, so the
  "different context" isolation leg is proven
  against an Assistant run (no workspace flag) plus
  the two-root unit tests, not against a second
  on-device workspace.
- The first server APK build failed when the server
  root disk hit 100 percent full from sibling lane
  artifacts; the build succeeded after freeing this
  lane's own 8.0 GB server test target directory.
