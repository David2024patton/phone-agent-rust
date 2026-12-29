package ruleengine

import (
	"encoding/json"
	"sort"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// Record is one ccw_engine_rule row (spec 3.2). The rule
// itself rides as raw JSON so fields the host does not
// interpret yet (verification, future spec bodies) survive
// the round trip untouched.
type Record struct {
	ID            string          `json:"id"`
	OwnerID       string          `json:"owner_id"`
	SchemaVersion string          `json:"schema_version"`
	RuleJSON      json.RawMessage `json:"rule_json"`
	Origin        string          `json:"origin"`
	Status        string          `json:"status"`
	HitsTotal     int             `json:"hits_total"`
	DisputesTotal int             `json:"disputes_total"`
	VerifiedRunID string          `json:"verified_run_id,omitempty"`
	// Deleted marks a tombstoned seed rule: an admin
	// deleted it, and because boot reseeds any seed id
	// that is absent, the record stays in the store as a
	// disabled tombstone so the deletion survives
	// restarts instead of the rule silently resurrecting.
	Deleted       bool      `json:"deleted,omitempty"`
	CreatedAt     time.Time `json:"created_at"`
	UpdatedAt     time.Time `json:"updated_at"`
	LastHitAt     time.Time `json:"last_hit_at,omitempty"`
	FormatVersion int       `json:"format_version"`
}

// Store holds engine rules in memory with an optional
// persistence hook, the same shape as the outcomes store:
// the cmd layer hydrates it from ccw_engine_rule at boot
// and sets OnPut to write records back.
type Store struct {
	mu      sync.RWMutex
	records map[string]Record
	log     *diag.Logger

	// OnPut, when set, persists one record after a change.
	OnPut func(Record) error
	// OnDelete, when set, removes one record's stored row
	// after a delete. Only learned rules reach it: seed
	// rules tombstone through OnPut instead (see Delete).
	OnDelete func(id string) error
}

// NewStore builds an empty rule store.
func NewStore(log *diag.Logger) *Store {
	if log == nil {
		log = diag.Discard("ruleengine")
	}
	return &Store{records: map[string]Record{}, log: log}
}

// LoadRecord inserts or replaces one record without firing
// OnPut. It is the hydration path.
func (s *Store) LoadRecord(rec Record) {
	if rec.ID == "" {
		return
	}
	s.mu.Lock()
	s.records[rec.ID] = rec
	s.mu.Unlock()
}

// Get returns one record by rule id.
func (s *Store) Get(id string) (Record, bool) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	rec, ok := s.records[id]
	return rec, ok
}

// List returns all records in rule id order.
func (s *Store) List() []Record {
	s.mu.RLock()
	defer s.mu.RUnlock()
	out := make([]Record, 0, len(s.records))
	for _, rec := range s.records {
		out = append(out, rec)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

// Seed inserts records whose ids are not already present
// (a stored record always wins over a seed, so an operator
// edit or a quarantine survives restarts) and persists the
// inserted ones. It returns the inserted count.
func (s *Store) Seed(records []Record) int {
	inserted := 0
	for _, rec := range records {
		if rec.ID == "" {
			continue
		}
		s.mu.Lock()
		_, exists := s.records[rec.ID]
		if !exists {
			s.records[rec.ID] = rec
			inserted++
		}
		s.mu.Unlock()
		if !exists {
			s.persist(rec)
		}
	}
	return inserted
}

// ActiveRules returns the parsed rules whose status is
// active, in rule id order, ready for an eval request. A
// record whose JSON no longer parses is refused loudly
// through diag and skipped, never silently dropped.
func (s *Store) ActiveRules() []Rule {
	var out []Rule
	for _, rec := range s.List() {
		if rec.Status != "active" {
			continue
		}
		var rule Rule
		if err := json.Unmarshal(rec.RuleJSON, &rule); err != nil {
			s.log.Refuse("ruleengine", "engine_rule_parse_failed",
				"stored engine rule does not parse and was skipped",
				"rule_id", rec.ID, "error", err.Error())
			continue
		}
		out = append(out, rule)
	}
	return out
}

// RecordHits increments the hit counters for the named
// rules after a promotion, stamps last_hit_at, and persists
// each touched record. Unknown ids are ignored.
func (s *Store) RecordHits(ruleIDs []string, at time.Time) {
	seen := map[string]bool{}
	for _, id := range ruleIDs {
		if seen[id] {
			continue
		}
		seen[id] = true
		s.mu.Lock()
		rec, ok := s.records[id]
		if ok {
			rec.HitsTotal++
			rec.LastHitAt = at
			rec.UpdatedAt = at
			s.records[id] = rec
		}
		s.mu.Unlock()
		if ok {
			s.persist(rec)
		}
	}
}

// Promote inserts a learned record only when no record
// with its id exists in any status (a quarantined or
// disabled rule is never resurrected by re-learning) and
// persists it. It reports whether the record was inserted.
func (s *Store) Promote(rec Record) bool {
	if rec.ID == "" {
		return false
	}
	s.mu.Lock()
	_, exists := s.records[rec.ID]
	if !exists {
		s.records[rec.ID] = rec
	}
	s.mu.Unlock()
	if exists {
		return false
	}
	s.persist(rec)
	return true
}

// FindBySignature returns the id of a stored record whose
// rule carries the same dedupe signature (primitive plus
// canonical spec JSON), whatever its status, or "" when no
// stored rule has that shape. Records whose JSON no longer
// parses are skipped here; ActiveRules already refuses
// those loudly on the eval path.
func (s *Store) FindBySignature(signature string) string {
	for _, rec := range s.List() {
		var rule Rule
		if err := json.Unmarshal(rec.RuleJSON, &rule); err != nil {
			continue
		}
		if ruleSignature(rule.Primitive, rule.Spec) == signature {
			return rec.ID
		}
	}
	return ""
}

// RecordDispute counts one owner dispute against an engine
// rule (spec section 6 step 6, TODO T-I.11). The counter is
// factual and increments for any disputed engine rule, seed
// or learned. The auto-quarantine transition fires only for
// an active learned rule whose disputes reach minDisputes
// and whose dispute rate (disputes over hits) exceeds rate;
// seed rules are never auto-quarantined. Thresholds that
// are not sane (minDisputes under 1, rate outside (0, 1])
// disable the transition while counting continues. It
// returns the updated record, whether the rule exists, and
// whether this dispute quarantined it.
func (s *Store) RecordDispute(ruleID string, minDisputes int, rate float64, at time.Time) (Record, bool, bool) {
	s.mu.Lock()
	rec, ok := s.records[ruleID]
	if !ok {
		s.mu.Unlock()
		return Record{}, false, false
	}
	rec.DisputesTotal++
	rec.UpdatedAt = at
	quarantined := false
	if rec.Origin == "learned" && rec.Status == "active" &&
		minDisputes >= 1 && rate > 0 && rate <= 1 &&
		rec.DisputesTotal >= minDisputes && rec.HitsTotal > 0 &&
		float64(rec.DisputesTotal)/float64(rec.HitsTotal) > rate {
		rec.Status = "quarantined"
		quarantined = true
	}
	s.records[ruleID] = rec
	s.mu.Unlock()
	s.persist(rec)
	if quarantined {
		s.log.Verdict("ruleengine", "engine_rule_quarantined",
			"learned rule auto-quarantined on owner disputes",
			"rule_id", rec.ID, "disputes_total", rec.DisputesTotal,
			"hits_total", rec.HitsTotal, "min_disputes", minDisputes, "rate", rate)
	}
	return rec, true, quarantined
}

// SetStatus moves one rule to a new status (the admin
// API's PATCH door, TODO T-I.12) and persists the change
// through OnPut. An explicit status change also clears a
// delete tombstone: an admin who re-enables a tombstoned
// seed rule means it. It returns the updated record, or
// false when no rule carries the id.
func (s *Store) SetStatus(id, status string, at time.Time) (Record, bool) {
	s.mu.Lock()
	rec, ok := s.records[id]
	if !ok {
		s.mu.Unlock()
		return Record{}, false
	}
	rec.Status = status
	rec.Deleted = false
	rec.UpdatedAt = at
	s.records[id] = rec
	s.mu.Unlock()
	s.persist(rec)
	return rec, true
}

// DeleteOutcome says what a Delete actually did, so the
// admin API can report it honestly instead of pretending
// every delete removed a row.
type DeleteOutcome struct {
	// Removed is true when the record left the store
	// entirely (learned rules: nothing reseeds them).
	Removed bool
	// Tombstoned is true when the record stayed as a
	// disabled tombstone (seed rules: boot reseeds any
	// absent seed id, so removal would silently
	// resurrect the rule as active on the next restart).
	Tombstoned bool
	Record     Record
}

// Delete removes one rule (the admin API's DELETE door,
// TODO T-I.12). Learned rules are removed outright and
// their stored row goes through OnDelete. Seed rules
// cannot be removed honestly: Seed reinserts any seed id
// that is absent, so a removed seed would come back
// active on the next boot. A seed delete therefore
// tombstones the record instead: status disabled plus
// the Deleted marker, persisted through OnPut, and the
// stored record keeps winning over the seed on every
// later boot (the store's seed-wins semantics), so the
// rule stays deleted. It returns false when no rule
// carries the id.
func (s *Store) Delete(id string, at time.Time) (DeleteOutcome, bool) {
	s.mu.Lock()
	rec, ok := s.records[id]
	if !ok {
		s.mu.Unlock()
		return DeleteOutcome{}, false
	}
	if rec.Origin == "seed" {
		rec.Status = "disabled"
		rec.Deleted = true
		rec.UpdatedAt = at
		s.records[id] = rec
		s.mu.Unlock()
		s.persist(rec)
		s.log.Verdict("ruleengine", "engine_rule_tombstoned",
			"seed rule deleted by tombstone so boot reseeding cannot resurrect it",
			"rule_id", rec.ID)
		return DeleteOutcome{Tombstoned: true, Record: rec}, true
	}
	delete(s.records, id)
	s.mu.Unlock()
	if s.OnDelete != nil {
		if err := s.OnDelete(id); err != nil {
			s.log.Warn("ruleengine", "engine_rule_delete_persist_failed",
				"learned rule removed in memory but its stored row could not be deleted",
				"rule_id", id, "error", err.Error())
		}
	}
	return DeleteOutcome{Removed: true, Record: rec}, true
}

// StoreStats is the aggregate view behind the admin stats
// door (TODO T-I.12): rule counts by origin and status,
// total hits and disputes across every rule, and the
// learned rule count.
type StoreStats struct {
	TotalRules       int            `json:"total_rules"`
	ByOrigin         map[string]int `json:"by_origin"`
	ByStatus         map[string]int `json:"by_status"`
	TotalHits        int            `json:"total_hits"`
	TotalDisputes    int            `json:"total_disputes"`
	LearnedCount     int            `json:"learned_count"`
	QuarantinedCount int            `json:"quarantined_count"`
}

// Stats aggregates the store's records. Tombstoned seed
// rules count under their disabled status: they are still
// stored records, and the counts stay honest about it.
func (s *Store) Stats() StoreStats {
	out := StoreStats{ByOrigin: map[string]int{}, ByStatus: map[string]int{}}
	for _, rec := range s.List() {
		out.TotalRules++
		out.ByOrigin[rec.Origin]++
		out.ByStatus[rec.Status]++
		out.TotalHits += rec.HitsTotal
		out.TotalDisputes += rec.DisputesTotal
		if rec.Origin == "learned" {
			out.LearnedCount++
		}
		if rec.Status == "quarantined" {
			out.QuarantinedCount++
		}
	}
	return out
}

func (s *Store) persist(rec Record) {
	if s.OnPut == nil {
		return
	}
	if err := s.OnPut(rec); err != nil {
		s.log.Warn("ruleengine", "engine_rule_persist_failed",
			"engine rule record could not be persisted",
			"rule_id", rec.ID, "error", err.Error())
	}
}

// SeedRecords builds store records from the engine's own
// seed pack JSON (the wasm seed_rules export), preserving
// each rule's raw JSON byte for byte. Owner is "global":
// seed rules belong to every account (spec 3.2).
func SeedRecords(seedJSON []byte, now time.Time) ([]Record, error) {
	var raws []json.RawMessage
	if err := json.Unmarshal(seedJSON, &raws); err != nil {
		return nil, err
	}
	out := make([]Record, 0, len(raws))
	for _, raw := range raws {
		var probe struct {
			ID            string `json:"id"`
			SchemaVersion string `json:"schema_version"`
			Origin        string `json:"origin"`
			Status        string `json:"status"`
			Verification  struct {
				VerifiedOnRunID string `json:"verified_on_run_id"`
			} `json:"verification"`
		}
		if err := json.Unmarshal(raw, &probe); err != nil {
			return nil, err
		}
		out = append(out, Record{
			ID:            probe.ID,
			OwnerID:       "global",
			SchemaVersion: probe.SchemaVersion,
			RuleJSON:      json.RawMessage(append([]byte(nil), raw...)),
			Origin:        probe.Origin,
			Status:        probe.Status,
			VerifiedRunID: probe.Verification.VerifiedOnRunID,
			CreatedAt:     now,
			UpdatedAt:     now,
			FormatVersion: 1,
		})
	}
	return out, nil
}
