# internal/mcp

The S10 tool surface (PLAN S10): whoami, list_runs, get_run,
get_run_progress, search_cortex, and export_run, built here in the
mcp package against narrow seams so the whole surface is testable
in process. Every tool runs under the authenticated Principal's
owner scope: run reads go through the owner-scoped store seam, and
the Cortex searcher is handed the principal's owner, never a value
from the tool arguments.

start_panel_run (also named in S10, "with the panel phase") is
registered only when ToolDeps.StartRun is set. Run starting
needs content fetching, the SSRF guard, flattening, and panel
construction, which live in the workbench binary's own wiring;
the binary fills the seam with the same validated, quota-checked
creation path POST /api/runs uses, so both entry points share
one pipeline and one set of guards.

## Public surface

Types: `Authenticator`, `CortexSearcher`, `FinishPanelFunc`, `HandlerOption`, `Principal`, `ProgressSource`, `Registry`, `RunStore`, `StartDiffFunc`, `StartPairFunc`, `StartRunFunc`, `StartSingleFunc`, `StartUploadFunc`, `Tool`, `ToolDeps`, `WalkFactsFunc`.

Functions and methods: `CriticTools`, `NewHandler`, `NewRegistry`, `Register`, `RegisterTools`, `ServeHTTP`, `Tools`, `WithErrorLog`.

Constants and variables: `CodeInvalidParams`, `CodeInvalidRequest`, `CodeMethodNotFound`, `CodeParseError`, `CodeUnauthorized`, `CodeUnknownTool`, `ErrDuplicateTool`, `ErrInvalidTool`, `MaxBodyBytes`, `ProtocolVersion`, `ServerBuild`, `ServerName`, `ServerVersion`.

## Neighbors

Imports: `internal/cortexclient`, `internal/diag`, `internal/export`, `internal/idempotency`, `internal/progress`, `internal/rulebook`, `internal/store`.
