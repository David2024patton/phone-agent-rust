# internal/sandboxdoors

Sandbox stage HTTP doors: the stage state view, the opt-out switch door, and the gate-run record list. Handlers are methods on the family Service behind its Host interface; the module-level Attach builds the one server-wide stage at boot.

## Public surface

Types: `Host`, `Service`, `View`.

Functions and methods: `Attach`, `New`, `SetObserver`, `Stage`, `HandleGetSandboxStage`, `HandlePutSandboxStage`, `HandleListSandboxGateRuns`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/sandbox`, `internal/surrealdb`, `internal/webapi`.
