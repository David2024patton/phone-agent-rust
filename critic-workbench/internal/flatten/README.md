# internal/flatten

Splits raw text from a file or URL source into
versioned blocks at heading and file seams.

Each block carries a Passport naming exactly where it came from, so
later stages never have to guess provenance. Binary and vendor paths
are refused here through IgnorePath: they are not flattened as text.
In particular .pdf is ignored by this package because it belongs to
the parse package extractor seam, not to text flattening.

## Public surface

Types: `Block`, `Passport`.

Functions and methods: `FlattenText`, `IgnorePath`, `KindForName`.

Constants and variables: `DefaultMaxBlockBytes`, `ErrOversize`, `FormatVersion`, `KindFile`, `KindURL`.
