# internal/idempotency

Is the bounded replay window for run
creation (API contracts lane item 36, Critic 5, 2026-12-07).

A client that creates a run may name the operation with a
key: the Idempotency-Key header on POST /api/runs, or the
client_request_id argument on the MCP run tools. The first
successful creation records key -> run id in this store; a
replay of the same key by the same owner inside the window
returns the original run instead of creating a second one,
so a retried request (a timeout, a dropped connection, an
agent re-sending) can never double-spend a panel.

The window is bounded two ways, both config with defaults at
the wiring layer: entries expire after the window, and the
store holds at most a fixed number of entries (expired ones
are reaped first, then the oldest). The store is in memory:
a server restart clears it, which is the honest meaning of a
replay window; a replay that arrives after a restart plus a
full window creates a fresh run, never a corrupt one.

## Public surface

Types: `Store`.

Functions and methods: `Len`, `Lookup`, `New`, `Record`.

Constants and variables: `DefaultMaxEntries`, `DefaultWindow`, `MaxKeyLength`.
