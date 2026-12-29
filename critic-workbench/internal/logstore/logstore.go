// Package logstore is the run log store seam (Wave 2
// Lane J, 2026-12-09): the one module that owns the
// per-run diagnostic log record shape and every read and
// write of it. Before this lane the store lived inside
// internal/runexec as a private type, and its durable
// layer was wired by hand inside that package.
//
// A run's log is the snapshot of its diag events the run
// page reads back (GET /api/runs/{id}/logs). The store is
// two layers, the shape the pre-lane code had:
//
//   - an always-on in-memory layer holding each run's full
//     event snapshot, never trimmed;
//   - an optional durable layer behind the Backend seam,
//     holding one Record per run, trimmed to the
//     configured budget (TrimToBudget) so a long run's
//     stored log keeps its head and its tail.
//
// The durable backend is the operator's switch (config's
// RunLogBackend): "surreal" is the shipped default and is
// the pre-lane behavior byte for byte; "files" writes the
// same record bytes to one file per run; "memory" is no
// durable layer at all. An unknown value is a named
// refusal (config validation at boot, ErrUnknownBackend
// here), never a silent fall back to a backend the
// operator did not choose.
package logstore

import (
	"context"
	"sync"

	"criticworkbench/internal/diag"
)

// Backend names, the values config's RunLogBackend takes.
const (
	BackendSurreal = "surreal"
	BackendFiles   = "files"
	BackendMemory  = "memory"
)

// DefaultBudgetBytes is the persisted per-run log budget a
// store built without config carries: 140 KB. Production
// resolves the budget from config (RunLogBudgetBytes,
// CRITIC_RUN_LOG_BUDGET_BYTES), whose default is this same
// value (Lane 6 item 4, Critic 9, 2026-12-07).
const DefaultBudgetBytes = 140 * 1024

// Record is one run's persisted log record, the shape this
// module owns. It is the pre-lane shape verbatim: the
// SurrealID shadow field soaks up the record id the
// database injects on read (the persist seam's DTO
// discipline), and the events ride under their own key, so
// a record written before this lane reads back unchanged
// and a record written by any backend decodes the same.
type Record struct {
	SurrealID string       `json:"id,omitempty"`
	RunID     string       `json:"run_id"`
	Events    []diag.Event `json:"events"`
}

// Backend is the durable layer behind the seam, stated in
// storage verbs over Record values only: no database
// language and no table name appears in this interface.
// A backend stores one record per run, replaced whole on
// every PutRecord (a run's log is a snapshot, refreshed at
// every stage transition and at the terminal state).
type Backend interface {
	// PutRecord stores rec under rec.RunID, replacing any
	// record already held for that run.
	PutRecord(ctx context.Context, rec Record) error
	// GetRecord reads the record held for runID. The
	// second result is false when the backend holds none,
	// including when a stored record does not decode: the
	// store's read contract has one absent shape, the
	// pre-lane Load's semantics.
	GetRecord(ctx context.Context, runID string) (Record, bool, error)
}

// Store is the run log store: the in-memory snapshot layer
// in front of the durable Backend. It is safe for
// concurrent use. A nil Store is a valid no-op store:
// every method on it does nothing and reads empty, the
// guards the pre-lane call sites relied on.
type Store struct {
	mu      sync.RWMutex
	mem     map[string][]diag.Event
	backend Backend
	// backendName is the selected backend's name (one of
	// the Backend constants), reported whether or not the
	// durable layer could be built, so a surface can tell
	// "chosen but unavailable" from "never chosen".
	backendName string
	log         *diag.Logger
	// budgetBytes is the durable record's byte budget,
	// resolved from config at attach time.
	budgetBytes int
	// observe, when set, receives one observation per
	// Save: the backend name and an outcome ("saved",
	// "failed", or "dropped" when not even the trim marker
	// fit the budget and nothing was stored durably). Nil
	// is a quiet no-op, the house observe discipline.
	observe func(backend, outcome string)
}

// NewStore builds a memory-only store: the in-memory layer
// with no durable backend behind it, backend name
// "memory". Tests and bare constructions use it; Attach
// builds the configured store.
func NewStore(log *diag.Logger, budgetBytes int) *Store {
	return NewStoreWithBackend(log, budgetBytes, nil, BackendMemory)
}

// NewStoreWithBackend builds a store over a durable
// backend. A nil backend is the memory-only store under
// whatever name the caller reports.
func NewStoreWithBackend(log *diag.Logger, budgetBytes int, backend Backend, backendName string) *Store {
	if log == nil {
		log = diag.Discard("logstore")
	}
	if budgetBytes <= 0 {
		budgetBytes = DefaultBudgetBytes
	}
	if backendName == "" {
		backendName = BackendMemory
	}
	return &Store{
		mem:         make(map[string][]diag.Event),
		backend:     backend,
		backendName: backendName,
		log:         log,
		budgetBytes: budgetBytes,
	}
}

// Backend reports the selected backend's name.
func (s *Store) Backend() string {
	if s == nil {
		return ""
	}
	return s.backendName
}

// DurableConfigured reports whether a durable backend is
// attached behind the in-memory layer.
func (s *Store) DurableConfigured() bool {
	return s != nil && s.backend != nil
}

// BudgetBytes reports the durable record's byte budget.
func (s *Store) BudgetBytes() int {
	if s == nil {
		return 0
	}
	return s.budgetBytes
}

// SetObserver installs the metrics observation seam (one
// run_log_saves_total observation per Save, wired by the
// run engine to internal/metrics). It is set once at
// construction time by the wiring, before saves begin.
func (s *Store) SetObserver(fn func(backend, outcome string)) {
	if s == nil {
		return
	}
	s.observe = fn
}

func (s *Store) observeSave(outcome string) {
	if s.observe != nil {
		s.observe(s.backendName, outcome)
	}
}

// Save stores one run's event snapshot: the full snapshot
// in the in-memory layer, and, when a durable backend is
// attached, the budget-trimmed record behind it. The
// durable write is best effort by design (the pre-lane
// contract): a failure is a diag warning naming the run,
// never a pipeline failure, because the log is a record of
// the run, not a gate on it.
func (s *Store) Save(runID string, events []diag.Event) {
	if s == nil || runID == "" || len(events) == 0 {
		return
	}
	cp := append([]diag.Event(nil), events...)
	s.mu.Lock()
	s.mem[runID] = cp
	backend := s.backend
	s.mu.Unlock()

	if backend == nil {
		s.observeSave("saved")
		return
	}
	trimmed := TrimToBudget(runID, cp, s.budgetBytes)
	if len(trimmed) == 0 {
		s.observeSave("dropped")
		return
	}
	rec := Record{RunID: runID, Events: trimmed}
	if err := backend.PutRecord(context.Background(), rec); err != nil {
		if s.log != nil {
			s.log.Warn("runs", "run_logs_persist_failed", "per-run diagnostic logs were not persisted", "run_id", runID, "error", err.Error())
		}
		s.observeSave("failed")
		return
	}
	s.observeSave("saved")
}

// Load reads one run's stored events: the in-memory
// snapshot when the process holds one, else the durable
// record, which is then cached into memory. It returns
// nil when the store holds nothing for the run.
func (s *Store) Load(runID string) []diag.Event {
	if s == nil || runID == "" {
		return nil
	}
	s.mu.RLock()
	cached := s.mem[runID]
	backend := s.backend
	s.mu.RUnlock()
	if len(cached) > 0 {
		return append([]diag.Event(nil), cached...)
	}
	if backend == nil {
		return nil
	}
	rec, ok, err := backend.GetRecord(context.Background(), runID)
	if err != nil || !ok || len(rec.Events) == 0 {
		return nil
	}
	s.mu.Lock()
	s.mem[runID] = append([]diag.Event(nil), rec.Events...)
	s.mu.Unlock()
	return rec.Events
}
