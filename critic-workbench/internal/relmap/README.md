# internal/relmap

Builds a repo's relation map: for every
file in a clone, the imports it declares, the route paths
and table names its text names, and the edges between repo
files those imports resolve to (TODO T-H.22).

The map is the context engine for the diff run wave: a
change in one file lights up everything that imports it,
and the survey cache (cmd/workbench/survey.go) stores one
map per repo commit so later runs never re-survey from
zero. Findings stay cold-start; only this survey is cached,
which is Chris and Vivienne's rule 4 as adopted 2026-11-09.

Honesty rules:

- Extraction is heuristic and says so. Go imports come
from the real parser (go/parser, imports only). The
other languages use line scanners over import-shaped
lines. Routes are string literals with the common
/api/ or /v1/ prefixes plus Go http.Handle first
arguments. Tables are FROM, JOIN, INTO, and UPDATE
names in .sql files and in Go file text (where SQL
lives in string literals; the scan reads the file
text, so a comment naming a table counts too: the map
is a hint layer, never evidence).
- Every file in the clone gets an entry, scanned or not,
so a later dead-file analysis has the full census.
- Caps are hard: at most MaxFiles files and MaxEdges
edges. Crossing one stops the build at the cap and
marks the map Truncated rather than failing, so a huge
repo yields a partial map that says it is partial.
- Output is deterministic: files sorted by path, every
list sorted and deduped, edges sorted by from then to.

## Public surface

Types: `DiagramStats`, `FileRelations`, `Options`, `RelMap`, `ResolvedEdge`, `RiskAssessment`, `RiskLevel`, `Survey`, `WiringFinding`, `WiringStats`.

Functions and methods: `AuditWiring`, `Build`, `BuildWithOptions`, `FileLinkHeader`, `RenderDiagram`, `RenderDiagramWithStats`, `RenderWiringAudit`, `ScoreFileRisk`.

Constants and variables: `DefaultMaxEdges`, `DefaultMaxFiles`, `FormatVersion`, `RiskHigh`, `RiskLow`, `RiskStandard`.

## Neighbors

Imports: `internal/store`.
