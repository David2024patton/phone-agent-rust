# internal/toolcat

Is the catalog of external code checking
tools the Critic can run against a repo inside the runner
sandbox. The list follows CodeRabbit's published tool
catalog (docs.coderabbit.ai/tools/list, read 2026-11-09):
the same open source linters, pattern scanners, secret
scanners, and security analyzers their review pipeline
runs, recorded here as data the workbench routes by the
repo inventory exactly the way the T-H.21 runner packs
route.

Design rules:

- This package is catalog data only. Nothing here
executes a tool; the execution wave looks a tool up,
resolves its Binary in the scrubbed runner
environment, and runs it as one recorded step in the
precheck stage, ahead of the panel.
- Every entry records the tool's license, in SPDX form,
before the tool ships in the runner image. An entry
whose license could not be confirmed at catalog time
carries License "unknown" and a source comment saying
it must be verified before the tool ships; an unknown
license never reads as an open one. Tools invoked as
separate binaries (TruffleHog, AGPL-3.0-only) are
never linked into workbench code.
- A tool with an empty Binary has no single command
line binary in this shape (a library, a service, a
module for another shell). The runner treats an empty
Binary as not runnable and degrades the tool to a
named skip: "skipped, not passed", never a silent
pass and never a failure of the run.
- Tools never fail the run, with one named
exception (Lane 5 item 5, Critic 7, 2026-12-07):
a tool marked Required that is missing, cannot
start, or times out records its step as skipped
AND not passed, so the evidence pack's verdict is
not-pass until the required scanner actually runs.
Every other tool follows the standing rule:
missing, cannot start, times out, or exits
non-zero is evidence for the panel, recorded like
the runner packs record it, and the panel's
evidence gate decides what survives. A required
tool that runs and exits non-zero is a real
failure step, exactly like any other tool.
- Args are conservative and read-only: no autofix, no
writes, no network flags. Where a tool needs a file
list, a ruleset, or a build command rather than a
directory, Args stays nil and the entry's source
comment says the execution wave's pack glue supplies
it; a placeholder argument would be fake precision.
- Languages are the inventory package's language keys
(internal/inventory). Cross-cutting tools that apply
to a whole repo carry the single pseudo key "all".
Languages the inventory has no key for (PHP, Ruby,
Java, shell, SQL, and the rest) land in "other",
which is honest routing today; refinements land with
the inventory if it ever grows those keys.

## Public surface

Types: `Tool`.

Functions and methods: `Categories`, `Lookup`, `Runnable`, `ToolsForLanguage`.

Constants and variables: `AllLanguages`, `Catalog`, `CategoryInfrastructure`, `CategoryLanguage`, `CategoryMultipurpose`, `CategoryPrivacy`, `CategorySecrets`, `CategoryVulnerability`.
