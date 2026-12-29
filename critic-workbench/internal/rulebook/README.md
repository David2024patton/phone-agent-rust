# internal/rulebook

Carries the Critic rulebook inside the
workbench: the manifest, the five checklists, the reference
files, the calibration set, and the Critic SOUL routing rules,
extracted whole from the Critic repo and embedded in the binary
as data (PLAN S13, TODO T-E.1).

The bundle is versioned by the manifest registryHash. Every
report the panel produces can stamp that hash and name the exact
rulebook it was judged against. Bundle updates arrive as new
full-text copies of the Critic repo and replace the bundle whole
through scripts/extract-rulebook.py; nothing in the bundle is
hand edited.

Loading is strict and loud. A bundle whose stamp, manifest, or
checklists do not validate is refused whole, with the refusal on
the diag channel and a typed error to the caller: a panel that
judges against a half-loaded rulebook would be worse than one
that refuses to run.

## Public surface

Types: `Gate`, `Item`, `ManifestSummary`, `Rulebook`, `Stack`, `Stamp`, `Tool`.

Functions and methods: `Calibration`, `ItemByID`, `ItemCount`, `Items`, `Lenses`, `Load`, `Manifest`, `References`, `Soul`, `Stamp`.

Constants and variables: `ErrInvalidBundle`, `LensOrder`.

## Neighbors

Imports: `internal/diag`.
