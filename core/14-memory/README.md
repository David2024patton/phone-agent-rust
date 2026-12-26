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
