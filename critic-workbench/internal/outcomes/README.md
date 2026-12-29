# internal/outcomes

Records post-run human feedback (reverts, disputed
findings, and verdict overrides) against run records for TODO T-H.41.

Version 1 collects this telemetry so future threshold retuning stands
on recorded evidence rather than guesswork.

## Public surface

Types: `Kind`, `Record`, `Store`, `Summary`.

Functions and methods: `ListForRun`, `LoadRecord`, `NewStore`, `RecordOutcome`, `SummaryForRun`, `ValidKind`.

Constants and variables: `FormatVersion`, `KindDispute`, `KindOverride`, `KindRevert`.

## Neighbors

Imports: `internal/diag`.
