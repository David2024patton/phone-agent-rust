# internal/surveysvc

The survey service: survey runs and their stored records, persisted through the shared record store in internal/persist.

## Public surface

Types: `Host`, `Service`, `SurveyStore`.

Functions and methods: `AttachSurveyStore`, `Backend`, `BaselineFor`, `BuildRepoSurvey`, `MarkBaselineStage`, `New`, `NewSurveyStore`, `PinRepoCommit`, `RepoSourceOf`, `SortedFolderNames`, `StampBaselineIfClean`, `SurveyForRun`, `SurveySection`.

Constants and variables: `SurveyBuildSurvey`, `SurveyPinCommit`.

## Neighbors

Imports: `internal/config`, `internal/depth`, `internal/diag`, `internal/export`, `internal/inventory`, `internal/persist`, `internal/relmap`, `internal/store`, `internal/surrealdb`.
