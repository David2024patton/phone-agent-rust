# internal/ghinstall

Is the multi-tenant GitHub App installation
registry for the Critic Workbench (David's design note,
2026-11-07, TODO T-H.12): one GitHub App, registered once, and
one installation record per workbench account. A record binds a
GitHub installation id to the workbench owner who connected it.
Repo fetches resolve only against the calling account's own
active records, so another tenant's repos are neither visible
nor fetchable through this server: the same owner isolation the
runs themselves carry.

Lifecycle: records are born active when an account binds an
installation, move to suspended or revoked when GitHub's
webhooks say so, and a non-active record never resolves. The
record is the whole state; which repos an installation covers
is answered live by GitHub at fetch time, never cached here.

## Public surface

Types: `Persister`, `Record`, `Store`.

Functions and methods: `Bind`, `Get`, `HasActive`, `KindOf`, `ListByOwner`, `New`, `Remove`, `ResultsForOwner`, `SetPersister`, `SetStatus`.

Constants and variables: `KindCode`, `KindResults`, `RecordVersion`, `StatusActive`, `StatusRevoked`, `StatusSuspended`.

## Neighbors

Imports: `internal/diag`.
