# internal/cortexclient

Is the seam between the workbench and Cortex.

Module: cortexclient
Search is live against the Cortex query API, and Promote is the
live write path through the Cortex promote door (POST /api/promote,
gated ingest). The older Ingest seam keeps refusing with
ErrNotImplemented: its chunk shape (title, text, source) cannot
carry the complete passport the door requires, and a write must
never be faked.

## Public surface

Types: `Client`, `IngestChunk`, `Ingester`, `Passport`, `PromoteChunk`, `PromoteRequest`, `RawSearch`, `Result`.

Functions and methods: `Complete`, `Count`, `Ingest`, `Promote`, `Search`, `SearchRaw`.

Constants and variables: `ErrIncompletePassport`, `ErrNoAPIKey`, `ErrNoBaseURL`, `ErrNotImplemented`, `ErrOwnerRequired`, `ErrPromoteRefused`, `ErrPromoteUnavailable`, `ErrUnauthorized`, `ErrUnknownOwner`.
