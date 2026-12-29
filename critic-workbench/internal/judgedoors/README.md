# internal/judgedoors

Judge route HTTP doors: the judge route switch, the MiMo key door, and panel status. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `Service`, `Switch`, `View`.

Functions and methods: `Attach`, `Configured`, `Current`, `CurrentChecked`, `HandleGetJudgeRoute`, `HandlePanelStatus`, `HandlePutJudgeRoute`, `Inputs`, `New`, `Set`, `SetStore`, `Store`, `ViewFor`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/judgeroute`, `internal/surrealdb`, `internal/webapi`.
