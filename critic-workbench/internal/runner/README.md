# internal/runner

Is phase 1 of the throwaway machine: before any
critic judges a repo, the runner executes the repo's own gates
in a sealed scratch copy and records what really happened.

Purpose: the panel today judges a repo from its file names and
README, so it guesses about behavior it never observed. This
package produces the execution half of the future evidence
pack: resolve the target to an exact commit, copy it into a
fresh scratch dir, discover the repo's declared gates, run
them, and record a StepResult for every step, pass or fail.
A caller that wants a verdict from behavior reads the pack:
EvidencePack.OK is true only when every required step passed,
and a repo with no discoverable gates says so in a recorded
step instead of passing silently.

Design rules, mirrored from the verify proof engine and the
gate proof source (cmd/workbench/gate_runner.go):
- A failing gate is a result, not a runner failure: it comes
back as a StepResult with Passed=false, the real exit code,
and a nil top-level error. Only runner failures (bad
source, clone failure, missing git) return an error.
- Executions never inherit the server environment. Every
child runs with the scrubbed environment the gate
proofs use: a plain PATH, HOME set to the clone, and a
fixed locale, so no server credential can reach it.
Two deliberate additions ride along (Lane 5 item 4,
2026-12-07): the toolchain directory the caller pins
through Options.ToolchainDir is prepended to that PATH,
because a gate inside the clone cannot find go or
gofmt from a scratch HOME; and CCW_RUNNER_CHILD=1
marks every child as a runner child, so a test that
would re-enter the runner against its own repo (the
workbench's self proof) can stand down instead of
recursing into its own clone forever.
- Combined output is capped at 64 KiB, exactly like verify,
and each step records the SHA-256 of what was captured, so
a stored pack can be recomputed byte for byte.
- Every child leads its own process group (Setpgid, the
walker pattern in cmd/walker). On timeout the whole group
is SIGKILLed, so a gate that spawns helpers cannot leave
orphans holding the pipes.
- The whole pack runs under one deadline, 8 minutes by
default: David's ruling is that a failed or timed-out
harness blocks the verdict, so a run must end, not hang.
- The scratch clone is deleted when the run returns unless
Options.KeepWork is set. The EvidencePack survives either
way; it is the deliverable, the clone is the scaffolding.

## Public surface

Types: `EvidencePack`, `Options`, `Source`, `StepResult`, `ToolFinding`, `ToolFindings`.

Functions and methods: `DiscoverGates`, `EffectiveStatus`, `Run`, `Write`.

Constants and variables: `DefaultCloneTimeout`, `DefaultDartPackTimeout`, `DefaultDeadline`, `DefaultGateTimeout`, `DefaultGoPackTimeout`, `DefaultPythonPackTimeout`, `DefaultRustPackTimeout`, `DefaultVulnDBDir`, `FormatVersion`, `KEVBadge`, `MaxFindingsPerTool`, `MaxOutputBytes`, `MaxOutputTail`, `MaxPacks`, `MaxToolPacks`, `MaxTrivyImageScans`, `ReasonNoGates`, `StepClone`, `StepFailed`, `StepGates`, `StepPassed`, `StepResolve`, `StepSkipped`.

## Neighbors

Imports: `internal/diag`, `internal/inventory`, `internal/store`, `internal/toolcat`.
