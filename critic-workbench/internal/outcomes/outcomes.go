// Package outcomes records post-run human feedback (reverts, disputed
// findings, and verdict overrides) against run records for TODO T-H.41.
//
// Version 1 collects this telemetry so future threshold retuning stands
// on recorded evidence rather than guesswork.
package outcomes

import (
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// FormatVersion is stamped on every Record.
const FormatVersion = 1

// Kind classifies a recorded run outcome.
type Kind string

const (
	KindRevert   Kind = "revert"
	KindDispute  Kind = "dispute"
	KindOverride Kind = "override"
)

// Record is one owner-scoped outcome attached to a run.
type Record struct {
	ID            string    `json:"id"`
	RunID         string    `json:"run_id"`
	Owner         string    `json:"owner"`
	Kind          Kind      `json:"kind"`
	FindingID     string    `json:"finding_id,omitempty"`
	Reason        string    `json:"reason"`
	Actor         string    `json:"actor"`
	CreatedAt     time.Time `json:"created_at"`
	FormatVersion int       `json:"format_version"`
}

// Summary aggregates outcome counts for a run.
type Summary struct {
	Total     int `json:"total"`
	Reverts   int `json:"reverts"`
	Disputes  int `json:"disputes"`
	Overrides int `json:"overrides"`
}

// Store holds run outcomes in memory with an optional persistence hook.
type Store struct {
	mu      sync.RWMutex
	records map[string]Record
	seq     int
	log     *diag.Logger
	OnPut   func(Record) error
}

// NewStore returns an empty outcomes Store.
func NewStore(log *diag.Logger) *Store {
	if log == nil {
		log = diag.Discard("outcomes")
	}
	return &Store{
		records: make(map[string]Record),
		log:     log,
	}
}

// ValidKind reports whether k is one of the closed outcome kinds.
func ValidKind(k Kind) bool {
	switch k {
	case KindRevert, KindDispute, KindOverride:
		return true
	default:
		return false
	}
}

// RecordOutcome validates and stores one outcome record.
func (s *Store) RecordOutcome(owner, runID string, kind Kind, findingID, reason, actor string) (Record, error) {
	owner = strings.TrimSpace(owner)
	runID = strings.TrimSpace(runID)
	reason = strings.TrimSpace(reason)
	actor = strings.TrimSpace(actor)
	if owner == "" || runID == "" {
		return Record{}, errors.New("outcomes: owner and run_id are required")
	}
	if !ValidKind(kind) {
		return Record{}, fmt.Errorf("outcomes: unknown kind %q", kind)
	}
	if reason == "" {
		return Record{}, errors.New("outcomes: reason is required")
	}

	s.mu.Lock()
	s.seq++
	id := fmt.Sprintf("out-%d-%d", time.Now().UTC().UnixNano(), s.seq)
	rec := Record{
		ID:            id,
		RunID:         runID,
		Owner:         owner,
		Kind:          kind,
		FindingID:     strings.TrimSpace(findingID),
		Reason:        reason,
		Actor:         actor,
		CreatedAt:     time.Now().UTC(),
		FormatVersion: FormatVersion,
	}
	s.records[id] = rec
	onPut := s.OnPut
	s.mu.Unlock()

	if onPut != nil {
		if err := onPut(rec); err != nil {
			s.log.Refuse("outcomes", "outcome_persist_failed", "outcome record persisted in memory only",
				"owner", owner, "run_id", runID, "id", rec.ID, "error", err.Error())
		}
	}

	s.log.Info("outcomes", "outcome_recorded", "recorded run outcome",
		"owner", owner, "run_id", runID, "id", rec.ID, "kind", string(rec.Kind), "finding_id", rec.FindingID)

	return rec, nil
}

// LoadRecord hydrates an existing outcome record (used at boot).
func (s *Store) LoadRecord(rec Record) {
	if rec.ID == "" || rec.Owner == "" || rec.RunID == "" {
		return
	}
	s.mu.Lock()
	s.records[rec.ID] = rec
	s.mu.Unlock()
}

// ListForRun returns all outcomes for owner and runID sorted newest first.
func (s *Store) ListForRun(owner, runID string) []Record {
	if owner == "" || runID == "" {
		return nil
	}
	s.mu.RLock()
	var out []Record
	for _, rec := range s.records {
		if rec.Owner == owner && rec.RunID == runID {
			out = append(out, rec)
		}
	}
	s.mu.RUnlock()
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.After(out[j].CreatedAt)
		}
		return out[i].ID > out[j].ID
	})
	return out
}

// SummaryForRun returns aggregated counts for owner and runID.
func (s *Store) SummaryForRun(owner, runID string) Summary {
	var sum Summary
	for _, rec := range s.ListForRun(owner, runID) {
		sum.Total++
		switch rec.Kind {
		case KindRevert:
			sum.Reverts++
		case KindDispute:
			sum.Disputes++
		case KindOverride:
			sum.Overrides++
		}
	}
	return sum
}
