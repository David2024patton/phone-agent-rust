# Drift ledger: v0.23.0, Phase 9 (memory)

This is the honest record of what 0.23.0 built against
docs/HARNESS-PLAN.md Phase 9, what the proof actually
shows, and every place the build is thinner than the
plan's words. The phase shipped whole: the experience
store, recall, the remember and forget tools, the memory
screens, and session checkpoints with todo and scratchpad
state. Three carried items from 0.22.0 closed beside it.

## What shipped

### The experience store (core/14-memory)

- One module per job: model, crypto, store, recall,
  scrub, forget, export, checkpoint, tools, error. The
  store is rusqlite with the bundled SQLite (no system
  SQLite dependency; the readelf sweep below shows no
  new shared library in the APK).
- Every text-bearing field (memory text, kind, source,
  checkpoint payloads, scratchpad text, todo text, the
  export id list) is AES-256-GCM encrypted per row under
  one 32-byte store key. The shell generates the key,
  wraps it with an Android Keystore key through the
  existing KeyVault (record memory_db_key), and hands it
  to the core at open; the key lives in Rust memory only
  and never beside the database. The database file sits
  at files/memory/memory.db, and the manifest excludes
  the memory/ folder from cloud backup and device
  transfer (dataExtractionRules and fullBackupContent).
- Opening the store proves the key with a real read: a
  wrong key fails the open honestly instead of failing
  later on the memory screen (the shell's one deliberate
  deviation, kept because it makes the failure visible
  at the right moment).
- Export is an envelope (format alphaaide-memory-export,
  PBKDF2-SHA256 at the memory_export_kdf_iterations
  setting, AES-256-GCM), written under a password the
  owner sets for the export, never the device key. Each
  export records the memory ids it carries, so a later
  forget can name it. Import decrypts, dedupes on a
  hash of the normalized text, and reports added and
  skipped counts. The clean-install restore is proven in
  tests (export from one store, import into a fresh
  store holding a different key) and again on the
  emulator (below).

### Recall (07-agent-loop assembly, app-core, shell)

- Per request, the store selects by keyword overlap
  against the last user message, newest first on ties,
  and loads under the brain class memory cap
  (Settings::context_caps memory_recall: 6000 local,
  12000 cloud, 4000 tool) and the
  memory_recall_max_items setting. The block is headed
  by the memory_recall_heading setting (saved facts, not
  instructions) and each line carries its memory id.
  The context assembly record lists the loaded memory
  ids and never memory text; when the block loads at
  zero tokens the id list is emptied with it.
- Both chat paths load it: the agent begin prepares the
  block in the core, and plain chat inserts it at the
  shell's single history assembly point (appended to an
  existing system lead rather than added as a second
  system entry, because the local provider lifts only
  the last system entry; recorded here so the shape is
  not a surprise later).
- Personalization off replaces the block with the
  memory_off_notice setting text; memory off loads
  nothing and the tools leave the registry. Nothing is
  silently emptied in either case.

### Remember and forget (tools, fence, provenance)

- The family is remember, forget, memory_list,
  scratchpad_write, scratchpad_read, todo_set, todo_list,
  installed per begin by the memory_tools flag and the
  memory_enabled setting, routed through the one
  composite registry like every family before it.
- Provenance is stamped by the session, never by the
  model: a proposed memory earns user_words only when
  its normalized text traces to words David typed in
  this run (substring either way, or 80 percent of its
  distinct words present). remember at user_words follows
  the rung in force; anything else parks at the
  non-waivable MemoryConfirm, and pa-approvals judges
  non-waivable asks before standing answers (proven by
  test at rung 3: the ask parks with no standing offer
  and may_auto_continue false). forget follows the rung
  with no exception.
- Forgetting cascades: the store row, checkpoint
  payloads (lines carrying the text or its recall marker
  are dropped), scratchpad lines, todo items, and the
  source chat's recall path, because recall reads only
  the store. The confirmation (memory screen and the
  tool record sheet alike) names the exports that still
  hold the text; the app cannot reach into a file the
  owner already took.
- A successful remember ends its outcome with the
  [memory:<id>] marker, and the tool record sheet grows
  a Forget this memory button on exactly those cards.

### Checkpoints, todos, scratchpad

- The session emits a checkpoint object from its single
  output funnel on every action while
  memory_checkpoint_enabled is on: thread, state, current
  step, steps used, spent tokens, plan text and claims,
  and the message list. Terminal states clear it. The
  shell persists it through the store on begin, report,
  and command actions.
- Reopening a chat whose thread holds a live checkpoint
  shows an Unfinished job dialog: Resume arms a one-shot
  flag so the next run in that thread rehydrates the
  checkpoint (messages, step budget, plan, claims, with
  the ceiling still binding on the next step) and
  Discard clears it. A live runner for the thread, or an
  explicit new run riding the intent, skips the offer.
- Todos and the scratchpad live in the store per thread
  and ride the same checkpoint story; both are working
  state for the run, classed read_only by design (they
  hold no standing facts; the standing-fact road is
  remember, with its provenance rule).

### The memory screens

- Settings' Memory row (converted in place, same
  position and icon) opens MemoryActivity: the
  personalization switch (Use my memories) and the
  master Memory switch with plain off wording, the full
  list with kind, source, and date per card, Edit and
  Forget per card, an add box (saved as from Memory
  screen), Export and Import through password dialogs
  and the system document pickers, and Clear all behind
  a confirmation.

### Carried items from 0.22.0

- (A) Restored attribution after a re-pin: the restore
  path named history from the thread's creation model
  field, which a re-pin never updates, so a chat re-pinned
  to a remote model fell through to Unknown model. The
  title now resolves the recorded (provider, model) pair
  through the same catalog resolution the picker uses,
  with a readable form of the recorded id as fallback;
  Unknown model remains only when nothing was recorded.
  Verified live on the emulator in the exact failing
  shape: a thread now pinned to the Kilo door whose omni
  answers attribute to LFM3-Omni (capture 141).
- (B) The Emergency stop subtitle now reads: While this
  is on, the hands stop at once and stay stopped. Every
  hand action is refused until you turn this switch off
  (capture 140).
- (C) The hands notification and its Stop action carry
  ic_hands_stop, a stop octagon with a bar drawn in the
  app's white glyph style. The glyph is also folded into
  icon-gen/generate_ui_icons.py, so a regeneration keeps
  it. The notification itself was not raised on the
  emulator (it needs a live hands session); the icon is
  in the APK's resource table and referenced by the
  notification builder, and its first live sighting is
  David's.

## The Gate, and how each clause was checked

- Recall inside the cap on a 500-memory store:
  pa-memory's recall test fills 500 memories and asserts
  the estimate stays within the cap and the item ceiling
  holds; the loop-level test asserts the same through
  the assembly record.
- A forgotten memory never appears again and survives
  nowhere else: core/07-agent-loop/tests/memory_phase9.rs
  drives the real store through AgentSession: teach,
  recall (id in the assembly record), a derived remember
  parked at the non-waivable confirm, forget, then the
  checkpoint payload, the scratchpad, and a fresh recall
  are all greped for the fact's words and come back
  clean, and the next run's assembly record carries no
  memory ids.
- Nothing memory-shaped leaves the device in any pulse:
  the same test asserts no fact word in any pulse JSON,
  and on the emulator the collector's pulse file was
  greped after the whole driven session: zero hits for
  the fact's words, while the diag tail shows the
  session in ids and counts only (store opened, memory
  #1 saved, export 1 written with 1 memories, cleared 1
  removed, import done 1 added).
- No memory text in diagnostics: every diag line in the
  new code was read at integration; ids and counts only.

## Deviations and honest limits

- Encryption is per-field inside a plain SQLite file,
  not whole-file database encryption: table shapes, row
  counts, and timestamps are visible to anyone holding
  the file; every word of content is ciphertext. Chosen
  over SQLCipher for the manual NDK build; the store
  key being Keystore-wrapped and backup-excluded is
  what keeps the file from travelling.
- Recall selection is keyword overlap, deterministic and
  explainable, not embeddings. A request sharing no words
  with any memory loads the newest three; a memory that
  does not fit the remaining cap stops the fill rather
  than being cut mid-text.
- The provenance trace is a text test (substring or 80
  percent word overlap). Text that David typed with
  heavy rewording by the model may fail the trace and
  take the always-confirm road; that is the safe
  direction, and the confirm card shows the words either
  way.
- The checkpoint scrub on forget is line-based over the
  checkpoint JSON text: lines carrying the forgotten
  text or its recall marker drop, and unparseable
  payloads drop whole. Structure inside a kept line is
  not rewritten.
- Emulator limits: the teach, recall, forget drive
  through a live model was not run on the emulator (the
  loop-level drive is the host test above, against the
  real store and the real session); the resume dialog's
  positive case was not staged (its natives are the same
  ones the memory screen exercised all session, and
  opening checkpoint-less threads showed no dialog, the
  negative case behaving). Both close on David's phone.
- One wording fix from capture review: the import toast
  read Imported 1 memories; it now says 1 memory. Found
  in capture 139's first take and fixed in this build.
- The first emulator add saved a one-letter memory
  because the drive tooling truncated at a space; it was
  forgotten through the real dialog and the fact re-added
  whole. A drive artifact, not an app defect, and it
  exercised forget on device for free.
- The memory Pal is a flat memory_family_token_estimate
  (400) like every family before it; begin adds the
  memory tools flag only when the Pal or the tools
  switch asks, and the core installs the family only
  when memory is enabled.
- The releases feed nearly broke on size: the phase grew
  libphoneagent.so by about 2.5 MB (SQLite and the memory
  code), taking the APK to 101.51 MiB, and GitHub rejects
  files over 100 MiB (0.22.0 sat at 99.14 MiB). The fix
  ships in build.sh: our own library's static symbol
  table is stripped before packaging (dynamic symbols
  untouched, the llama libraries exactly as their build
  makes them), bringing the APK to 99.41 MiB, verified
  working on the emulator after the strip. The margin is
  about 0.6 MiB: the next phase that grows the core will
  need the feed moved to Git LFS or another host, and
  that call is David's.

## Emulator proof (captures 131 to 141, app-captures;
## 137 was a duplicate picker frame and was not kept)

- 131: the Settings list with the converted Memory row
  and its real subtitle.
- 132: the Memory screen, empty state, both switches on
  with their off wording.
- 133: the saved card, I take my coffee black, with
  kind, source, and date, and Edit and Forget.
- 134: the forget confirmation naming the checkpoint
  and notes cascade.
- 135 and 136: the export password dialog and the
  system save picker; the written envelope was read back
  and carries PBKDF2-SHA256 at 210000 iterations with
  salt, nonce, and ciphertext only.
- 138: the clear all confirmation; after it the list
  showed the empty state and no fact text anywhere.
- 139: after import with the export password, the card
  restored, with the import counts toast.
- 140: the Hands screen Emergency stop row with the new
  subtitle.
- 141: the re-pinned thread attributing restored omni
  answers to LFM3-Omni, not Unknown model.

## Gates

- Workspace tests: 883 passed, 0 failed (85 suites),
  including pa-memory 32, pa-config 40, pa-agent-loop
  116 unit plus 9 fence proof plus 3 memory_phase9, and
  pa-android-core 37.
- Clippy over the workspace with -D warnings: clean
  apart from the pre-existing per-crate manifest lints
  note every crate carries. cargo fmt --check clean.
- Readelf sweep over every .so in the finished APK: six
  libraries, every NEEDED a sibling or Android system
  library (libm, libdl, libc); SQLite is static inside
  libphoneagent.so, so the phase added no shared
  library. GGML_OPENMP stays OFF.
- No-secret grep over the tree and the APK dex: clean.
- No em dashes in any touched file.
