# internal/packbuild

The pack bundle builder (pack-fed program Lane B): given a fetched checkout, a mode (FULL_REPO, KERNEL, DIFF, SLICE), and a slice budget, it builds a stored Repomix audit pack bundle with the skill's truth file, rubric, secret scrub, slicing, and verify_pack integrity gate, and serves the admin pack bundle doors.

## Public surface

Types: `Builder`, `BundleStore`, `CommandResult`, `CommandRunner`, `ExecRunner`, `FileStore`, `Host`, `Manifest`, `MemStore`, `Mode`, `OversizeFact`, `Request`, `ScrubRecord`, `Service`, `SliceFact`, `VerifyRecord`.

Functions and methods: `Build`, `Builder` (the Service's accessor), `Configured`, `HandleCreateBundle`, `HandleGetBundle`, `List`, `New`, `NewBuilder`, `NewFileStore`, `NewMemStore`, `NewWithBuilder`, `Put`, `Get`, `ReadFile`, `Run`, `Store`, `Valid`.

Constants and variables: `ErrBadRequest`, `ErrBundleNotFound`, `ErrToolFailed`, `ErrUnconfigured`, `ErrVerifyFailed`, `ManifestFileName`, `ManifestFormatVersion`, `ModeDiff`, `ModeFullRepo`, `ModeKernel`, `ModeSlice`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/idgen`, `internal/metrics`, `internal/webapi`.
