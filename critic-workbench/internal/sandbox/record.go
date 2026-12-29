package sandbox

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"
	"time"
)

// Gate-run records: the stage's stored provenance. One
// record per candidate run, written when the run settles
// (completed, bypassed, unavailable, or failed), holding the
// real gate output of the unpatched tree (Before) and the
// patched tree (After) side by side. Lane D attaches a
// record to a finding through RunID and FindingID; both are
// caller-supplied and may be set after the fact by the
// binding, never invented by the stage.

// TableGateRun is the SurrealDB table holding gate-run
// records.
const TableGateRun = "ccw_sandbox_gate_run"

// Gate-run record states. A record is written in exactly one
// of these; "completed" is the only one that means gates
// actually ran.
const (
	StateCompleted   = "completed"
	StateBypassed    = "bypassed"    // the switch posture opted out; BypassReason says which layer and why
	StateUnavailable = "unavailable" // engine or runner unreachable; UnavailableReason says what was missing
	StateFailed      = "failed"      // the stage ran and something in it broke; Error says what
)

// GateResult is one gate's real outcome inside one fork.
type GateResult struct {
	Gate       string `json:"gate"`    // build, lint, or test (the GateSet's names)
	Command    string `json:"command"` // the gate command as run, shell string form
	ExitCode   int    `json:"exit_code"`
	DurationMS int64  `json:"duration_ms"`
	// OutputTail is the tail of the gate's combined output,
	// capped at the configured SandboxOutputTailBytes when
	// the record was written.
	OutputTail string `json:"output_tail"`
	TimedOut   bool   `json:"timed_out"`
	// Skipped marks a gate the language's set leaves empty
	// (no lint command configured, for example). A skipped
	// gate is recorded, never silently absent.
	Skipped bool `json:"skipped,omitempty"`
}

// GateRunRecord is the stored shape of one candidate run.
// The SurrealID shadow field follows the persist DTO
// discipline: SurrealDB injects its own record id under
// "id" on read, and the shadow soaks it up so the explicitly
// tagged ID field always wins.
type GateRunRecord struct {
	SurrealID string `json:"id,omitempty"`
	ID        string `json:"ID"`

	// Linkage (Lane D binds these): the panel run and the
	// finding this gate run proves something about. Empty
	// until bound.
	RunID     string `json:"run_id,omitempty"`
	FindingID string `json:"finding_id,omitempty"`
	Owner     string `json:"owner,omitempty"`

	State             string `json:"state"`
	BypassReason      string `json:"bypass_reason,omitempty"`
	UnavailableReason string `json:"unavailable_reason,omitempty"`

	Engine        string `json:"engine"`
	EngineVersion string `json:"engine_version,omitempty"`
	Image         string `json:"image"`
	// RepoRef is the caller's label for what was baked
	// (repo identity plus commit, as the caller knows it).
	RepoRef  string `json:"repo_ref"`
	Language string `json:"language"`

	Caps Caps `json:"caps"`

	// The candidate patch's fingerprint: its size and
	// SHA-256, never its content.
	PatchBytes  int    `json:"patch_bytes,omitempty"`
	PatchSHA256 string `json:"patch_sha256,omitempty"`

	Before []GateResult `json:"before,omitempty"`
	After  []GateResult `json:"after,omitempty"`

	// DestroyError records a fork destruction that failed;
	// the orphan reaper retries it on the next run, and the
	// record says so instead of pretending cleanup happened.
	DestroyError string `json:"destroy_error,omitempty"`
	Error        string `json:"error,omitempty"`

	StartedAt     time.Time `json:"started_at"`
	FinishedAt    time.Time `json:"finished_at"`
	FormatVersion int       `json:"format_version"`
}

// RecordStore is the slice of the workbench database client
// the stage's records use. *surrealdb.Client satisfies it,
// and the persist package's fakes satisfy it in tests.
type RecordStore interface {
	Put(ctx context.Context, table, id string, record any) error
	Get(ctx context.Context, table, id string) (json.RawMessage, bool, error)
	GetAll(ctx context.Context, table string) ([]json.RawMessage, error)
	Delete(ctx context.Context, table, id string) error
}

// Records stores gate-run records over a RecordStore. A nil
// Records, or one over a nil store, is the unconfigured
// state: Save is a no-op that reports false, mirroring how
// the judge route switch behaves with no database, so the
// stage still returns its in-memory record to the caller.
type Records struct {
	store RecordStore
}

// NewRecords builds the record store.
func NewRecords(store RecordStore) *Records {
	return &Records{store: store}
}

// Configured reports whether records persist.
func (r *Records) Configured() bool { return r != nil && r.store != nil }

// Save writes one record. It reports whether the record
// persisted; a false with a nil error means unconfigured.
func (r *Records) Save(ctx context.Context, rec GateRunRecord) (bool, error) {
	if !r.Configured() {
		return false, nil
	}
	if rec.ID == "" {
		return false, fmt.Errorf("sandbox: gate-run record carries no ID")
	}
	stored := rec
	stored.SurrealID = "" // the shadow is read-side only
	if err := r.store.Put(ctx, TableGateRun, rec.ID, stored); err != nil {
		return false, fmt.Errorf("sandbox: store gate-run record: %w", err)
	}
	return true, nil
}

// Get reads one record by ID.
func (r *Records) Get(ctx context.Context, id string) (GateRunRecord, bool, error) {
	if !r.Configured() {
		return GateRunRecord{}, false, nil
	}
	raw, found, err := r.store.Get(ctx, TableGateRun, id)
	if err != nil {
		return GateRunRecord{}, false, fmt.Errorf("sandbox: read gate-run record: %w", err)
	}
	if !found {
		return GateRunRecord{}, false, nil
	}
	var rec GateRunRecord
	if err := json.Unmarshal(raw, &rec); err != nil {
		return GateRunRecord{}, false, fmt.Errorf("sandbox: decode gate-run record %s: %w", id, err)
	}
	return rec, true, nil
}

// ListForRun returns every gate-run record bound to a panel
// run, oldest first. Until Lane D binds records it returns
// only records whose caller already supplied the run ID.
func (r *Records) ListForRun(ctx context.Context, runID string) ([]GateRunRecord, error) {
	if !r.Configured() {
		return nil, nil
	}
	raws, err := r.store.GetAll(ctx, TableGateRun)
	if err != nil {
		return nil, fmt.Errorf("sandbox: list gate-run records: %w", err)
	}
	var out []GateRunRecord
	for _, raw := range raws {
		var rec GateRunRecord
		if err := json.Unmarshal(raw, &rec); err != nil {
			return nil, fmt.Errorf("sandbox: decode gate-run record: %w", err)
		}
		if rec.RunID == runID {
			out = append(out, rec)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].StartedAt.Before(out[j].StartedAt) })
	return out, nil
}
