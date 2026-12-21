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
