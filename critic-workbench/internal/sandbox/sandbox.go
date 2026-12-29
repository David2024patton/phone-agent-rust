// Package sandbox is the Critic Workbench's microVM gate
// stage (Lane F, 2026-12-09). Until this lane the critic read
// code and reasoned about it; the stage gives it hands. For a
// candidate fix it forks a disposable microVM from a baked,
// dependency-warm snapshot of the target repo, runs the repo's
// own gates (build, lint, test) inside the fork with the
// network off, first on the unpatched tree and then on the
// patched tree, and stores the real gate output as a gate-run
// record: the gate provenance Lane D attaches to a finding
// next to its pack provenance.
//
// The engine sits behind the Engine seam in engine.go.
// Microsandbox (driven through its msb CLI, see msb.go) is
// the first engine; raw Firecracker is the named fallback the
// seam admits without harness changes, and it is deliberately
// not built in this lane. The spike that proved the shape
// (ubuntu-server, msb 0.8.4: cold boot median 0.574 s, fork
// median 0.534 s, in-guest go build/vet/test green with the
// network off) is recorded in the lane record and in
// SPIKE.md beside it.
//
// GPU caveat, stated plainly: sandbox runs are CPU and
// reference work only. Nothing in this package routes GPU
// work into a guest, and no gate command set may assume a
// GPU exists inside one.
//
// Hardening is the orchestrator's job and none of it is
// optional: gate runs execute with networking OFF (the bake
// is the only networked step, and it is a separate named
// operation); no host environment enters a guest beyond an
// explicit name allowlist that defaults to empty; guests get
// hard CPU, RAM, PID, and wall-clock caps from config; the
// repo reaches the guest baked into an image or through
// engine-owned volumes, never through a host directory mount
// (the spike proved forks refuse host mounts without a
// dangerously named inherit flag); and every fork is
// destroyed after its run, with destruction verified by
// listing and an orphan reaper sweeping stage-owned
// leftovers at the start of the next run.
package sandbox

import (
	"errors"
	"fmt"
	"time"
)

// Module is the diag module name every event in this package
// carries.
const Module = "sandbox"

// NamePrefix marks every sandbox this stage creates. The
// orphan reaper destroys only names carrying it, so a sandbox
// a human made by hand on the same runner is never touched.
const NamePrefix = "ccw-sbx-"

// NetworkPolicy is a sandbox's network posture. The bake is
// the only operation that may hold NetworkOn; every gate run
// holds NetworkNone, terminally.
type NetworkPolicy string

const (
	// NetworkNone is the terminal no-network policy: the
	// guest has no routes and DNS does not resolve (spike
	// proof: curl exit 6, getent exit 2).
	NetworkNone NetworkPolicy = "none"
	// NetworkOn is full networking, used ONLY by the bake's
	// dependency fetch step.
	NetworkOn NetworkPolicy = "on"
)

// Caps are the hard limits one sandbox lives under. Every
// field comes from config; the stage passes them verbatim to
// the engine on every create and fork, and records them on
// every gate-run record.
type Caps struct {
	CPUs       int `json:"cpus"`
	MemoryMB   int `json:"memory_mb"`
	PIDLimit   int `json:"pid_limit"`
	TimeoutSec int `json:"timeout_sec"` // per-exec wall clock the engine enforces
}

// Validate refuses a caps set with a hole in it: a zero
// anywhere would silently mean "unbounded" at the engine.
func (c Caps) Validate() error {
	if c.CPUs < 1 || c.MemoryMB < 1 || c.PIDLimit < 1 || c.TimeoutSec < 1 {
		return fmt.Errorf("sandbox: caps %+v carry a non-positive field; every cap must be a real bound", c)
	}
	return nil
}

// VolumeMount is one engine-owned named volume mounted into
// a guest. Host directory mounts are deliberately not
// representable in this type: the spike proved a fork refuses
// them, so the seam does not offer them.
type VolumeMount struct {
	Volume   string `json:"volume"`
	Path     string `json:"path"`
	ReadOnly bool   `json:"read_only"`
}

// CreateSpec is one sandbox creation.
type CreateSpec struct {
	Name    string
	Image   string
	Caps    Caps
	Network NetworkPolicy
	// Env is the guest environment. The orchestrator builds
	// it from the caller's map filtered through the guest
	// env allowlist; engines never read the host environment
	// themselves.
	Env     map[string]string
	Volumes []VolumeMount
}

// ExecSpec is one command run inside a sandbox.
type ExecSpec struct {
	Sandbox string
	// Argv is the exact argument vector, no shell. Gate
	// commands arrive as []string{"sh", "-c", cmd} from the
	// orchestrator, so a gate string is data, never a host
	// shell line.
	Argv []string
	// Env is the guest environment for THIS exec. It is
	// part of the seam contract: an engine must apply it
	// to the exec, never silently drop it (the msb engine
	// renders it as --env pairs ahead of the sandbox
	// name). The orchestrator passes the same allowlisted
	// map it puts on the create and fork specs.
	Env map[string]string
	// Timeout is the wall clock for this one exec; the
	// engine enforces it and the orchestrator's context
	// carries the same bound as a second belt.
	Timeout time.Duration
}

// ExecResult is one finished exec.
type ExecResult struct {
	ExitCode int
	Stdout   string
	Stderr   string
	Duration time.Duration
	TimedOut bool
}

// SandboxInfo is one sandbox as an engine lists it.
type SandboxInfo struct {
	Name  string
	Image string
	State string
}

// ErrEngineNotBuilt marks an engine name the seam admits but
// this build does not implement (today: firecracker, the
// named fallback). The stage records it as an unavailable
// state, never as a pass.
var ErrEngineNotBuilt = errors.New("sandbox: engine named but not built in this build")

// ErrUnavailable marks the stage being unable to run for an
// environmental reason (no engine binary, no KVM, engine
// unreachable). Candidate runs record it on the gate-run
// record's state instead of failing the caller's run.
var ErrUnavailable = errors.New("sandbox: stage unavailable")

// Tail returns the last limit bytes of s, cut on a rune
// boundary, for gate output tails on records. A limit at or
// below zero returns s whole (the caller validated it).
func Tail(s string, limit int) string {
	if limit <= 0 || len(s) <= limit {
		return s
	}
	cut := len(s) - limit
	for cut < len(s) && (s[cut]&0xC0) == 0x80 {
		cut++
	}
	return s[cut:]
}
