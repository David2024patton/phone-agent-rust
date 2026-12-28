# Drift ledger: v0.14.0, Phase 4 close-out

Successor to docs/DRIFT-0.13.0.md. That file's record stands
as the Phase 3 record. This file records what 0.14.0 changed:
the Phase 4 chat home gained its working depth (per-chat
models, chat row actions, saved answers, Pals), and the last
DRIFT-0.10.2 icon gaps closed. The 1:1 mapping ledger
(docs/MAPPING-LEDGER.md) was updated in the same cycle; this
file carries the shape notes, the interpretations, and the
honest remainder.

## What shipped

Per-chat models (the picker's scope made real):

- The Rust thread store summary now carries `pinned`,
  `providerId`, and `modelId`, each defaulting the way
  `archived` does when the key is absent; the full record
  also carries `systemPrompt`. ChatStore gained the fields
  and the mutators setPinned, rename (empty titles refused
  in plain words), setModelScope, and setSystemPrompt, all
  in the setArchived load-modify-save shape.
- A per-chat override is one identity everywhere: remote is
  (ProviderStore record id, remote model id); on-device is
  (ModelScope.LOCAL_PROVIDER_ID, "local", the entry file
  name), the same identity the picker already keys its
  check marks, recents, and favourites on. ModelScope.java
  is the single resolver (override entry, else global
  entry); the picker, MainActivity's header, and the engine
  all read through it.
- The picker opened from a chat carries a live All chats /
  This chat scope chip and a footer that states the scope
  it is setting. A This chat pick writes the thread override
  and never touches the global selection; a "Use the global
  model" row clears the override. The reference's shape came
  from data/ChatModelSelection.kt (the brief named
  ChatModelRepository.kt; the selection file is the real
  one): a concrete pair stored at pick time, per-chat picks
  never overwriting shared defaults.
- The router's pinned rule covers per-chat picks:
  ChatRunner flags each turn from ModelScope.hasOverride,
  and Router.shouldRoute's per-chat overload refuses to
  route a per-chat pinned turn before any other check.
  Global turns use the Phase 2 gate untouched.

Chat row actions (HomeRows, HomeActivity):

- Pin / Unpin on the row menu (ChatStore.setPinned), a
  Pinned group at the top of the Chats list under a plain
  "Pinned" label, each group in updated order, and the
  ic_pin glyph on a pinned row: the reference's
  ProjectNavigationSidebar grouping, followed. Long-press
  now opens the same row menu as the overflow (theirs does;
  our old long-press was a direct delete confirm).
- Rename through ChatRenameDialog: prefilled, cursor at
  end; a refused empty title stays open with the reason
  printed in the dialog, never a silent no-op.
- Chat details through ChatDetailsSheet: title, created,
  message count, model scope, pinned, archived. Real facts
  only; the reference's batch details carries token totals
  our summaries do not hold, so they are not shown.
- Multi-select: a Select menu item (the reference's
  ChatSelectionUi entry) puts rows into selection state
  with a header carrying the count and Archive, Delete,
  Done. Delete asks one confirmation naming the count. The
  brief's header wins over the reference's (theirs also has
  select-all and batch Details; ours does not).
- A row with an override shows the chat's own model as a
  quiet third line, resolved in ChatDetailsSheet's resolver
  (provider record name, or the catalog title for a local
  file name). It deliberately does not call
  ModelScope.entryFor per row: that path logs on every
  failed lookup and would spam the diag log on each render.

Saved answers:

- A new Rust store, app-core saved.rs behind saved_jni.rs:
  one JSON file per record ({id, threadId, threadTitle,
  text, answeredMs, savedMs}), atomic writes, corrupt files
  skipped with a diag line, list newest first. The record
  id is `<threadId>-<answeredMs>`, so re-saving one answer
  upserts instead of duplicating. SavedStore.java is the
  thin face (list, saveAnswer, remove, isSaved, search).
  A thread id near the 64-char id cap plus the suffix could
  exceed the cap and be refused, logged; real thread ids
  (`t<millis>`) sit far under it.
- The meta row's Save toggle (ChatLog) renders only when
  MainActivity wires the message's thread id, title, and
  tsMs into MetaInfo (both render paths: restored threads
  and fresh replies). State is tint on the one drawn
  ic_book glyph; the reference carries two bookmark glyphs
  (outline and filled) and animates between them, which our
  set does not have.
- SavedActivity is the Saved surface: search over answer
  text and chat title, rows in the reference's
  SavedAnswerListRow shape (title and saved date over a
  three-line preview), long-press remove with a plain
  confirmation, tap to open the thread. The drawer's Saved
  chip (HomeSurface.savedRow, slotted into the collection
  row beside Archived) shows the live count and, following
  the reference's SidebarCollectionButtons, exists only
  while the count is above zero.
- Deleting a thread does not delete its saved answers.
  They carry their own text and title snapshot; opening one
  whose chat is gone says so plainly and offers removal.

Pals (Phase 4 step 6):

- core/15-pals is a real crate now: pal.rs (record and
  validation: empty name, strictness outside 0..3, empty or
  duplicate id, and non-object entries are refused with
  plain-words reasons, never a panic), builtins.rs (the
  built-in Pals as data in assets/pals.json, loaded with
  include_str! and validated on every read), store.rs (the
  user store file: only user Pals and the active id persist,
  atomic write; a forged built-in in save input never
  reaches disk; a dangling active id is dropped with a
  note), strictness.rs (the effective rung).
- Built-ins as shipped, all with the global default brain
  and toolSet "none": Aide (strictness 1, a general plain
  assistant prompt), Coder (strictness 1, a code-focused
  prompt), Researcher (strictness 0, a careful prompt about
  saying what is verified and what is not).
- effective_strictness(ladder, pal) is the stricter of the
  two, with the plan's carve-out: a Pal at Full access (3)
  takes effect only when the ladder itself is 3; below
  that, the ladder stands. Twenty crate tests cover the
  raise, no-lower, carve-out, allowed, and equal cases,
  plus validation, store round trip, and built-in data
  cleanliness. The named switch pals_enabled (01-config,
  default on, named opt-out) gates the JNI wire; the crate
  itself stays ungated pure logic.
- pals_jni.rs serves nativePalsData(ladderRung) (full state
  with each Pal's effectiveStrictness computed in the core)
  and nativeSavePalsData, rooted at files_dir/pals.json.
  Pals.java is the face; PalsActivity lists built-ins then
  user Pals with brain summary, strictness line, and Active
  badge (switching asks a plain confirmation);
  PalEditActivity edits name, brain (through the picker's
  provider-selection mode, stored as the same
  providerId/modelId pair), system prompt, and strictness,
  with the tool set shown as a non-editable line.
- Switching the active Pal lands on new chats at both
  create sites (ChatRunner.send and the home composer's
  onComposerSend), through a guarded Pals.applyActive that
  sets the unsaved holder's scope and prompt fields.
- The prompt is consumed, not just stored (coordinator
  integration fix): ChatRunner.buildHistory leads with a
  {"system", prompt} pair when the thread carries one.
  Remote providers serialize it into the request (the Rust
  request builder has always accepted the system role) and
  routed turns carry the same history; the local provider
  lifts the pair into a new per-thread override in the
  bridge (state::SYSTEM_PROMPT, nativeSetSystemPrompt),
  applied over the configured system_prompt for that call
  only and reset on every local generate, so one thread's
  prompt can never leak into another's turn.

Icons (the DRIFT-0.10.2 gap, closed):

- generate_ui_icons.py gained ic_compose (edit square),
  ic_widgets (four rounded squares, one filled), and
  ic_phone (smartphone outline), drawn in the set's
  language and emitted to drawable-xxxhdpi only, the white
  family's one bucket. All 89 pre-existing PNGs are
  byte-identical after regeneration (md5 compared before
  and after).
- Swaps: the New chat button's ic_plan becomes ic_compose;
  the Tools tile's ic_nodes becomes ic_widgets; the
  workspace tile's ic_folder becomes ic_phone (both the
  blob seed and the glyph, mirroring iconTile's pattern).
  ic_plan, ic_nodes, and ic_folder keep their real uses
  (Plan mode, the Providers door, Chat files, Storage).

Coordinator integration fixes, recorded like the last two
builds: AndroidManifest gained the SavedActivity,
PalsActivity, and PalEditActivity entries; the HomeActivity
composer create site gained the guarded Pals apply; the
unused serde dependency Lane E declared in pa-pals was
removed (the crate uses serde_json only), clearing the one
new manifest warning.

## Interpretations recorded

- toolSet is stored data only this phase. No tool sets
  exist until Phase 6, so every Pal carries "none" and the
  editor says so in plain words instead of offering fake
  choices. This is the smallest honest version of step 6's
  tool set field.
- Strictness is stored, its effective value computed in the
  core and shown in the list (including the carve-out
  wording). It has no loosening effect at all until
  Phase 7, exactly as step 6 states.
- A user Pal id colliding with a built-in id is refused by
  the crate, and a save naming an unknown active id drops
  it with a logged note. Both follow from the state
  contract: an active id must name a rendered Pal.
- The ChatModelRepository file the brief named does not
  exist in the reference clone; ChatModelSelection.kt is
  the per-chat model file, and its shape was followed.

## Still open, with owners

- Phase 4 remainders in the ledger, not in this close-out's
  scope: rich replies beyond code (tables, charts, LaTeX,
  Mermaid), answers you can work with (attachments,
  gallery, quote, regenerate; Find in chat exists), fork a
  turn, long-press menus on your own messages, the settings
  screen's step 5 remainder (device-credential gate for
  dangerous values, changed-from-default markers,
  per-setting reset), Code appearance and custom palettes
  (step 5), chat drafts and a start preference, and Pals
  knowledge files (not part of step 6's spec). Each stays
  named on its ledger row.
- Turn metrics (ledger, SLOT): the speed footer of step 3
  still waits on the bridge reporting token counts; the
  duration pill and the 0.13.0 cost estimate are what
  render. Blocked on engine data, not on a phase.
- Home entry 16 (files changed) stays Phase 6, untouched,
  per the close-out brief.
- Chat 16 (speed and cache pills) stays blocked on engine
  data, as recorded in DRIFT-0.10.2.
- Nothing in 0.14.0 is device-verified; David's install is
  the first on-device check, the standing caveat for every
  build from this VM. The Saved chip's drawer slot and the
  Pal surfaces in particular have never rendered anywhere
  but the compiler.

## Gates for this build

cargo fmt clean; clippy clean with warnings denied (the
pre-existing workspace manifest notes aside); cargo test
--workspace green (pa-android-core 31, pa-pals 20, pa-config
16 inside the full run). build.sh green: versionCode 22,
versionName 0.14.0, signer CN=AlphaAide with the settled
SHA-256 digest beginning 175b1863, APK 72,684,031 bytes.
Readelf sweep of the built APK: five native libs
(libphoneagent, libllama, libggml, libggml-cpu,
libggml-base); every NEEDED entry is a sibling .so or an
Android system lib (libm, libdl, libc). No libomp, no
libc++_shared.
