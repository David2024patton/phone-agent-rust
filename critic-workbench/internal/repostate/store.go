package repostate

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/persist"
)

// The state store: the per-repo state records and the
// per-run pending captures, over the persistence seam in
// the sibling pattern (the judge shelf, internal/judgefit).
// One current record per repo in ccw_repo_state; one
// pending capture per run in ccw_repo_pending.

// TableRepoState is the state records' table in the
// persistence seam: one record per repo.
const TableRepoState = "ccw_repo_state"

// TableRepoPending is the pending captures' table: one
// record per run awaiting its close.
const TableRepoPending = "ccw_repo_pending"

// StateStore is the repo state storage over the
// persistence seam. A nil records field is the
// unconfigured state, mirroring the judge shelf: reads
// report it, writes refuse.
type StateStore struct {
	records persist.RecordStore
	log     *diag.Logger
}

// NewStateStore builds a state store over a record store.
func NewStateStore(records persist.RecordStore, log *diag.Logger) *StateStore {
	if log == nil {
		log = diag.Discard(Module)
	}
	return &StateStore{records: records, log: log.WithModule(Module)}
}

// Configured reports whether a record store is attached.
func (s *StateStore) Configured() bool {
	return s != nil && s.records != nil
}

// Save writes one state record, replacing any record under
// the same repo identity.
func (s *StateStore) Save(ctx context.Context, st State) error {
	if !s.Configured() {
		return ErrStoreUnconfigured
	}
	if err := s.records.Put(ctx, TableRepoState, st.ID, st); err != nil {
		return fmt.Errorf("repostate: storing the state for %s: %w", st.RepoKey, err)
	}
	return nil
}

// Load reads one repo's state record by canonical key. The
// second result is false when the repo has no record.
func (s *StateStore) Load(ctx context.Context, repoKey string) (State, bool, error) {
	if !s.Configured() {
		return State{}, false, ErrStoreUnconfigured
	}
	raw, found, err := s.records.Get(ctx, TableRepoState, StateID(repoKey))
	if err != nil {
		return State{}, false, fmt.Errorf("repostate: reading the state for %s: %w", repoKey, err)
	}
	if !found {
		return State{}, false, nil
	}
	st, err := decodeState(raw)
	if err != nil {
		return State{}, false, err
	}
	return st, true, nil
}

// List reads every state record, ordered by repo key so
// callers see a stable order.
func (s *StateStore) List(ctx context.Context) ([]State, error) {
	if !s.Configured() {
		return nil, ErrStoreUnconfigured
	}
	raws, err := s.records.GetAll(ctx, TableRepoState)
	if err != nil {
		return nil, fmt.Errorf("repostate: listing repo states: %w", err)
	}
	out := make([]State, 0, len(raws))
	for _, raw := range raws {
		st, err := decodeState(raw)
		if err != nil {
			return nil, err
		}
		out = append(out, st)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].RepoKey < out[j].RepoKey })
	return out, nil
}

// SavePending writes one run's pending capture, replacing
// any capture under the same run id.
func (s *StateStore) SavePending(ctx context.Context, p Pending) error {
	if !s.Configured() {
		return ErrStoreUnconfigured
	}
	if err := s.records.Put(ctx, TableRepoPending, p.RunID, p); err != nil {
		return fmt.Errorf("repostate: storing the pending capture for run %s: %w", p.RunID, err)
	}
	return nil
}

// LoadPending reads one run's pending capture. The second
// result is false when the run recorded none (a legacy
// path run, another shape, or a capture already consumed).
func (s *StateStore) LoadPending(ctx context.Context, runID string) (Pending, bool, error) {
	if !s.Configured() {
		return Pending{}, false, ErrStoreUnconfigured
	}
	raw, found, err := s.records.Get(ctx, TableRepoPending, runID)
	if err != nil {
		return Pending{}, false, fmt.Errorf("repostate: reading the pending capture for run %s: %w", runID, err)
	}
	if !found {
		return Pending{}, false, nil
	}
	p, err := decodePending(raw)
	if err != nil {
		return Pending{}, false, err
	}
	return p, true, nil
}

// ListPending reads every pending capture, ordered by run
// id. Capture uses it to supersede a repo's older captures.
func (s *StateStore) ListPending(ctx context.Context) ([]Pending, error) {
	if !s.Configured() {
		return nil, ErrStoreUnconfigured
	}
	raws, err := s.records.GetAll(ctx, TableRepoPending)
	if err != nil {
		return nil, fmt.Errorf("repostate: listing pending captures: %w", err)
	}
	out := make([]Pending, 0, len(raws))
	for _, raw := range raws {
		p, err := decodePending(raw)
		if err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].RunID < out[j].RunID })
	return out, nil
}

// DeletePending removes one run's pending capture. A
// missing capture is not an error: the close path calls it
// after consuming, and a supersede may have raced it.
func (s *StateStore) DeletePending(ctx context.Context, runID string) error {
	if !s.Configured() {
		return ErrStoreUnconfigured
	}
	if err := s.records.Delete(ctx, TableRepoPending, runID); err != nil {
		return fmt.Errorf("repostate: deleting the pending capture for run %s: %w", runID, err)
	}
	return nil
}

// decodeState unmarshals one stored state record. A record
// that does not decode is a loud error, never a silent
// skip: a state store that hid a corrupt record would send
// the dispatch diffing from a guessed watermark.
func decodeState(raw json.RawMessage) (State, error) {
	var st State
	if err := json.Unmarshal(raw, &st); err != nil {
		return State{}, fmt.Errorf("repostate: a stored repo state does not decode: %w", err)
	}
	return st, nil
}

// decodePending unmarshals one stored pending capture,
// loud on a corrupt record for the same reason.
func decodePending(raw json.RawMessage) (Pending, error) {
	var p Pending
	if err := json.Unmarshal(raw, &p); err != nil {
		return Pending{}, fmt.Errorf("repostate: a stored pending capture does not decode: %w", err)
	}
	return p, nil
}
