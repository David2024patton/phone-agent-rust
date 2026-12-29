# internal/walkdoors

Site walk HTTP doors: walk runs and their screenshots and facts. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `ScreenshotsJSON`, `Service`, `ShotService`.

Functions and methods: `AttachShots`, `CheckWalkBudget`, `DoWalk`, `HandleRunScreenshot`, `HandleRunScreenshots`, `New`, `NewShotService`, `SaveUnavailable`, `SaveWalk`, `Shots`, `StoreWalkTelemetryFindings`, `WalkFactsForExport`.

Constants and variables: `WalkStatusDone`, `WalkStatusUnavailable`.

## Neighbors

Imports: `internal/config`, `internal/diag`, `internal/export`, `internal/fetchguard`, `internal/idgen`, `internal/persist`, `internal/relmap`, `internal/ruleengine`, `internal/store`, `internal/surrealdb`, `internal/walk`, `internal/webapi`.
