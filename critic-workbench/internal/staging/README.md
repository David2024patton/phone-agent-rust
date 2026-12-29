# internal/staging

Is the staging half of gated ingest (PLAN S12).

Nothing reaches Cortex directly. Files uploaded to the workbench
land here first, owner scoped, parsed, chunked, and stamped with
S11 provenance (server clock ingest dates, owner tag, source kind,
trust). From staging an upload is submitted to the five critic
gate; only a PASS promotes it into Cortex, and that promotion half
lives in the ingest package, which consumes staged material
through Service.GateInput.

A file that fails to parse is never dropped silently: the failure
is recorded on the staged item as a per-file error and the upload
still exists, visible and fixable, with zero chunks from that
file.

Module: staging

## Public surface

Types: `Chunk`, `FileRecord`, `GatePackage`, `IncomingFile`, `Options`, `Persister`, `Service`, `StageOptions`, `Status`, `SubmitOptions`, `Upload`, `UploadBundle`.

Functions and methods: `GateInput`, `Get`, `List`, `NewService`, `RecordVerdict`, `SetGateRunID`, `SetPersister`, `Stage`, `Submit`, `SubmitWithOptions`.

Constants and variables: `ErrDuplicate`, `ErrInvalidInput`, `ErrInvalidOwner`, `ErrInvalidState`, `ErrKindEmpty`, `ErrKindNeedsExtractor`, `ErrKindOversize`, `ErrKindParse`, `ErrKindUnsupported`, `ErrNotFound`, `ErrNotSubmitted`, `FormatVersion`, `StatusBlocked`, `StatusGateRunning`, `StatusPromoted`, `StatusStaged`.

## Neighbors

Imports: `internal/diag`, `internal/flatten`, `internal/parse`, `internal/tagging`.
