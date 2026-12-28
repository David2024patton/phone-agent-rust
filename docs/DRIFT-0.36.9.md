# DRIFT 0.36.9: parity batch 2 (placeholders, Chat home, chat search)

The second release of the parity campaign
(docs/PARITY-LEDGER.md). Batch 2 closes the four
remaining placeholders (P2 to P5), the Chat-mode
empty state (NG7), and chat search (NG8 with U3
as one surface). Seven items close; the ledger
goes from 94 open build items to 87. U1's
remainder stays open on purpose; see its section.

Proof is emulator captures 280 to 301 in
~/workspace/phone-agent-rust/app-captures/captures/,
each viewed before it is cited here. The drive
ran against the scripted stub provider on the
rig (the Custom endpoint door at localhost:8911),
the same stand-in earlier batches used.

## P2: Settings rows tell the truth

Lane study first: the five stale rows are
SlotActivity pages in SettingsActivity, and their
subjects are scattered or absent. Chat settings
has no single screen (instructions are per-Pal,
memory has its own row, image handling lives on
Models & providers, startup behavior does not
exist). Coding has no screen either (its pieces
live in Chat tools, Approvals, Eyes, and Hands,
with the agent behavior values shown read-only
in the Context & limits sheet). Live Mode is not
built at all. Background & notifications has no
settings keys of its own (the background pieces
are the Hands switches; notifications belong to
Android). Web search is the exception: the tool,
its switch, and its endpoint all live in Chat
tools already.

So the fix is honest labels, in the sweep's
spirit: the four screen-less rows keep their
titles, gain plain subtitles, and open pointer
pages that say what exists and where it lives,
badged "No phase in the plan" instead of a phase
that shipped. The Web search row opens
ToolsActivity directly, subtitle "Search switch
and endpoint, in Chat tools". Captures: 294 (the
Your assistant rows with the new subtitles), 295
(Chat settings page), 296 (Coding page), 297
(Live Mode page), 298 (Background & notifications
page), 300 (ToolsActivity after the Web search
tap, the Web reading card with the endpoint
field).

The 0.36.8 follow-up rides here: the Updates row
subtitle is computed from the configured feed
door (Core.nativeFeedUrl, a new JNI read of the
feed_url setting): a github host reads "Check
GitHub Releases for a newer build", any other
host reads "Check <host> for a newer build", and
an empty or unparseable value reads "Check for a
newer build". Capture 299 shows "Check
pulse.itak.live for a newer build".

One wording note, recorded not hidden: the
Coding pointer body says "Approvals holds the
permission rung"; the Settings row it points at
is titled "Approvals and blocked apps". The
pointer is understandable as written.

## P3: the Context & limits tabs save for real

The original's per-chat record (TaskRecord,
edited in its TaskSettingsSheet) carries pins,
a summary override, a context cutoff, and a
per-chat recovery store. Ours had the sheet's
shape with slot text where the Context and
Recovery controls belong.

What landed, following the original:

- ChatStore.ThreadData gains pins,
  summaryOverride, and contextAfterMs, saved
  with the thread in the palSnapshot pattern;
  older files read as the defaults.
- Pins ride the agent loop as a standing part:
  BeginInput gains the pins content field, the
  lead assembly appends "Pinned user
  instructions:" plus the pins last, the charge
  comes from the content, and under pressure the
  part sheds whole after memory recall and the
  playbook and before the skills index. Plain
  Chat appends the same block to its lead.
  Three session tests and a wire parse test pin
  the behavior.
- The summary override enters the model-facing
  history as a system message in our own
  compaction summary shape ("[Summary of earlier
  conversation]" plus the text, from
  compact.rs summary_message), placed where
  compaction places it: after the kept system
  messages, before the conversation. The
  context cutoff drops older messages from the
  model-facing history only; the transcript on
  disk is never touched. Resume begins are
  exempt: the checkpoint stays authoritative.
- The Context tab is real controls now: a
  Pinned instructions field (4,000 characters,
  the original's per-chat instructions cap), a
  Saved summary field (hint "No summary saved
  yet"), and a Remove older context switch with
  the original's subtext. Save changes writes
  all three to the thread; the cutoff is the
  latest user message's timestamp when the
  switch is on. Captures: 282 (the tab before
  saving), 283 (reopened after saving: pins and
  summary filled, the switch on). The save was
  also read back from the thread file on disk:
  pins, summaryOverride, and contextAfterMs
  equal to the first user message's tsMs.
- The Recovery tab drops the furniture that
  described machinery ours does not have: the
  copied resume prompt card, the retry-limit
  slot, the hard-coded continues count. In
  their place: the real Auto-continue switch,
  read from and saved to the approvals record
  (the same global setting as the Approvals
  screen; flipping it on the tab wrote
  approval_auto_continue true into settings.json
  during the proof), the line "Approval asks
  expire after 180 seconds." from the live
  record, an honest Resume card (checkpoint
  resume, no prompt text to edit), and the line
  "There is no per-task retry limit: each
  approval ask is decided on its own when it
  expires." Capture 284.

Recorded remainder, not claimed: the original's
per-chat recovery store (per-chat auto-continue
with a limit and an attempts count, a per-chat
resume prompt, automatic resume of interrupted
runs) does not exist in ours. Ours' auto-continue
is the global approval-ask mechanism and resume
is manual and checkpoint-based. P3 closes on the
honesty fix plus the real controls; the per-chat
store would be its own build, in the same family
as U1's remainder. The Limits tab keeps its
labeled slots; P3's text names only the Context
and Recovery tabs.

Two build notes. The pins charge and shed live
in session.rs rather than as a capped part
inside assembly.rs, so the Context tab's
assembly card does not list a pins row; the shed
order is observably the brief's (recall,
playbook, pins, skills index never shed). And
the sheet has always keyed itself to the newest
thread (ChatStore.list().get(0)) rather than
the thread on screen; that predates this batch,
both sheet callers (the QuickMenu and the
PlusSheet) open it without a thread in hand,
and it is left as found, recorded here so it is
a known behavior and not a silent one.

## P4: the voice road is honest

The Dictation card offered an "On this phone"
pill with a refusal behind it. The pill is gone.
The card now shows the single "Server door"
pill and the plain note: "On-device
transcription is not built yet, so it is not
offered as a choice. Dictation uses the server
door." A settings file already carrying the
on-device value still shows the honest refusal
line when dictation is used, and the voice gate
still refuses it. Capture 301.

## P5: 17-local-api says what it is

The crate's lib.rs and README claimed a config
setting that does not exist. Both now say
plainly: the crate is the Phase 15 placeholder,
an empty shell; no local API exists, no routes
are served, nothing listens on localhost, and
there is no switch for it in 01-config. No code
or behavior changed. The same false sentence in
PLAN.md's module map ("optional OpenAI-style
server on localhost, off by default, switch in
config") is corrected to match. Phase 15 itself
still waits for David's go, per the ledger.

## NG7: the Chat-mode empty state

HomeSurface renders the Chat branch when the
home mode is Chat: the active Pal's name as the
headline (else "What is on your mind?"), the
Pal's description as the subtitle (else "Pick a
starter below or just start typing."), and the
Pal's avatar in the hero spot (else David's
emblem). A Pal's starters replace the defaults
and SEND on tap; the four defaults (Explain,
brainstorm, write a message, think through)
PREFILL the composer and send nothing. The
starter block hides while the composer holds
text and returns when it clears, both branches.
The Code branch renders exactly as before.
Captures: 280 (fresh Chat home), 281 (after
tapping Explain: the composer holds "Explain
this to me simply: " and the cards are gone),
292 (a Pal active: its name, description, and
exactly its two starters), 293 (tapping a Pal
starter opened a chat with the text sent and
answered).

Deferred on purpose, recorded here: the
original's staggered entrance animation, the
keyboard-up chips row, and the wide-layout
side-by-side arrangement. Excluded as before:
the original's donation notice, Discord chip,
and agent-setup slot.

## NG8 and U3: chat search, one surface

The original matches in two modes over an FTS4
index: word mode (each query word must be a
prefix of a word in the text; the index is FTS4
"simple" tokenization) and a fuzzy Contains
mode, and its sidebar shows a Messages section
with highlighted snippets of about 180
characters.

Ours reproduces the semantics in the Rust
thread store, our database layer, rather than
porting the Room schema: app-core threads::search
folds case, tokenizes on non-alphanumerics,
requires every query token to prefix some word
(word mode) or the folded query to appear as a
substring (fuzzy), searches user and assistant
messages of the listed threads only, and
returns hits newest first, capped at 80. The
shell's ChatSearch carries the original's
snippet algorithm (180 characters, the window
anchored a third back from the first match,
ellipses where the window cuts) and its
highlight needles. The drawer's chat rows now
match on title only (the original's chat list
matches names; message text belongs to the
Messages section), and the Messages section
renders under the list in the live, grouped,
and archived views, with a mode chip ("Match
words" / "Contains text") shown while a query
is present. Tapping a hit opens the thread
scrolled to that message, highlighted.

Proof, all against seeded fixture threads:
285 (word mode "grad" hits both "graduation"
and "gradle" in the Messages section, "grad"
highlighted in each), 286 ("grad school" hits
only the chat whose message scatters both
tokens), 287 ("needle" near the end of a long
message: the snippet windows in with a leading
ellipsis and the match highlighted), 288
(tapping that hit opens the thread on the
message, highlighted), 289 (word mode "radle
build" finds nothing: no word starts with
"radle"), 290 (the same query in Contains text
mode hits "the gradle build failed again", the
substring highlighted), 291 (Contains text
"_under_" finds the literal special-character
message, no crash). Nine new store tests cover
the matching rules, the cap, and the exclusions.

Find-in-conversation stays a different surface:
the original's per-session search is not this
batch; ours' FindBar over the open chat's
bubbles is unchanged.

## U1: the remainder stays open, on purpose

The batch-1 record said making a Pal's tool set
restrictive reworks the keyword installs across
every family and is its own build. This cycle's
first read agrees, in detail: AgentRunner
installs families per keyword detection in the
user message (twelve families), the Pal's
resolved set is added on top, and agent_jni
installs each family only when its begin flag
and its enabled setting both say so. A
restrictive set means intersecting every one of
those install sites, plus the plain-chat loop,
with the Pal's resolved set, with a considered
rule for "all", "none", and no-Pal, and a
per-family proof matrix. That is not a tail on
this batch; U1 stays OPEN in the ledger with
its pointer, and nothing in this release claims
it.

## The onboarding sighting, again

Installing this build on the emulator and
launching it opened the Welcome screen, with
the app's data (provider, threads) starting
fresh: the standing sighting from DRIFT-0.36.5
and the 0.36.8 drives, still uninvestigated,
emulator-only. The drive re-ran onboarding
against the stub door and proceeded.

## Release numbers

- versionName 0.36.9, versionCode 53.
- APK 104,093,674 bytes, under the 104,857,600
  feed limit; sha256 of the published build
  b6332902343f5161d9b2cc5766f98dba6c70a40f6e618cf66ca8d408a4ae092e.
  The proof build and the release build are two
  invocations of the same tree at the same byte
  count; their packaging bytes differ, so their
  hashes differ. The published build itself was
  installed on the emulator after release and
  runs (capture 302: the Chat home with the
  proof Pal still active).
- Workspace tests 1,112 green (1,099 at 0.36.8;
  13 new: 9 search, 3 pins session, 1 pins wire
  parse). cargo fmt clean; clippy carries only
  the pre-existing manifest lint-inheritance
  notes.
- readelf sweep clean on all six libraries
  (NEEDED entries are siblings or Android system
  libraries only). Signer unchanged, SHA-256
  begins 175b1863. No-secret grep of the diff
  clean; no em dashes in new prose.
