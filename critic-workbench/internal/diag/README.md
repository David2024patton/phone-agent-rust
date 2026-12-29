# internal/diag

Is the diagnostic channel for the Cortex Critic
Workbench. Every refusal, overage and verdict in every module
emits through here: a structured slog line, an atomic counter,
and an entry in the in-memory ring that /debug reads.

## Public surface

Types: `Counters`, `Event`, `Logger`, `Ring`.

Functions and methods: `Add`, `Discard`, `Dropped`, `DroppedForRun`, `Error`, `Events`, `EventsForRun`, `Info`, `Len`, `Level`, `LevelName`, `New`, `NewLeveled`, `NewRing`, `NewWith`, `ParseLevel`, `Refuse`, `Ring`, `RingDropped`, `SetLevel`, `Snapshot`, `SnapshotForRun`, `Verdict`, `Warn`, `WithField`, `WithModule`.

Constants and variables: `KindLog`, `KindRefusal`, `KindVerdict`, `LevelError`, `LevelInfo`, `LevelWarn`, `RingCapacity`.
