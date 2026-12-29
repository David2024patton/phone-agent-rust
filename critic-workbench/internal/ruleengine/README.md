# internal/ruleengine

Is the Go host side of the Critic's
deterministic rule engine (spec docs/RULE-ENGINE-SPEC.md,
TODO T-I.5 and T-I.6). The evaluator itself is a Rust core
compiled to WebAssembly and hosted in wazero interpreter
mode with zero host capabilities; this package owns the
wire types, the TargetSnapshot builder, the ccw_engine_rule
store, and the bridge that runs a precheck before the
judging panel so deterministic catches cost zero LLM
tokens.

## Public surface

Types: `Bridge`, `DeleteOutcome`, `Engine`, `EngineConfig`, `EvalRequest`, `EvalResult`, `FeedApplyOutcome`, `FeedKEVReport`, `FeedSyncReport`, `FeedTreeReport`, `Finding`, `HTTPCapture`, `LearnFinding`, `LearnOutcome`, `ManifestFile`, `Manifests`, `Record`, `Refusal`, `Rule`, `RuleLimits`, `Settings`, `SnapFile`, `Snapshot`, `SnapshotRecord`, `SnapshotStore`, `Stats`, `Store`, `StoreStats`, `WalkerDiff`, `WalkerDiffItem`.

Functions and methods: `ActiveRules`, `ApplyFeedRule`, `BuildSnapshot`, `BuildSnapshotWithHTTP`, `Close`, `Delete`, `Engine`, `Eval`, `FindBySignature`, `Get`, `LearnFromRun`, `List`, `LoadEngine`, `LoadRecord`, `NewBridge`, `NewSnapshotStore`, `NewStore`, `Precheck`, `Promote`, `RecordDispute`, `RecordHits`, `RetireFeedRule`, `SHA256`, `Save`, `Seed`, `SeedRecords`, `SeedRules`, `SetStatus`, `Stats`, `Store`, `SyncFeeds`.

Constants and variables: `ErrSHAMismatch`, `ErrSnapshotTooLarge`, `ErrTimeout`, `FeedCollision`, `FeedInserted`, `FeedKeptDisabled`, `FeedOrigin`, `FeedReactivated`, `FeedUnchanged`, `FeedUpdated`, `SchemaVersion`.

## Neighbors

Imports: `internal/diag`.
