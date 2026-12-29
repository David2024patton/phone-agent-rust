# internal/debugdoors

Admin debug HTTP doors: the /debug surface that renders the diag snapshot and event ring for admins. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `Service`.

Functions and methods: `HandleDebug`, `HandleGetLogLevel`, `HandlePutLogLevel`, `New`.

## Neighbors

Imports: `internal/auth`, `internal/diag`, `internal/web`, `internal/webapi`.
