# internal/sandbox

The microVM sandbox gate-run stage (Lane F, 2026-12-09). When a critic finding carries a candidate fix, this stage proves the fix the way a careful engineer would: it runs the repo's own build, lint, and test gates inside a throwaway microVM, once on the unpatched tree and once on the patched tree, and stores the paired results as the fix's provenance. Lane D attaches these records next to the pack provenance in the critic log; this package owns the stage, its records, and its switch.

## CPU and reference work only

Sandbox runs are CPU and reference work only. No GPU work ever routes into a guest: the engine seam has no GPU concept, the caps carry no device field, and nothing in this package may grow one. GPU checking belongs to the host-side lanes, never to a fork.

## Public surface

Types: `Engine`, `CreateSpec`, `ExecSpec`, `ExecResult`, `Caps`, `VolumeMount`, `NetworkPolicy`, `Stage`, `BakeRequest`, `BakeResult`, `CandidateRequest`, `GateSet`, `Options`, `GateRunRecord`, `GateResult`, `Records`, `Switch`, `ImageBaker`, `CLIBaker`, `MSBEngine`, `CommandRunner`, `Observer`.

Functions and methods: `EngineForConfig`, `NewStage`, `OptionsFromConfig`, `DetectLanguage`, `NewRecords`, `NewSwitch`, `NewMSBEngine`, `NewCLIBaker`, `Tail`, plus the Stage methods `BakeBase`, `RunCandidate`, `ReapOrphans`, `Posture`, `EngineName`, `EngineVersion`.

## How a candidate run flows

1. Posture: the deployment config opt-out (CRITIC_SANDBOX_ENABLED) and then the stored switch (ccw_setting `sandbox_stage`, default ON) decide whether the stage runs. An opted-out run is recorded `bypassed` with the layer and reason named; it is never a silent skip.
2. Reap: orphaned stage sandboxes (prefix `ccw-sbx-`) that no in-flight run owns are destroyed.
3. Bake (once per repo per process): a per-repo image is built from the toolchain image with the repo copied to /workspace (baked in, never host-mounted: the spike proved forks refuse host directory mounts), one sandbox is created with networking ON for this step only, the language's fetch step warms the dependency cache, the sandbox is snapshotted, and the bake sandbox is destroyed.
4. Fork: the candidate fork is created from the snapshot with networking OFF, the stage caps, and only the allowlisted guest environment (the allowlist is empty by default; no host environment leaks in).
5. Gates: build, lint, test (the language's configured commands) run on the unpatched tree, the candidate patch is applied with git apply, and the gates run again. A gate's non-zero exit is data on its result, not a stage failure.
6. Destroy: the fork is destroyed always, including on panic paths (recovered into a failed record), and the destroy is verified by listing.
7. Record: the settled record is stored through the persist seam.

## Gate-run record shape (ccw_sandbox_gate_run)

One record per candidate run: id (`sandbox-gate-run-...`), the panel run id and finding id it belongs to (nullable until Lane D binds them), owner, state (`completed`, `bypassed`, `unavailable`, `failed`), the bypass or unavailable reason when the state carries one, engine name and version, the baked image, the repo reference, the language, the caps used, the candidate patch's byte count and SHA-256 fingerprint (the patch content itself is never stored), the before and after gate results (per gate: command, exit code, duration, output tail capped by config, timed-out flag, skipped flag), a destroy error when the fork's destroy failed, a stage error when the run failed, and start/finish timestamps. This record is the gate provenance Lane D attaches next to pack provenance.

## Hardening (all enforced, none optional)

- Networking OFF for every gate run; the bake is the only networked step and it is a separate named operation on a sandbox that is destroyed before any candidate exists.
- No host environment in the guest beyond the configured allowlist (empty by default).
- Writable areas are /workspace and /tmp inside the guest; isolation comes from throwaway forks and engine-owned volumes, never host mounts (the guest root has no read-only switch, per the spike).
- Hard caps from config: vCPUs, RAM, PID rlimit, per-gate and per-run wall-clock timeouts, output tail cap, candidate patch cap.
- Every fork destroyed after its run, verified by listing; leftovers reaped at the next run's start.
- The stage degrades honestly: an unconfigured store, an unbuilt engine, or an unreachable engine records `unavailable` or keeps the record in memory, never a fake pass.

## Engine seam

`Engine` is the narrow seam (create, snapshot, fork, fork-from-snapshot, exec, destroy, list, version). Microsandbox is the built implementation, over the msb 0.8.4 CLI through an exec seam (see the lane record for why the Go SDK was not bound: the SDK is a CGO FFI binding end to end and the workbench builds CGO_ENABLED=0). Raw Firecracker is the named fallback the seam admits without harness changes; it validates as an engine name and returns ErrEngineNotBuilt until someone builds it.

## Neighbors

Imports: `internal/config`, `internal/diag`, `internal/idgen`, `internal/secrets`. Doors live in `internal/sandboxdoors`.
