# internal/diffparse

Parses unified diffs (the GitHub API's
diff media type) into per-file summaries: which file each
hunk belongs to, the new-side line numbers the added lines
land on, and how many hunks the file carries. It is pure
text work with no I/O, so the diff run fetcher and any
later review poster share one parser shape.

This package exists because internal/ghreview (the GitHub
review posting lane) had not landed when diff runs were
built; ghreview should adopt this parser rather than grow
a second one.

## Public surface

Types: `FileDiff`.

Functions and methods: `DisplayPath`, `Parse`.
