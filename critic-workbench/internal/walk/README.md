# internal/walk

Is the workbench's client for the live page
walker sidecar (cmd/walker, PLAN S13, TODO T-E.4). A URL run
walks its page at desktop, tablet, and phone widths and stores
the screenshots as report evidence; this package is the wire
half of that, and cmd/workbench owns storage and endpoints.

The panel stays text only: screenshots are evidence for the
report and the human reader, never model input in this lane.

Failure contract: a walk never fails a run. Every error here is
typed so the caller can log a precise diag refusal and record
the run's walk status as unavailable:

- ErrNotConfigured: no walker URL is configured at all.
- ErrRefused: the walker refused the URL itself (SSRF guard
or a malformed target). Retrying will not help.
- ErrUnavailable: the walker could not be reached, timed
out, or answered a server error. The page may be fine; the
walker is the problem.
- ErrBadResponse: the walker answered but its payload was
not a usable walk (bad JSON, missing shots, non PNG data).

## Public surface

Types: `AuthProbeStats`, `Client`, `CrawlStats`, `DiffItem`, `NetSecStats`, `PageCapture`, `Result`, `Shot`, `Spec`, `Telemetry`, `TelemetryIssue`, `WalkerDiff`.

Functions and methods: `AllIssues`, `ApplyMobileDiffs`, `AuditHTTPResponse`, `AuditSiteSecurity`, `BudgetsCoherent`, `Configured`, `CrawlSite`, `DiffScriptSurface`, `IsMoneyRoute`, `IsPNG`, `IssueCount`, `KnownSpec`, `New`, `ParseChromiumConsoleErrors`, `ProbeUnauthEndpoints`, `SortDiffItems`, `SpecNames`, `Timeout`, `Walk`, `WalkerBudget`.

Constants and variables: `BudgetMargin`, `ErrBadResponse`, `ErrNotConfigured`, `ErrRefused`, `ErrUnavailable`, `Specs`.

## Neighbors

Imports: `internal/diag`, `internal/fetchguard`.
