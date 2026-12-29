# internal/cortexdoors

Cortex knowledge graph HTTP doors: the graph read surface the console renders. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `GraphEdge`, `GraphNode`, `Host`, `PromotedChunkProbe`, `PromotedSourceGroup`, `SearchResult`, `Service`.

Functions and methods: `FailureCategory`, `GroupPromotedChunks`, `HandleCortexGraph`, `HandleCortexSearch`, `New`, `SearchCortexRaw`, `SearchRaw`.

Constants and variables: `GraphPromotedSource`.

## Neighbors

Imports: `internal/acctdoors`, `internal/auth`, `internal/cortexclient`, `internal/diag`, `internal/ingest`, `internal/limit`, `internal/persist`, `internal/webapi`.
