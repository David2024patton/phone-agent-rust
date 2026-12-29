# internal/grants

Is the workbench's reading seam to the ONE
AlphaFlux people source (David's order 2026-11-04, TODO
T-B.26): the AlphaFlux user database, a SurrealDB instance
(namespace alphaflux, database main) whose product_grant
table carries rows {email, product, granted_by, created,
revoked}. A row for product "critic" that is not revoked is
David's allow decision for one person's workbench owner
space; a revoked or absent row means no space.

This package only reads. It never writes a grant, and a
lookup failure is always an error, never a silent grant and
never a silent deny: the caller decides what a failure means
and says so on the diag channel. Whether a grant decides
access at all is the caller's business too: step 1 of T-B.26
wires this seam in shadow mode, where the local privileged
rule still decides and this package's answers are only
compared against it (cmd/workbench/grant_shadow.go).

Wire facts, proven by the Cortex side's identical link
(shipped 2026-11-04): the credential is scoped to the
alphaflux database, so the /signin body must carry the
namespace and database alongside user and pass, and /sql
refuses Basic auth, so queries carry the signin token as a
bearer alongside a USE statement naming the same namespace
and database. The credential value is never logged here or
anywhere else.

## Public surface

Types: `Checker`, `Client`, `Config`.

Functions and methods: `Configured`, `Granted`, `New`, `Probe`.

Constants and variables: `ErrNotConfigured`, `ProductCritic`.

## Neighbors

Imports: `internal/diag`.
