# internal/verify

Is the proof engine for the workbench trust gate.

Purpose: knowledge is only tagged proven_working when it was
actually RUN and passed. This module produces the proof. Nothing
here trusts a claim: it executes the script, captures what the
process really printed and how it really exited, hashes the
output, and stamps the time. If the run did not happen, or did
not pass, the Proof says so in plain fields a caller can store
beside the knowledge chunk it describes.

Design rules:
- A failing script is a result, not a runner failure: a
non-zero exit comes back as a Proof with Passed=false and a
nil error. Only runner failures (missing file, unsupported
extension, timeout, spawn failure) return a non-nil error.
- Output is capped at 64 KiB so a runaway script cannot flood
the store. The hash covers exactly what was captured, so a
stored proof can always be recomputed from the same bytes.
- ExitCode is -1 whenever the process could not produce one,
for example a timeout kill, so -1 is never confused with a
real exit status.
- RunScript inherits the caller's environment, which is only
safe for material the operator already trusts. RunScriptEnv
replaces the environment wholesale with exactly the entries
the caller supplies, so a run over untrusted material can be
kept away from the server's own secrets (API keys, database
credentials) that live in the server process environment.

## Public surface

Types: `Proof`.

Functions and methods: `HashFile`, `RunScript`, `RunScriptEnv`, `Write`.

Constants and variables: `DefaultTimeout`, `FormatVersion`, `MaxOutputBytes`.
