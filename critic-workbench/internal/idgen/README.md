# internal/idgen

Mints the workbench's prefixed record IDs
(modularity lane, Lane 8, Critic 8): one helper every
module shares instead of the copy the flat package's
callers all reached into package main for. The shape is
unchanged: prefix, UTC nanoseconds, and a random suffix
(a process counter when the random source fails).

## Public surface

Functions and methods: `NewPrefixedID`.
