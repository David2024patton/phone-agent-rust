package logstore

import (
	"context"
	"encoding/json"
	"fmt"

	"criticworkbench/internal/persist"
)

// TableRunLog is the run log table in the persistence
// seam. The name lives only in this backend: the Backend
// interface and the Store never see it.
const TableRunLog = "ccw_run_log"

// surrealBackend is the SurrealDB plug behind the seam,
// over the persistence seam's record store (the shape
// internal/persist owns for every domain). It is the
// shipped default backend and reproduces the pre-lane
// store's database behavior exactly: Put of the whole
// record under the run id, Get of the same, and a stored
// record that does not decode reads as absent, the
// pre-lane Load's semantics kept deliberately.
type surrealBackend struct {
	records persist.RecordStore
}

// NewSurrealBackend builds the SurrealDB backend over a
// record store. A nil record store builds a backend that
// is never attached (Attach leaves the durable layer off
// instead); the constructor itself does not refuse, so
// tests can state the shape plainly.
func NewSurrealBackend(records persist.RecordStore) Backend {
	return &surrealBackend{records: records}
}

func (b *surrealBackend) PutRecord(ctx context.Context, rec Record) error {
	if b.records == nil {
		return fmt.Errorf("logstore: the surreal run log backend has no record store")
	}
	if err := b.records.Put(ctx, TableRunLog, rec.RunID, rec); err != nil {
		return fmt.Errorf("logstore: storing the run log for %s: %w", rec.RunID, err)
	}
	return nil
}

func (b *surrealBackend) GetRecord(ctx context.Context, runID string) (Record, bool, error) {
	if b.records == nil {
		return Record{}, false, fmt.Errorf("logstore: the surreal run log backend has no record store")
	}
	raw, ok, err := b.records.Get(ctx, TableRunLog, runID)
	if err != nil {
		return Record{}, false, fmt.Errorf("logstore: reading the run log for %s: %w", runID, err)
	}
	if !ok {
		return Record{}, false, nil
	}
	var rec Record
	if err := json.Unmarshal(raw, &rec); err != nil {
		// The pre-lane Load collapsed a record that does
		// not decode to "no persisted log" rather than
		// failing the read; the seam keeps that contract.
		return Record{}, false, nil
	}
	return rec, true, nil
}
