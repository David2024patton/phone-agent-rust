# internal/learnings

Is the per-repo, per-owner memory of
corrections for the Critic Workbench (TODO T-H.22 wave 3):
when an owner accepts a finding, rejects one, or leaves a
standing note about a repo, the record is kept here and
read into every later panel brief for that repo, so the
owner's corrections stick instead of being re-litigated on
every run. Findings themselves stay cold-start; only the
owner's own words persist.

Every record carries its Owner and its RepoKey, and every
read is owner scoped: one owner's learnings never surface
for another owner, and a delete by a foreign owner answers
not found exactly like a missing record.

## Public surface

Types: `Persister`, `Record`, `Store`.

Functions and methods: `Add`, `FindingKey`, `Get`, `List`, `New`, `NormalizeRepoKey`, `Remove`, `SetPersister`, `TruncateText`, `ValidKind`.

Constants and variables: `ErrDuplicate`, `ErrInvalidOwner`, `ErrInvalidRecord`, `ErrNotFound`, `FormatVersion`, `KindAccepted`, `KindNote`, `KindRejected`, `MaxBriefRecords`, `MaxTextBytes`.

## Neighbors

Imports: `internal/diag`.
