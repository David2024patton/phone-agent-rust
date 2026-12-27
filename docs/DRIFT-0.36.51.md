# DRIFT 0.36.51: Project-scoped memory (KG31)

## What shipped

Parity item KG31, "Project-scoped memory absent", is
CLOSED in this branch. The ledger count moves 70 to 69
on this branch's base; at landing onto the 0.36.50 base
the count moves 56 to 55, recomputed from the ledger
rows (the base holds 56 OPEN rows and the landed tree
holds 55, the KG31 row alone differing).

The original AndroidHarness shape, read from
data/MemoryRepository.kt and data/MemoryBackup.kt: a
memory carries a scope, GLOBAL or PROJECT, plus a
projectId that is only meaningful under PROJECT; a
PROJECT save with no project falls back to GLOBAL;
recall for a session sees GLOBAL memories plus the
memories whose projectId matches the session's project.

Ours, in core/14-memory:

- src/scope.rs (new module): the scope rule in one
  place. The stored project value is one plain column:
  the empty string is the shared (GLOBAL) pool, any
  other value is that project's name. normalize_project
  trims, collapses whitespace, and caps the name;
  visible_in is the whole visibility rule (shared is
  visible everywhere, a project memory only in its own
  project); scope_label renders the surface wording.
- Store: a `project` column on memories. New stores
  carry it in the schema; existing stores gain it on
  open through migrate_project_scope, an additive
  ALTER TABLE guarded by a pragma column check, so a
  memory saved before scopes existed reads back with
  the column default, the shared scope. Nothing is
  rewritten or deleted. add_scoped, set_project,
  list_visible (context view), list_for_project (exact
  filter), and projects (the filter pill source) ride
  the same store.
- Recall: select_recall_scoped picks from the visible
  set for a project context (that project plus shared,
  never another project). Plain select_recall now picks
  from the shared pool only, which matches the
  original's no-project session.
- Export and import carry the scope; an export written
  before KG31 has no project field and its entries
  restore into the shared pool.
- Tools: remember takes an optional project argument;
  memory_list takes an optional project filter and
  names each memory's scope in its lines.

Settings (core/01-config, all named, nothing hard
coded): memory_project_scope_enabled (default on; off
forces every save and filter to the shared pool),
memory_scope_shared_label ("Shared"),
memory_scope_project_label ("Project"),
memory_project_name_max_chars (80).

Shell wiring (app-core memory_jni.rs, Core.java,
MemoryActivity.java):

- nativeMemoryAddScoped saves under a scope;
  nativeMemoryListProjectJson lists exactly one scope;
  nativeMemorySetProject moves a memory between
  scopes; nativeMemoryRecallBlockScoped builds the
  recall block for a project context. The plain list
  JSON now carries each memory's project and scope
  label plus the distinct project list.
- The Memory screen shows the scope on each memory's
  meta line, offers an optional Project field on the
  add card, and filters with All, Shared, and one pill
  per project.
- Diagnostics: the new paths emit diag events under
  memory.project_scoped and memory.project_filter
  carrying ids, counts, and the scope kind only, never
  memory text and never the project name, on the same
  diag channel that feeds the Beacon collector as the
  rest of the memory module.

## Combination notes for landing

- The schema change is one additive column added by a
  name-checked migration, the same pattern the landed
  NG24 organisation work (0.36.36) uses for its columns.
  The migrations touch different columns and compose in
  either order; both read the pragma column list before
  altering.
- The landed NG25 sections work (0.36.41) and this lane
  both extend the Memory struct and the store row
  mapping; the fields are independent (section and
  agent versus project) and the merge is additive. The
  project column rides at the end of the shared row
  column list, after the NG24 organisation, NG25
  section and owner, NG26 consolidation, and NG27 use
  fields. Recall composition: the inner selection keeps
  only the memories visible in the request's project
  context first, then organisation, section, and
  hygiene rules apply inside that visible set, through
  select_recall_scoped_project_hygiene where all three
  scopes meet. The branch's plain select_recall_scoped
  name was already taken by the NG25 scoped recall, so
  the project functions are named
  select_recall_project and
  select_recall_project_hygiene in the landed tree.
- KG30 workspace notes (landed 0.36.50) is a different
  system, the original's workspace files, and nothing
  here touches it; in the prompt assembly the
  workspace_notes part and the project-scoped memory
  recall part stay separate parts, each under its own
  cap.

## Gates

- cargo test --workspace on the server tree (identical
  code): 1,494 passed, 0 failed.
- cargo clippy --workspace --all-targets on the server
  tree: exit 0. cargo fmt --check: exit 0 (server tree;
  the tree was formatted with cargo fmt --all locally
  before sync).
- Full-tree javac locally: exit 0, 367 classes, 8
  warnings, all pre-existing kinds (bootstrap class
  path and androidx annotation scope). Log read
  directly at scratch/javac-0.36.51.log. The first run
  failed on unmappable characters in a pre-existing
  file under a US-ASCII locale; the passing run sets
  -encoding UTF-8.
- Server release build (build-0.36.51.sh, the
  build-0.36.39.sh pattern): APK 140,126,467 bytes,
  sha256 4cfc816ec43b42312c870b14ba97f8d81a6edd38e85
  ae621f5e7bf900e52c2ea, versionCode 95, versionName
  0.36.51, signer SHA-256 175b1863... unchanged, all
  8 native libraries present, readelf sweep clean
  (every NEEDED entry is in the APK or a system
  library).

## Proof (emulator harness51, port 5670, ubuntu-server)

- Upgrade leg: the 0.36.30 APK (versionCode 74, the
  pre-scope schema) was installed first and one memory
  saved on its Memory screen ("Legacy note coffee
  zebra", capture 51-1). The 0.36.51 APK was then
  installed over it with data kept; dumpsys reads
  versionCode 95. The legacy memory reads back on the
  new Memory screen labeled Shared (capture 51-2).
- Scoped saves: "Alpha build server note" saved with
  project AlphaFlux and "Patriot pricing note" with
  project Patriot, each labeled Project: name in the
  list beside the shared legacy note (capture 51-3).
- Surface filter: the AlphaFlux pill lists only the
  AlphaFlux memory (capture 51-4); the Shared pill
  lists only the shared memory (capture 51-5).

## Honest gaps

- Chat-turn recall in a project context is wired
  (nativeMemoryRecallBlockScoped and the scoped
  select) and covered by Rust tests, but was not
  driven live on the emulator: the clone has no model
  downloaded and no provider connected, so no chat
  turn could run. The emulator proof covers the
  surface, the scoped saves, the filter, and the
  upgrade read-back.
- There is no project picker or project management
  surface in the app yet (projects themselves are
  KG-era work, MAPPING-LEDGER "Workspaces and
  projects" PARTIAL); the scope here is a project
  name carried by the memory, matching the memory
  half of the original. A chat does not yet stamp its
  project onto recall automatically; the scoped JNI
  door exists for when the project surface lands.
- The local cargo test --workspace run did not finish
  under the parallel campaign load on this VM; the
  server run on the identical tree passed in full and
  is the gate of record, the same shape as 0.36.38.
