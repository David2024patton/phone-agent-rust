# internal/inventory

Classifies a list of file paths into a
language and kind inventory for a route or source.

Classification is pure path work: no file is opened, so an
inventory can be built from any path list a fetcher produced.
Binary and vendor paths are excluded by Build, reusing the
flatten package exclusion for binary formats so the two
packages never disagree on what counts as text.

## Public surface

Functions and methods: `Build`, `Detect`, `Summary`.

## Neighbors

Imports: `internal/flatten`, `internal/store`.
