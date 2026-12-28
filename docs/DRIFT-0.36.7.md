# DRIFT 0.36.7: parity batch 1, the Pal cluster

The parity campaign opens. David's order of 2026-12-22:
close the gaps to parity with the original AndroidHarness
one for one, in the order docs/DRIFT-SWEEP-2026-12-22.md
lists them. docs/PARITY-LEDGER.md is the campaign's
ledger; this batch closes its first seven build items.

## Items closed

- NG1, knowledge retrieval with citation. A Pal carrying
  knowledge files offers the model a search_agent_knowledge
  tool in plain Chat, built at the original's fidelity:
  passages are 1,400-char windows stepped by 1,200, scored
  with the original's MemoryMatch relevance, top 6 hits,
  each hit headed "[file name, passage N of total;
  source_id=id]" so the model can cite the filename and
  passage number. A direct read mode (file_id plus a
  1-based passage) returns up to 4 passages. The search
  runs in the Rust core (core/15-pals knowledge and prompt
  modules) against the thread's Pal snapshot, and a small
  step loop in Chat (ChatAgentLoop) drives the tool calls;
  threads without agent tools keep the old single-generate
  path untouched.
- KG1, per-agent knowledge files. Files live on the Pal
  record: up to 8 per Pal, 32,000 chars each, 96,000 chars
  across the Pal. The editor adds them by pasting text or
  picking a text file.
- NG2, per-agent profile fields. The Pal record and the
  editor now carry the original's full field set: avatar
  (spark, study, write, research, idea, travel),
  description (240 chars), instructions (8,000), persona
  (2,000), model choice, thinking level with a custom
  values map, capabilities (web, images, github), memory
  mode (private, shared, off), shared history, starters
  (up to 4), knowledge files, and skill snapshots (up to
  6, 8,000 chars each, 24,000 across the Pal), every cap
  validated in the core at the original's limits.
- NG3, per-conversation agent snapshot. Every thread
  created from a Pal (row Start, or the active Pal on a
  new chat or Code thread) carries palSnapshot: the full
  profile JSON at creation time. The chat lead is built
  from the snapshot, memory mode off suppresses recall in
  that thread, the snapshot's thinking level drives the
  turn's thinking state, and later edits to the Pal never
  reach into a chat that already started.
- NG4, start chat with a chosen agent. Every Pal row,
  built-in and user, carries a Start button that creates
  a thread stamped with that Pal and opens it.
- NG5, Duplicate agent. The row menu's Duplicate makes a
  full copy with a fresh id and the name plus " (copy)",
  truncated at 60 chars, opened in the editor as an
  unsaved draft; saving it writes a Pal independent of
  the original.
- NG6, library cap and validation. The user library is
  capped at 24, enforced in the shell (New Pal disabled,
  Duplicate refused with a plain popup) and again in the
  core store as a backstop. Field caps are validated in
  the core with plain words reasons.

U1 moved but stays OPEN in the ledger: memory and skills
are registered tool families now, so palWantsMemory is
live (it was dead code) and palWantsSkills joins it, and
a Code run's approval rung now takes the run-time Pal's
effective strictness as its floor (the floor rule and the
Full access carve-out in strictness.rs). A Pal's tool set
is still additive rather than restrictive; making it
restrictive reworks the keyword install behavior across
every family and is its own build.

Also in this cycle, from UNREAD item 11: the
MAPPING-LEDGER tool-count arithmetic is corrected. The
github_file row had been counted as 1 tool instead of
its 8 registered names, so every running total from
0.17.0 on read 7 low. The chain now reads 42 after
0.17.0 and the true exposed total is 83.

## Proof (emulator, stub door, captures 264 to 269)

The stub door is a scripted local server on the rig
(port 8911, the existing Custom endpoint provider): a
request offering search_agent_knowledge gets a scripted
tool call; a request carrying the tool result gets a
final answer quoting the passage and its citation.

- 264, a Pal carrying a knowledge file answers in chat:
  Workshop Keeper (built in the new editor, knowledge
  added by paste) was started from its row, and the
  answer to "What is the workshop door code?" shows the
  retrieved passage and its citation "[workshop-notes.txt,
  passage 1]". The wire bodies saved beside the capture
  (264-drive1-wire-bodies.txt) show the lead system
  message carrying the agent block (knowledge listed by
  name and id only, no knowledge text in the lead), the
  tools array offering only search_agent_knowledge, and
  the tool message in the original's exact hit format.
- 265, the snapshot after an app restart: the app was
  force-stopped and relaunched, the thread reopened, and
  the follow-up "Where does the spare key hang?" ran the
  tool loop again from the stored snapshot and answered
  with the passage and citation. The stored thread
  record saved beside the capture
  (265-stored-thread.json) carries palSnapshot with the
  full profile, knowledge file included.
- 266 and 267, Duplicate: 266 shows the copy open in the
  editor as "Workshop Keeper (copy)" with every field
  carried over; the copy was renamed "Workshop Keeper
  Two" and saved, and 267 shows both Pals listed, the
  original untouched. The store holds two distinct ids,
  each with its own knowledge file.
- 268 and 269, the cap: the store was seeded to 24 user
  Pals (the two real ones plus 22 fillers, pushed as a
  fixture file). 268 shows "Yours: 24 of 24"; the New Pal
  button's enabled state in the capture XML is false.
  269 shows Duplicate at the cap refused with the plain
  popup "Your Pal library is full". The seeded store was
  restored to the two real Pals afterwards.

One defect was found and fixed during proof, before the
release build: a new Pal's capability switches started
unchecked in the editor, so a fresh Pal saved capabilities
as an empty list instead of the default web and images.
The switches now start from the holder defaults for a
new Pal. The Workshop Keeper record from the first proof
build still carries the empty list it was saved with;
the chat proofs do not depend on it (capabilities gate
no chat tool surface yet, below).

## Deliberate shape differences

- Knowledge import is text only (paste or a text file
  pick). The original also extracts PDF text; no PDF
  extractor exists in our tree, so a PDF pick is refused
  with a plain popup saying knowledge files are text for
  now.
- Capability toggles (web, images, github) are stored at
  full fidelity and shown in the editor. In the original
  they gate that agent's chat tools; our plain Chat has
  no web, image, or GitHub tools yet (those are separate
  sweep items further down), so there is no chat surface
  for them to gate in this batch. In Code runs the Pal
  tool set string remains the enforcement surface.
- Shared history is stored; the history tools it gates
  in the original do not exist in our Chat yet.
- Starters are stored and editable; the starter chips
  surface is a later sweep item (NG7).
- Thinking custom values are stored as a string to
  integer map and preserved untouched by the level
  chooser; the original stores string values. Levels
  off, low, medium, high map onto our thinking switch
  per thread (off forces thinking off; a level forces
  it on); the finer ladder is NG10's multi-release job.
- Char counts use Rust chars; the original counts
  UTF-16 units. They differ only on characters outside
  the basic multilingual plane.
- The relevance port drops the original's NFKC
  normalization (lowercase, whitespace collapse, and
  trailing punctuation strip are kept); token overlap
  behavior is identical for ordinary text.
- The cap counts the user's own Pals only. The three
  built-in Pals are ours-ahead extras and sit outside
  the 24, as the original's library is all user agents.
- The New Pal button at the cap is disabled but does
  not grey out visually; the refusal popup on the
  Duplicate path carries the plain words. Noted for a
  later polish pass.

## Gates

1,097 workspace tests passed, 0 failed (1,079 at
0.36.6; pa-pals went from 27 to 45). Clippy clean apart
from the pre-existing per-crate manifest lint notes;
fmt clean. Readelf sweep clean: every NEEDED entry is
a sibling or Android system library. Signer SHA-256
175b1863, unchanged. No-secret grep over the diff
clean; no em dashes in new prose. APK 104,060,906
bytes, 796,694 under the 104,857,600 limit.
versionCode 51, versionName 0.36.7.

Ledger after batch 1: 94 open build items of 115 rows.
