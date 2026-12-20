# Drift ledger: v0.10.2, completion stage one

Successor to docs/DRIFT-0.10.1.md. That file's counts stand as
the 0.10.1 record (220 entries: 169 fixed, 16 partial, 12
closed by design, 14 deferred, 5 referred, 1 not applicable,
3 not fixed). This file records what completion stage one did
to every item that file left open, plus the new entries the
AndroidHarness source cross-check added, plus the 1:1 mapping
ledger David ordered. Per-entry detail stays in the lane files
under docs/drift/; the mapping ledger is
docs/MAPPING-LEDGER.md.

## Capture set finished (step 1)

The emulator walk added captures 41 to 56 in
harness-captures/captures/, each PNG with its uiautomator XML
where the screen allows:

- 41/42 Context tab (does not scroll), 43/44 Recovery tab
  (does not scroll), 45/46 Limits tab (nothing below the fold),
  47 Usage tab top with live numbers, 48/49 Usage scrolled to
  the bottom (identical; 48 is the bottom).
- 50 plus sheet with text in the composer.
- 51/52 Local models Explore scrolled (SmolLM2 360M full
  card, SmolLM2 135M, Recommendations section).
- 53 to 56 Add provider sheet as XML only at four scroll
  positions. Screencap returns 0 bytes on that sheet at every
  position (the app sets a secure flag); the XML is the
  record, and the list past the earlier cut-off is now on
  file.

## Closed in this stage

Context (drift/01-context.md):
- Entry 4: Context, Recovery, and Limits tabs are built in
  the reference's structure from captures 41, 43, 45. The
  Context tab's fields (Pinned instructions, Saved summary,
  Remove older context) are labeled Phase 9 slots inside the
  tab, not editable fields that save nowhere. The Recovery
  tab's controls (Auto-continue, Resume prompt, retry limit)
  are labeled Phase 5 slots. The Limits tab carries our real
  facts (context window from LocalProvider.CTX_TOKENS,
  longest reply from Core.nativeMaxTokens()) and renders the
  reference's editable task-limit fields as a Phase 5 slot,
  since no enforcing engine exists locally. Footer labels
  follow the captures per tab (Close, Save changes,
  Save changes, Done).
- Entry 16: the full Session Tokens grid ships: Fresh input
  tokens and Output tokens as estimates from cumulative
  input and reply characters divided by 4 (counters live in
  ChatEngine, covered by the extended estimation note),
  Requests as a real count of completed turns, Cached tokens
  (hits) as the honest 0 with its note, Cache hit rate as
  "Not reported", and an Estimated cost card stating the
  local fact ($0.0000, the model runs on this phone).
- Entry 24 (new, from their code): the context ring and its
  long-press popover exist only in Code conversations in
  their code. Recorded for the future Code and Chat surface
  split; not a defect in the merged surface we ship.

Home (drift/03-home.md):
- Entry 1: a real drawer, min(360 dp, screen minus a 56 dp
  scrim strip), 16 dp end corners, sliding over the home
  surface with a tappable scrim. Entry 2: the 07 workspace
  surface is built behind it (top bar with hamburger, model
  chip, thinking pill, folder, GitHub, and overflow slots;
  workspace selector; badge; headline and subtitle;
  suggestion grid that opens a chat with the text in the
  composer; a working composer). The donation banner and
  Discord link are the other product's content and stay out.
- Entry 3: the header's right control is now the collapse
  control that closes the drawer; the Settings shortcut left
  the header.
- Entry 10: archive is real end to end (archived flag in the
  Rust thread store, JNI, ChatStore), archived chats leave
  the main lists, the archived view lists them with
  unarchive and delete, the Code mode archive icon is bare,
  and the archived view works as their code does: a list
  swap under the same toggle row, with a back glyph while
  it shows.
- Entry 14: rows are pills in shape family with the
  reference, second line composes workspace name, Archived,
  and relative time with middle dots, relative labels match
  their formatRelativeTime (including "Yesterday" and the
  zero guard), the last-opened chat carries the selected
  fill, and each row has a "..." overflow (Open, Archive or
  Unarchive, Delete).
- Entries 17 and 23: scalloped blob tiles (the shared
  BlobDrawable family) on the Tools card and workspace
  groups; doors at 48 dp pinned at the drawer bottom.
- Re-verified inside the drawer and still closed: entries
  4, 5, 6, 7, 8, 9, 11, 12, 13, 15, 18, 19, 20, 21, 22.
- Code over captures, per David's follow-the-code rule, two
  capture readings are reversed and the code shape ships:
  chat rows are rounded rectangles (16 dp corners, 28 dp
  when selected), not full pills (entry 14), and the
  primary button is a 20 dp rounded rectangle at 56 dp,
  not a full pill (entry 6). Expanded Tools tiles are
  16 dp rounded rectangles (entries 19 to 21). The drift
  entries' capture text stands; this note is the ruling.

Local models (drift/05-local-models.md):
- Entry 10: both halves wired. Import file: system file
  pick, copy into the model folder, GGUF validation
  (UserModels.validateGguf), registration in the user
  models store, merged into the one catalog list the
  chooser and chat picker read, loadable through
  LocalProvider. From link: DownloadService gained an
  unknown-length mode (named sentinel BYTES_UNKNOWN); the
  transfer runs in the service with resume, progress, and
  the same diagnostics family, then validates and
  registers with the measured byte count. One honest
  caveat: the Rust downloader cannot complete an
  unknown-length download (its final check requires the
  expected byte count), so the unknown-length transfer is
  Java in the service, mirroring the core's named
  settings. Failures (bad link, HTTP error, non-GGUF)
  refuse in plain words and register nothing.
- Entry 15: the device subtitle is three dot-separated
  facts: build device name (Build.DEVICE), total memory
  to one decimal, and a chip class from a named mapping
  in core/01-config (chip_class_by_soc, keyed by
  Build.SOC_MODEL) carried through the chooser JSON.
  Unknown SoC omits the third fact; nothing is guessed.

Picker and sheets (drift/07-sheets.md):
- Entry C4: verified already matching the capture (52 dp,
  outline only, transparent interior); no change needed.
  Closed by verification.
- Entry A6: the Schedule row follows the composer exactly
  as capture 50 and their code show: empty composer,
  container disabled with "Write a message first"; text
  present, enabled at full brightness with no subtitle,
  opening the Phase 6 slot. The invented subtitle variant
  is gone.
- Entry A8 (new, from their code): the plus menu's Live
  Mode row is added after Auto send, subtitle
  "Experimental", as a Phase 13 slot matching the
  Settings row's wording.
- Entry A10 (new, from their code): tapping Auto send now
  dismisses the plus sheet first, then flips the setting,
  and the ON/OFF state text carries the accent color when
  on.

Chat (drift/06-chat-run.md), entry by entry:
- Entry 12: CLOSED for real. Replies render inline code
  chips and fenced code block cards (header word, Copy
  code, monospace) via ReplySegments and CodeBlockView,
  rich at completion and on restored threads, plain while
  streaming, plain-text fallback for an unclosed fence.
- Entries 1, 2, 3, 4: the ApprovalCard primitive is built
  in runui/ (both button variants, both preview shapes)
  and shown as a labeled shape preview in the Phase 5, 6,
  and 7 slot surfaces. Behavior stays Phase 7.
- Entry 5: the approval notification vocabulary is
  recorded as spec in the entry. Behavior stays Phase 7.
- Entry 6: the ThoughtsRow primitive is built and shown
  in the same previews. Behavior stays Phase 5.
- Entry 9: the WorkSummaryCard primitive is built and
  shown. Behavior stays Phase 5 and 6.
- Entry 10: the VerificationCard primitive is built and
  shown. Behavior stays Phase 5 and 6.
- Entries 7, 8, 11, 17, 18: spec only, no primitive built
  this stage (the four named components were the stage's
  scope). Owners: Phase 6 (7, 8, 11), Phase 5 and 6 (17),
  Phase 5 (18).
- Entry 13: the (a) half closed in 0.10.1; the
  "Waiting for your approval" wording is slot vocabulary
  for Phase 5 and 7.
- Entries 14, 15, 19, 20: closed in 0.10.1, unchanged.

Settings (drift/02-settings.md):
- Entry S31: CLOSED. BlobDrawable draws a true wavy blob
  (Catmull-Rom through 8 anchors, deterministic per row),
  filled from the named palette (pale pink for Your
  assistant and Device & privacy, pale blue otherwise,
  dark navy glyph). The grouped-block and header half was
  already in place from 0.10.1. Note: the tiles now keep
  the reference's pale fills on our dark group block, per
  the captures, replacing 0.10.1's dark muted tile values.

## The 1:1 mapping ledger

docs/MAPPING-LEDGER.md is new, built from
rust-harness-scope/feature-map.md (their breakdown),
architecture-plan.md (the 18-crate grid), and
HARNESS-PLAN.md (our phases). Counts from its own rows:

- Features (feature-map sections 1 and 3): 206 total,
  21 present, 42 labeled slots, 143 not yet, 0
  unclassified. Every not-yet row names its owning phase,
  or says "no phase in the plan" where HARNESS-PLAN has
  none (Caveman, backups, MCP, CodeGraph, SSH workspaces,
  wireless ADB, root, desktop controls, Harness Canvas,
  the GPU runtime package). Nothing was assigned an
  invented phase.
- Modules and crates: 75 rows, 22 mapped to our
  structure, 53 not yet. The two breakdowns overlap in
  job, so some jobs are counted twice; the ledger says
  so in place. Deliberate divergences are recorded there
  (crate numbering by job not name, their data/ package
  mapping to a split, their router/ package not being
  our Phase 2 router, the editor structure, the
  AlphaAide mark instead of their monogram, the
  secret-redactor and net-guard crates not yet present).
- Tools: the feature map's printed list names 106 tools,
  not 107 (its Automations and reminders group claims 9
  names and prints 8; the discrepancy is flagged in the
  ledger). 0 present, 0 slot, 106 not yet, each with its
  owning phase. No tool is marked present: there is no
  agent loop or tool registry in the build yet.
- One ledger row is already stale in our favor: it says
  archive opens the Phase 4 slot because ChatStore had no
  archive support. Archive landed in this stage (Home
  entry 10 above). The row's pin and multi-select parts
  stand as written.

## Still open, with owners

- Home entry 16: the Tools card "N files changed"
  subtitle state and the changes tile beside Scheduled
  tasks. No files-changed data source exists. Their code
  confirms the mechanism (changes summary wins over the
  workspace summary) and our subtitle binding mirrors the
  fallback shape, ready to bind. Owner: Phase 6 (tools
  and the workspace store).
- Chat entry 16: the speed and cache pills with real
  values. The bridge reports no token count, no tokens
  per second, and no cache figure, so no number is
  rendered. Blocked on engine data, not on a phase; the
  pill shapes join the runui set when a real figure
  exists to show.
- Sheets entry A9 remainder: the Schedule row's other
  disabling reasons in their code (concept attached,
  response context attached, attachments present, no
  workspace chosen) cannot occur in our app yet, and in
  their code the row does not exist in Chat conversations
  at all. Recorded for the future Code and Chat surface
  split, which has no phase number in the plan.
- Chat-run entries 7, 8, 11, 17, 18: spec only, owners
  Phase 6, 6, 6, 5 and 6, and 5. Entry 5's behavior is
  Phase 7; entries 1 to 4, 6, 9, 10 behaviors are Phase
  7, 5, and 5 and 6 as listed above.
- Context tab slots are Phase 9 (memory); Recovery and
  Limits slots are Phase 5 (agent loop). The "Ways to
  free space" Usage section is reference-only until
  Phase 10 (skills); its only captured content is the
  skills catalog hint.
- Chat row overflow items Pin, Rename, Chat details, and
  multi-select, and the Saved chip: no store or data
  behind them yet, and no dead menu items were added.
  Owners per the mapping ledger: the chat home family,
  Phase 4 (saved answers are a Phase 4 row there).
- Home lane flags, recorded not fixed: the new chat
  button still uses ic_plan (no compose or pencil
  drawable exists in our res), and the Tools and
  workspace tiles use our blob family with the nodes and
  folder glyphs (no widgets or phone drawable in res).
  Both close the day the drawn icon set gains those
  glyphs.
- Settings tiles: the blob's on-screen look has not been
  picture-checked on a device yet; it rides with the
  0.10.2 install check.

## Integration note

build.sh compiled only the top-level package glob, so the
new runui/ subpackage was invisible to javac and d8. The
script now names the runui glob in both steps. Found by
the 0.10.2 build, fixed in the same build.

## Gates for this build

cargo fmt clean; clippy clean with warnings denied;
cargo test 84 passed, 0 failed (80 at 0.10.1; the new
tests cover the chip-class mapping and thread archive).
The Java tree compiles in build.sh. Release gates
(signer, readelf sweep, feed) are recorded in the release
notes and the commit message.
