# internal/enginedoors

Rule engine HTTP doors: engine rules, rule status changes, and the ROI report. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Bundle`, `FeedSyncStatus`, `Host`, `ROIReport`, `ROIRunView`, `ROITotals`, `RuleVerification`, `RuleView`, `Service`.

Functions and methods: `EngineROI`, `HandleDeleteEngineRule`, `HandleEngineBundle`, `HandleEngineROI`, `HandleEngineStats`, `HandleGetEngineFeedSync`, `HandleListEngineRules`, `HandlePatchEngineRule`, `HandlePostEngineFeedSync`, `New`, `RunFeedSync`, `StartFeedSync`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/ruleengine`, `internal/store`, `internal/webapi`.
