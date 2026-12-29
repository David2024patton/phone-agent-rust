# internal/export

Renders panel findings into downloadable reports.

Module: export
Owns TXT, Markdown, and PDF rendering only. It has no store and
no network. Callers assemble a Report (see Assemble) from a run's
stored findings; every format then renders the same Critic
output contract (PLAN S13, TODO T-E.3): a header with the
rulebook stamp, a live walk section when the run's page was
captured (T-E.4), a consensus verdict, findings grouped by
category, a defect ledger by severity, the unproven bucket of
gate drops, a not-tested section, and the consensus checklist.

## Public surface

Types: `CitedItem`, `DropCount`, `DropDetail`, `EngineFinding`, `ExportFinding`, `Group`, `LensTotal`, `Meta`, `Report`, `ShipVerdict`, `VerificationEntry`, `WalkFacts`, `WalkShot`.

Functions and methods: `Assemble`, `Export`, `FormatDuration`, `ScreenshotURL`, `SeverityRank`, `SingleCriticStance`, `SplitLocation`, `VerdictFor`.

Constants and variables: `CompletenessComplete`, `CompletenessIncomplete`, `FixFirst`, `FormatJSON`, `FormatMD`, `FormatPDF`, `FormatTXT`, `FormatVersion`, `JSONSchema`, `JSONSchemaVersion`, `PublicOrigin`, `ReportTitle`, `ShipAfterFixes`, `ShipClean`, `VerdictIncomplete`, `VerdictUnverified`.

## Neighbors

Imports: `internal/depth`, `internal/panel`, `internal/rulebook`.
