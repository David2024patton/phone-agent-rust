# 14-memory

Experience store, recall, session checkpoints, todo and scratchpad state (rusqlite).

Phase 9: the full store. Memories are sealed with AES-256-GCM
under a key that lives only in the Store (the shell holds it
in Android Keystore), recall selects inside the token cap,
forgetting cascades through checkpoints, scratchpad, and
todos and names exports it cannot reach, and the password
sealed export restores on a clean install under a different
device key. Settings live in core/01-config; this crate
depends on no other pa-* crate.

Organisation (NG24): every memory carries category,
folder, pinned, enabled, keywords, and trigger-only,
validated and recalled the original's way (folders
capped at 50 names of 40 characters, keywords capped
at 12 of 40 characters, trigger-only needs a trigger
word). Stores written before organisation existed
gain the columns on open with sane defaults and no
loss. The Organisation value is the seam NG25
(sections and private memory), NG26 (digests and
graph), and NG27 (write hygiene) build beside.
NG26: consolidation digests and the memory graph.
`graph.rs` builds the folder-hub view data (one hub per
folder, nodes, and topic and keyword links scored like
the original's MemoryGraph) over the live memories.
`digest.rs` builds
reviewed consolidation plans over graph clusters: a plan
is never stored, the owner reviews and may edit the
digest text, and approval re-checks a fingerprint of the
originals before folding them into the digest
(`consolidated_into`), so a stale review folds nothing.
Restoring unfolds the originals; an unedited digest is
deleted on restore, an edited one stays, disabled. The schema gain
is two additive columns (`is_summary`,
`consolidated_into`) added by a pragma-checked migration,
so the change combines with the organisation work's
columns. Caps, headings, the period, and the graph
thresholds are named settings in core/01-config, passed
in as `ConsolidationCaps`.
KG31 (0.36.51): project-scoped memory. A memory carries a
project scope in the `project` column (src/scope.rs): the
empty string is the shared pool, a name is that project
only. Recall in a project context returns that project's
memories plus the shared pool and never another project's
(`select_recall_scoped`); plain recall sees the shared
pool. The store filters by exact project for the memory
surface (`list_for_project`, `projects`). Stores written
before KG31 gain the column additively on open and their
memories read back as shared; exports carry the scope and
older exports restore as shared.
