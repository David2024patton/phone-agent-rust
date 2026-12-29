# internal/uploaddoors

Upload intake HTTP doors: source upload, staging, and the upload-backed run starts. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `Service`.

Functions and methods: `HandleCreateUpload`, `HandleGetUpload`, `HandleListUploads`, `HandleSubmitUpload`, `New`, `StartUploadGate`.

## Neighbors

Imports: `internal/acctdoors`, `internal/auth`, `internal/config`, `internal/diag`, `internal/pagination`, `internal/staging`, `internal/store`, `internal/webapi`.
