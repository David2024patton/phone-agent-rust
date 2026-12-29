# internal/prpending

Is the pending pull request review
registry for the Critic Workbench (TODO T-H.22, wave 5a):
when the GitHub App's webhook delivers a pull_request or
push event for a repo one workbench account has connected,
the delivery lands here as a pending record. The diff run
engine (the next wave) consumes these records newest first
and judges them; the review poster stamps what it posted
back onto the record. This package is intake and state
only: it starts no runs and posts nothing.

Records dedupe by construction: the id is derived from the
repo, the pull request number, and the head commit, so a
redelivery of the same event (GitHub redelivers) lands on
the same record and changes nothing, while a synchronize
with a new head commit is a genuinely new record.

## Public surface

Types: `Persister`, `Record`, `Store`.

Functions and methods: `ClaimReview`, `Count`, `ForPR`, `Get`, `List`, `MakeID`, `MarkPosted`, `New`, `NoteRunStarted`, `ReassignReviewClaim`, `SetPersister`, `Upsert`.

Constants and variables: `RecordVersion`.

## Neighbors

Imports: `internal/diag`.
