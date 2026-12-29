# internal/queuedoors

Run queue HTTP doors: the queued-run list and its controls. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `PendingSource`, `Service`.

Functions and methods: `GetPending`, `HandleGetQueue`, `HandleQueueSeen`, `HandleQueueStart`, `ListPending`, `New`, `NewPRPendingSource`, `QueueDiffRuns`, `QueueItemsFor`.

Constants and variables: `StartDiffRunForPending`.

## Neighbors

Imports: `internal/acctdoors`, `internal/auth`, `internal/config`, `internal/diag`, `internal/export`, `internal/ghapp`, `internal/prpending`, `internal/queue`, `internal/store`, `internal/webapi`.
