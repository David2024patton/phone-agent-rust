package ruleengine

import (
	"encoding/json"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// SnapshotRecord is one ccw_engine_snapshot row: a run's
// TargetSnapshot, stored per run so the self-learning loop
// can auto-verify a distilled candidate against the exact
// snapshot its source finding came from (spec section 6
// step 3). The snapshot lives in its own table, not inside
// the run row: run hydration loads every run row at boot,
// and snapshots run up to the engine's 16 MB byte cap.
type SnapshotRecord struct {
	RunID         string          `json:"run_id"`
	OwnerID       string          `json:"owner_id"`
	SnapshotJSON  json.RawMessage `json:"snapshot_json"`
	CreatedAt     time.Time       `json:"created_at"`
	FormatVersion int             `json:"format_version"`
}

// SnapshotStore holds per-run snapshots in memory with an
// optional persistence hook, the same shape as the rule
// store and the outcomes store: the cmd layer hydrates it
// from ccw_engine_snapshot at boot and sets OnPut to write
// records back.
type SnapshotStore struct {
	mu    sync.RWMutex
	snaps map[string]SnapshotRecord
	log   *diag.Logger

	// OnPut, when set, persists one record after a save.
	OnPut func(SnapshotRecord) error
}

// NewSnapshotStore builds an empty snapshot store.
func NewSnapshotStore(log *diag.Logger) *SnapshotStore {
	if log == nil {
		log = diag.Discard("ruleengine")
	}
	return &SnapshotStore{snaps: map[string]SnapshotRecord{}, log: log}
}

// Save stores one run's snapshot (replacing any earlier
// save for the run) and persists it. A marshal failure is
// returned to the caller; a persistence failure is logged
// and the in-memory copy still serves the learning loop.
func (s *SnapshotStore) Save(owner, runID string, snap Snapshot) error {
	raw, err := json.Marshal(snap)
	if err != nil {
		return err
	}
	rec := SnapshotRecord{
		RunID:         runID,
		OwnerID:       owner,
		SnapshotJSON:  raw,
		CreatedAt:     time.Now().UTC(),
		FormatVersion: 1,
	}
	s.mu.Lock()
	s.snaps[runID] = rec
	s.mu.Unlock()
	if s.OnPut != nil {
		if err := s.OnPut(rec); err != nil {
			s.log.Warn("ruleengine", "engine_snapshot_persist_failed",
				"run snapshot persisted in memory only",
				"run_id", runID, "error", err.Error())
		}
	}
	return nil
}

// LoadRecord inserts or replaces one record without firing
// OnPut. It is the hydration path.
func (s *SnapshotStore) LoadRecord(rec SnapshotRecord) {
	if rec.RunID == "" {
		return
	}
	s.mu.Lock()
	s.snaps[rec.RunID] = rec
	s.mu.Unlock()
}

// Get returns the parsed snapshot saved for a run.
func (s *SnapshotStore) Get(runID string) (Snapshot, bool) {
	s.mu.RLock()
	rec, ok := s.snaps[runID]
	s.mu.RUnlock()
	if !ok {
		return Snapshot{}, false
	}
	var snap Snapshot
	if err := json.Unmarshal(rec.SnapshotJSON, &snap); err != nil {
		s.log.Refuse("ruleengine", "engine_snapshot_parse_failed",
			"stored run snapshot does not parse and was skipped",
			"run_id", runID, "error", err.Error())
		return Snapshot{}, false
	}
	return snap, true
}
