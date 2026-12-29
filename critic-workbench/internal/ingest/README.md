# internal/ingest

Is the gate between staging and Cortex (PLAN S12).

Nothing reaches Cortex directly. Uploads land in staging, the five
critic panel runs over the staged material, and this package alone
decides what is promoted. The verdict rule is mechanical, never a
judgment call:

An upload PASSES only when its panel run completed AND zero
findings of ANY severity survived the evidence gate AND the
panel consensus is in the accept band. The gate requires a
clean pass: a surviving medium or low finding blocks exactly
like a high or critical one. (Changed 2026-10-29, hardening
round 2: previously medium and low findings could survive a
pass and consensus "mixed" passed; David's rule is that
uploads enter Cortex only when the critics pass everything.)

Anything else is BLOCKED: the upload stays staged with its findings
attached, nothing is promoted, and a diagnostic verdict event
records the counts. There is no override path and no admin bypass
in v1, by design; AttemptOverride exists only so an attempt is
answered with a refusal and a diagnostic record, never a promotion.

Promotion trust follows PLAN S11: chunks keep the trust on their
tagging.Tags, and the only way a chunk leaves this package as
proven_working is a passing execution proof from the verify module,
consumed here through the ProofSource interface. A staged chunk
that merely CLAIMS proven_working without a backing proof is
downgraded to unverified before promotion, with a diagnostic
warning, because unverified material must never be presented as
fact, and claimed proof is not proof.

Cortex write path, stated plainly: the live Cortex service exposes
search only (GET /api/search, see internal/cortexclient); its
ingest seam refuses with ErrNotImplemented because Cortex has no
write API yet, and its IngestChunk shape cannot even carry tags or
passports. So Promoter here is an interface, and the shipped
implementation (promote.go) writes into the workbench's own
SurrealDB, table ccw_cortex_chunk, in the exact chunk plus
passport shape /api/search returns. Promotion therefore lands in
the workbench store until Cortex exposes a write API; this package
never claims a live Cortex write it did not make.

All dependencies are consumer side interfaces defined here, so the
staging service, the run store, and the verify module are wired in
by the caller and this package imports none of their unfinished
halves.

Module: ingest

## Public surface

Types: `Chunk`, `Consensus`, `CortexChunk`, `Decision`, `Deps`, `Engine`, `Finding`, `Passport`, `Promoter`, `Proof`, `ProofSource`, `RecordPutter`, `Result`, `RunOutcome`, `RunSource`, `StagingSource`, `StatusSink`, `SurrealPromoter`, `Verdict`.

Functions and methods: `AttemptOverride`, `Decide`, `New`, `NewSurrealPromoter`, `Process`, `Promote`, `ToCortexChunk`.

Constants and variables: `ConsensusAccept`, `ConsensusMixed`, `ConsensusReject`, `ErrNoOverride`, `ErrNoPanelRun`, `ErrNotConfigured`, `FormatVersion`, `OwnerChris`, `OwnerDavid`, `OwnerShared`, `TableCortexChunk`, `VerdictBlocked`, `VerdictPass`.

## Neighbors

Imports: `internal/diag`, `internal/panel`, `internal/tagging`.
