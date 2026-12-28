# DRIFT 0.36.42: consolidation digests and the memory graph (NG26)

Branch release/0.36.42 off phase1-chat-apk at 6d89955
(0.36.33 shipped), built under David's 2026-12-25
parallel campaign and parked for the coordinator to
land in numeric order. Version 0.36.42, versionCode 87
(codes are assigned at landing in landing order; the
branch parked with 86 and the landing corrected it).
Closes parity ledger item NG26.

## What shipped

- Reviewed consolidation digests in core/14-memory
  (new digest.rs), a port of the original's
  MemoryConsolidation plus MemoryRepository.consolidate
  shape. A plan clusters live, non-digest memories by
  the memory graph's links (connected components at or
  over the named minimum cluster size), batches the
  cluster oldest first under the named digest character
  cap, and builds the digest text grouped under kind
  headings with one bullet per original, duplicates
  folded by normalized text. A plan is never stored.
- Review and approval: the Memory screen's
  Consolidation card shows each plan with a Review
  digest button; the dialog shows the built digest in
  an editable field. Approve calls the core, which
  re-reads the originals and compares the plan
  fingerprint (a hash over ids and text hashes). Any
  change since the review refuses the whole
  consolidation with "Memories changed. Review the
  consolidation again." and folds nothing.
- Folding: the digest is saved as a memory with
  is_summary set; the originals stay in the store with
  consolidated_into pointing at the digest. Lists and
  recall stop showing them. Restore originals (on the
  digest row and as a tool) clears the fold; an
  unedited digest is deleted on restore, an edited one
  stays as a memory, disabled for later review.
  Forgetting a digest deletes
  its originals with it, as the original's remove does.
- The folder-hub memory graph (new graph.rs), a port
  of the original's MemoryGraph: folder hubs, nodes,
  and links scored by shared-word overlap with the
  original's stop list, common-word skip, per-node
  link cap, and minimum strength, plus keyword links
  from shared trigger words. The Memory screen's
  Memory map card renders the hubs, sizes, and link
  lines from nativeMemoryGraphJson; the memory_graph
  tool hands the same data to the agent loop.
- Periodicity: consolidation_due is a pure check over
  the last approval stamp (a state field in settings,
  memory_last_consolidation_unix) and the named period
  in hours. Approving a consolidation, on the screen
  or through the consolidate_memories tool, saves the
  stamp through the settings save path.
- Tools: memory_graph (read_only), consolidation_plans
  (phone_read), consolidate_memories and
  restore_originals (world_acting, riding the approvals
  ladder like remember and forget). The memory family
  token estimate rises to 660 for twelve tools (the
  NG24 memory_organise tool joined the family in the
  base this landing rebased onto).
- Settings (core/01-config, all named, all with the
  consolidation master switch as the opt-out):
  memory_consolidation_enabled,
  memory_consolidation_period_hours (24),
  memory_consolidation_min_cluster (3),
  memory_consolidation_max_digest_chars (20000, the
  original's MAX_CHARS), memory_digest_fact_heading,
  memory_digest_experience_heading,
  memory_last_consolidation_unix (state),
  memory_graph_max_links_per_node (3, the original's
  MAX_LINKS_PER_NODE), memory_graph_min_strength
  (0.14, the original's MIN_STRENGTH),
  memory_graph_common_word_fraction (0.25) and
  memory_graph_common_word_floor (8).
- Schema: two additive columns on memories,
  is_summary and consolidated_into, added to the
  CREATE TABLE and by a pragma-checked migration for
  stores written before NG26, the same shape the
  organisation work uses for its columns. At the
  landing (rebase onto 0.36.41, which carries NG24
  organisation and NG25 sections) the two combined:
  one shared row shape and column list carries the
  organisation, section and owner, and consolidation
  fields together, every migration runs on open, and
  the store list hides folded originals while keeping
  the pinned-first order.
- Diagnostics: the new JNI exports log counts and ids
  only (plans, digests, links, folded and restored
  counts). No memory text reaches a diag line or a
  pulse; digest text crosses the seam only in the
  consolidation surface answer, which renders the
  owner's own review screen, the same rule the memory
  list read already follows.

## Honest gaps

- Settled at the landing, recorded here so the
  branch history stays honest: as parked, hub keys
  were "c:KIND", links were topic-only, plans
  clustered by graph components alone, and an edited
  digest kept after restore stayed live. NG24 and
  NG25 were in the base by landing time, so the
  landing combined them: hub keys are the original's
  folder keys ("c:CATEGORY" for built-ins, "f:Name"
  for custom folders; a default memory still reads
  "c:FACT", so the parked emulator proof stands),
  shared trigger keywords earn the original's 0.45
  bonus with the KEYWORD link reason, plans are
  grouped by section, owner, category, and folder
  before clustering, the digest stands in its
  originals' place, and an edited digest kept after
  restore is disabled for later review, as the
  original does.
- Exports carry live memories only, as before: a
  digest exports as itself, and its folded originals
  are not exported separately. Restoring on the
  phone brings them back; an export taken while a
  digest stands does not carry the originals.
- The consolidation surface is a card with text
  lines, not the original's drawn map view: the graph
  view data (hubs, nodes, links) is built and exposed
  through the seam and the tool, and the card lists
  it. A drawn canvas is a shell rendering choice for
  a later pass.

## Proof

- Gates, run on the server tree (identical to this
  branch): cargo test --workspace exit 0, 1,499
  passed and 0 failed across 98 test binaries
  (pa-memory 44, including 8 new digest tests and 4
  new graph tests; pa-config 62, including the new
  NG26 defaults test). cargo clippy --workspace
  --all-targets exit 0 (pre-existing warnings in
  other crates; pa-memory itself finishes with 0
  warnings after a type-alias cleanup). cargo fmt
  --check exit 0. Full-tree javac exit 0 twice: on
  the server tree inside the gates run, and locally
  against this worktree (368 classes, 8 warnings,
  the known bootstrap and androidx annotation set),
  the local log read directly.
- Server release build, from the final tree: APK
  140,228,867 bytes (feed cap 146,800,640), sha256
  bd23de28271264dd6e01e9aaff7982c6ef47934364db043e760047c975cf1589,
  aapt2 badging versionCode 86, versionName 0.36.42.
  All 8 native libraries present, readelf sweep
  clean (every library ELF64, AArch64, DYN). Signer
  SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- One build note, stated plainly: a first APK was
  built before a type-alias cleanup in store.rs
  (the MemoryRow alias, no behavior change) landed;
  pa-memory was re-gated after it (clippy 0
  warnings, 44 tests pass, fmt clean), and the APK
  above was rebuilt from the final tree in the
  server's RAID area after the root disk filled to
  100 percent during the first rebuild attempt.
  The final APK was installed on harness42 and the
  Memory screen re-read: versionCode 86, and the
  proof drive's folded state (digest of 3, hub of
  2, Restore originals) intact (capture ng26-07).
- Emulator proof on harness42 (own AVD clone of
  harness39, port 5690): dumpsys showed versionCode
  86 and versionName 0.36.42 before any capture.
  Drive (drive42.py, log in app-captures): opened
  the Memory screen directly, seeded four memories
  through the Add a memory box (three related bee
  memories and one unrelated truck memory). The
  Memory map card showed "Hub c:FACT: 4 memories"
  and 3 links, naming linked pairs with strengths.
  The Consolidation card offered the plan; the
  Review digest dialog showed the built digest
  ("Facts:" with the three bee bullets) in an
  editable field; Approve digest folded the
  cluster. After approval the Saved memories list
  held the digest and the truck memory only, the
  map showed "Hub c:FACT: 2 memories" and 0 links,
  and the Consolidation card showed "Digest of 3
  memories" with a Restore originals button.
  Captures ng26-01 to ng26-06 in app-captures.
- One drive incident, for the record: mid-drive,
  another campaign lane installed its own APK
  (0.36.44, versionCode 88) onto emulator-5690,
  which killed the app process (logcat:
  installPackageLI stop). The 0.36.42 APK was
  reinstalled with downgrade allowed, dumpsys
  re-verified versionCode 86, and the drive rerun
  clean from the top.
