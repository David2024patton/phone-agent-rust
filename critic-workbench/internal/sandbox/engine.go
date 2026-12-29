package sandbox

import "context"

// Engine is the seam every sandbox engine sits behind
// (Lane F). The orchestrator speaks only this interface, so
// swapping the engine never touches the harness: today
// Microsandbox implements it (msb.go, through the msb CLI),
// and raw Firecracker is the named fallback a future
// implementation drops into the same shape (its price, from
// the spike: a hand-built kernel and rootfs, hand-driven
// socket API calls, root-created TAP devices, and the jailer
// as a permanent root-level helper, which is exactly why it
// is the fallback and not the first engine).
//
// Implementations must honor the hardening the types carry:
// a create or fork with NetworkNone must produce a guest
// with no network at all, caps are hard limits, and Destroy
// must leave nothing of the sandbox behind.
type Engine interface {
	// Name is the engine's identity, recorded on every
	// gate-run record ("microsandbox"; the fallback will
	// report "firecracker").
	Name() string
	// Version reports the engine's own version string
	// ("0.8.4" for the msb the spike pinned). It doubles as
	// the reachability probe: an error here means the
	// stage records itself unavailable, never a pass.
	Version(ctx context.Context) (string, error)
	// Create makes one sandbox from an image. It does not
	// run any command in it.
	Create(ctx context.Context, spec CreateSpec) error
	// Snapshot captures a durable full snapshot of a
	// sandbox under a snapshot group name (the spike's
	// one-time 1.76 s cost, paid at bake, never per fork).
	Snapshot(ctx context.Context, sandbox, group string) error
	// SnapshotGroupExists reports whether a snapshot group
	// name is already taken at the engine. Groups are
	// immutable once created (the msb CLI refuses a second
	// create into the same group), so the stage probes
	// before it snapshots: a durable group can outlive the
	// process that baked it.
	SnapshotGroupExists(ctx context.Context, group string) (bool, error)
	// RemoveSnapshotGroup deletes a whole snapshot group,
	// freeing its name for a fresh snapshot. The stage
	// calls it only to replace a group it is about to
	// recreate during a rebake, never as a cleanup sweep.
	RemoveSnapshotGroup(ctx context.Context, group string) error
	// Fork clones a RUNNING sandbox under a new name.
	// Implementations apply the caps where the engine
	// supports setting them at fork time; the msb CLI fork
	// inherits the source's shape, and the stage creates
	// its bases at the stage caps so inheritance and the
	// configured caps agree. The msb fork also inherits
	// the source's host-backed resources (proxy, TLS, and
	// secret bindings) and the CLI refuses it when the
	// source carries any of those without explicit
	// authorization (landing live check), which is why
	// the stage's candidates never come from Fork: they
	// come from ForkSnapshot, below.
	Fork(ctx context.Context, source, name string, caps Caps) error
	// ForkSnapshot creates a fresh sandbox from a snapshot
	// group: the stage's per-candidate fork (spike: create
	// from snapshot plus first exec, 0.319 s). The spec's
	// network and caps are set at this create, which is
	// what lets a snapshot taken during the networked bake
	// produce terminally offline candidate forks.
	ForkSnapshot(ctx context.Context, group string, spec CreateSpec) error
	// Exec runs one argument vector inside a sandbox and
	// returns its exit code and captured output.
	Exec(ctx context.Context, spec ExecSpec) (ExecResult, error)
	// Destroy removes a sandbox completely. It is
	// idempotent at the stage level: destroying an absent
	// sandbox is not an error worth failing a run over,
	// and implementations say so by returning nil.
	Destroy(ctx context.Context, name string) error
	// List names every sandbox the engine knows, so the
	// stage can verify a destruction and reap orphans.
	List(ctx context.Context) ([]SandboxInfo, error)
}
