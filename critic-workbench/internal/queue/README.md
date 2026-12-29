# internal/queue

Builds the review queue for the Critic
Workbench (TODO T-H.23): one cross-repo list of every pull
request awaiting review, folded from the webhook's pending
records (internal/prpending) and the owner's diff runs, and
ranked by what each change needs next and what acting on it
is worth. The ranking is a written rule, never a hidden
score: Build applies it and RankingRuleText states it in
the plain words the queue page prints.

The package is pure: callers hand it pending records, diff
run facts, and the owner's seen stamps, and it folds them
into ranked items. It reads no store and starts no runs.

## Public surface

Types: `DiffRun`, `Item`, `PendingPR`, `SeenPersister`, `SeenRecord`, `SeenStore`.

Functions and methods: `Build`, `ForOwner`, `Get`, `List`, `MakeSeenID`, `Mark`, `NewSeenStore`, `SeenKey`, `SetPersister`.

Constants and variables: `BallAuthor`, `BallCritic`, `BallOwner`, `BandClean`, `BandFixesLanded`, `BandNeedsFixes`, `BandNeedsFixesHigh`, `BandRunning`, `BandWaiting`, `FormatVersion`, `RankingRuleText`, `StateClean`, `StateFixesLanded`, `StateNeedsFixes`, `StateRunning`, `StateWaiting`, `VerdictFixFirst`, `VerdictShip`, `VerdictShipAfterFix`.

## Neighbors

Imports: `internal/diag`.
