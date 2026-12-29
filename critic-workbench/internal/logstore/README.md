# internal/logstore

The run log store seam (Wave 2 Lane J, 2026-12-09). It
owns the per-run log record shape and every storage read
and write of it, so the run core (internal/runexec) keeps
no private path to any run log storage.

## Job

One Store fronts two layers, the shape the run logs have
always had: an in-memory map of full event snapshots per
run (never trimmed, the fast read path), and a durable
layer behind the Backend interface that holds the
budget-trimmed record (TrimToBudget keeps the head and
the tail and stands one marker where the middle went).
Save persists a snapshot of a run's events at stage
transitions and at terminal states; Load serves memory
first, then the durable layer, caching a durable hit back
into memory.

## Public surface

- `Record`: the stored shape, defined once here (run id
  plus the run's diag events, plus the persistence seam's
  SurrealID shadow field).
- `Backend`: the storage-shaped plug (PutRecord,
  GetRecord). No database language, table name, or file
  path appears in it.
- `Store`, `NewStore`, `NewStoreWithBackend`: the
  two-layer store; `SetObserver` feeds the
  run_log_saves_total metric through internal/metrics.
- `Attach(cfg, log)`: builds the store from config once
  at boot. The backend is the operator switch
  `CRITIC_RUN_LOG_BACKEND`: `surreal` (the shipped
  default, byte for byte the pre-lane behavior; memory
  only when no database is configured), `files` (one
  record file per run under `CRITIC_RUN_LOG_DIR`, holding
  the same record bytes), or `memory` (no durable layer,
  by name). An unknown value returns `ErrUnknownBackend`
  beside a memory-only store; config validation refuses
  the same value at boot. A backend that cannot be built
  degrades to memory-only under its chosen name, never to
  a different backend.
- `TableRunLog`: the SurrealDB table name, named only in
  this package's surreal backend; a test in this package
  fails if any other Go file names it.

## Neighbors

- internal/runexec owns the run log door (GET
  /api/runs/{id}/logs) and the writers (stage transitions,
  terminal states); it holds the Store and calls Save and
  Load, nothing else.
- internal/persist owns the record store the surreal
  backend rides on; internal/surrealdb builds its client.
- internal/diag owns the event shape the records carry.
- internal/metrics owns the exporter the save observer
  feeds (wired lazily by runexec.New, because the
  exporter is attached after the engine is built).
