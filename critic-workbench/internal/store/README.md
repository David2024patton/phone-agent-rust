# internal/store

Defines the persistence seams for the Critic Workbench
and a Phase 0 in-memory implementation of them.

Every record carries an Owner and every read is owner scoped: a query
for one owner never returns another owner's records, and a cross-owner
lookup by ID returns not found rather than leaking that the record
exists. All validation fails closed.

## Public surface

Types: `AttemptRecord`, `BaselineRecord`, `CoverageEntry`, `CriticState`, `DropRecord`, `Finding`, `FindingStore`, `GapAuditRecord`, `Memory`, `PersistFailure`, `Persister`, `RiskLaneFactor`, `RiskLaneRecord`, `RouteCount`, `RouteInventory`, `Run`, `RunBundle`, `RunDiff`, `RunDiffItem`, `RunStore`, `StageState`, `Store`, `TokenLog`, `TokenLogStore`, `VerificationEntry`.

Functions and methods: `AddFinding`, `AddTokenLog`, `AppendRunDropDetails`, `AttemptNumber`, `BeginRunAttempt`, `ClearResultEmailed`, `ComputeRunDiff`, `CreateRun`, `DeleteFinding`, `DeleteRunFindingsForCritic`, `DropRecordFailedShares`, `ElapsedSeconds`, `FallbackStamp`, `FindingStoreFailedShares`, `GetFinding`, `GetRun`, `IsDiff`, `IsSingle`, `ListFindings`, `ListRuns`, `ListTokenLogs`, `MarkResultEmailed`, `MarkRunFiled`, `ModeOrPanel`, `NewMemory`, `Owners`, `PanelComplete`, `PanelGaps`, `PersistFailure`, `PreviousCompletedRun`, `RecordRunAttempt`, `RecordRunDrops`, `RestampRunAttemptStart`, `SetPersister`, `SetRunAttemptShape`, `SetRunBaseline`, `SetRunCoverage`, `SetRunDiagram`, `SetRunDiffRange`, `SetRunDropCount`, `SetRunDropRecordFailures`, `SetRunEnginePrecheckMS`, `SetRunFailure`, `SetRunFailureKind`, `SetRunFallbackModel`, `SetRunFallbackRoute`, `SetRunFindingStoreFailures`, `SetRunFindingsTotal`, `SetRunGapAudit`, `SetRunJudgeRoute`, `SetRunMode`, `SetRunModel`, `SetRunProfile`, `SetRunProvider`, `SetRunReplyTokens`, `SetRunRetryPending`, `SetRunRiskLane`, `SetRunRoute`, `SetRunRulebookHash`, `SetRunStage`, `SetRunSurveySHA`, `SetRunVerdict`, `SetRunVerification`, `TokenTotals`, `UpdateFindingConfidence`, `UpdateRun`, `UpdateRunCritics`.

Constants and variables: `CriticDone`, `CriticFailed`, `CriticRunning`, `CriticWaiting`, `ErrDuplicate`, `ErrInvalidOwner`, `ErrInvalidRecord`, `ErrNotFound`, `FailureKindFindingStore`, `FailureKindLocalThrash`, `FailureKindLocalUnavailable`, `FailureKindQuota`, `FailureKindTimeout`, `FailureKindTokenBudget`, `FormatVersion`, `PanelSize`, `RunModePanel`, `RunModeSingle`, `ShareEngine`, `StageBaseline`, `StageCrosscheck`, `StageDone`, `StageEvidence`, `StageFailed`, `StageFetch`, `StageFileEmail`, `StageFlatten`, `StageIntake`, `StagePanel`, `StageRelation`, `StageRoute`, `StageRunning`, `StageScripts`, `StageSkipped`, `StageSurvey`, `StageVerdict`, `StageWaiting`, `StatusBlocked`, `StatusDone`, `StatusFailed`, `StatusIngesting`, `StatusQueued`, `StatusRunning`.

## Neighbors

Imports: `internal/diag`.
