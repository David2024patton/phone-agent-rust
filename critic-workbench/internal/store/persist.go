package store

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// RunBundle is one run together with everything that belongs to it:
// its findings and its token logs. It is the unit a Persister loads
// and saves, so a restart restores a run whole or not at all.
type RunBundle struct {
	Run       Run
	Findings  []Finding
	TokenLogs []TokenLog
}

// Persister is the durability seam for the run store. SaveRunData
// receives a complete snapshot of one run (the run plus copies of its
// findings and token logs) on every mutation of that run, so the
// persisted state is always current. LoadRuns returns every persisted
// bundle for hydration at startup.
type Persister interface {
	SaveRunData(run Run, findings []Finding, logs []TokenLog) error
	LoadRuns() ([]RunBundle, error)
}

// PersistFailure is one run's most recent failed save (data
// integrity lane item 7, Critic 3, 2026-12-06): the sequence
// number of the snapshot that failed, the error it failed
// with, and when. Before the lane a failed save surfaced
// only as a diag line in the moment; the record here lets
// any reader of the store learn that a run's durable state
// is behind its in-memory state, and at which save it fell
// behind. A later successful save at a higher sequence
// clears the record. Its production reader is the run
// detail read (GET /api/runs/{id}, viewRun in
// cmd/workbench), which carries the standing failure on
// the run's own wire while one stands (gate fix round 1,
// 2026-12-06).
type PersistFailure struct {
	Seq int64     `json:"seq"`
	Err string    `json:"err"`
	At  time.Time `json:"at"`
}

// PersistFailure returns the run's most recent failed save,
// if any save of the run has failed and no later save has
// succeeded past it.
func (m *Memory) PersistFailure(runID string) (PersistFailure, bool) {
	m.persistMu.Lock()
	defer m.persistMu.Unlock()
	f, ok := m.persistErrs[runID]
	return f, ok
}

// runSeqOf extracts the numeric suffix from a run ID of the form
// run-<number>. Any other shape yields 0.
func runSeqOf(id string) int {
	rest, ok := strings.CutPrefix(id, "run-")
	if !ok || rest == "" {
		return 0
	}
	n, err := strconv.Atoi(rest)
	if err != nil || n < 0 {
		return 0
	}
	return n
}

// SetPersister attaches a Persister and a diagnostic logger to the
// store, then hydrates every persisted bundle into the in-memory
// maps. Restored runs keep their owner scoping: hydration writes the
// same maps the owner checked reads consult. The ID counter advances
// past the highest numeric suffix among restored run IDs, so IDs
// generated after a restart never collide with restored runs.
//
// A nil Persister is refused. If LoadRuns fails, the error is
// returned and the store is left exactly as it was: no persister is
// attached and no partial hydration is applied.
func (m *Memory) SetPersister(p Persister, log *diag.Logger) error {
	if p == nil {
		return fmt.Errorf("%w: persister is required", ErrInvalidRecord)
	}
	bundles, err := p.LoadRuns()
	if err != nil {
		return fmt.Errorf("store: load persisted runs: %w", err)
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	m.persister = p
	m.plog = log
	for _, bundle := range bundles {
		run := bundle.Run
		if run.ID == "" {
			continue
		}
		if _, exists := m.runs[run.ID]; exists {
			continue
		}
		m.runs[run.ID] = run
		if n := runSeqOf(run.ID); n > m.runSeq {
			m.runSeq = n
		}
		// Persist sequencing resumes past the highest
		// sequence the restored record carries (data
		// integrity lane item 7), so the first save after a
		// restart outranks every save from before it.
		if run.PersistSeq > 0 {
			m.persistMu.Lock()
			if m.persistSeqs == nil {
				m.persistSeqs = make(map[string]int64)
			}
			if run.PersistSeq > m.persistSeqs[run.ID] {
				m.persistSeqs[run.ID] = run.PersistSeq
			}
			m.persistMu.Unlock()
		}
		for _, f := range bundle.Findings {
			if f.ID == "" {
				continue
			}
			if _, exists := m.findings[f.ID]; exists {
				continue
			}
			m.findings[f.ID] = f
		}
		m.tokenLogs = append(m.tokenLogs, bundle.TokenLogs...)
	}
	return nil
}

// persistRun snapshots one run and hands the snapshot to the
// Persister. The snapshot is taken under the lock and the save happens
// after the lock is released, so a slow Persister never blocks other
// store operations. It is a no-op when no Persister is attached.
//
// Persistence is best effort by design: a save error is logged as a
// refusal and never fails the caller's operation. The in-memory store
// stays authoritative for the life of the process. Since the data
// integrity lane (item 7, Critic 3, 2026-12-06) every save also
// carries a per-run sequence number and a failed save is recorded
// on the store (see PersistFailure), so the failure is readable
// state, not only a log line.
func (m *Memory) persistRun(runID string) {
	if m == nil {
		return
	}
	m.mu.RLock()
	p := m.persister
	plog := m.plog
	m.mu.RUnlock()
	if p == nil {
		return
	}

	// Sequence the save FIRST (data integrity lane item 7,
	// Critic 3, 2026-12-06; order corrected in gate fix
	// round 1, Critic 2 finding 2): the next number in the
	// run's own sequence is assigned here, at entry, BEFORE
	// the snapshot below is read. Assignment order is then
	// snapshot order: a snapshot carrying a higher sequence
	// was read from live state at or after the moment the
	// lower sequence was stamped, so it is never the older
	// state, and the Persister's stale-save skip (a save at
	// or below the stored sequence is refused) closes the
	// rest. The first version assigned the number after the
	// snapshot was taken, which left a window where a
	// preempted saver could land its older snapshot under a
	// higher sequence than a newer save that beat it to the
	// store, rewinding the record (and, since item 5,
	// running the finding-deletion pass with a stale keep
	// set). A call for a run that no longer exists still
	// consumes its number: the counter is per run ID and
	// gaps cost nothing.
	m.persistMu.Lock()
	if m.persistSeqs == nil {
		m.persistSeqs = make(map[string]int64)
	}
	m.persistSeqs[runID]++
	seq := m.persistSeqs[runID]
	m.persistMu.Unlock()

	m.mu.RLock()
	run, ok := m.runs[runID]
	if !ok {
		m.mu.RUnlock()
		return
	}
	var findings []Finding
	for _, f := range m.findings {
		if f.RunID == runID {
			findings = append(findings, f)
		}
	}
	sort.Slice(findings, func(i, j int) bool {
		if !findings[i].CreatedAt.Equal(findings[j].CreatedAt) {
			return findings[i].CreatedAt.Before(findings[j].CreatedAt)
		}
		return findings[i].ID < findings[j].ID
	})
	var logs []TokenLog
	for _, entry := range m.tokenLogs {
		if entry.RunID == runID {
			logs = append(logs, entry)
		}
	}
	m.mu.RUnlock()
	run.PersistSeq = seq

	if err := p.SaveRunData(run, findings, logs); err != nil {
		// The failure is recorded on the store as well as
		// logged (item 7): PersistFailure names the save
		// that fell behind until a later save succeeds past
		// it, so the gap is readable state, not only a line
		// in the moment's log.
		m.persistMu.Lock()
		if m.persistErrs == nil {
			m.persistErrs = make(map[string]PersistFailure)
		}
		m.persistErrs[runID] = PersistFailure{Seq: seq, Err: err.Error(), At: time.Now().UTC()}
		m.persistMu.Unlock()
		if plog != nil {
			plog.Refuse("store", "persist_failed", "run snapshot was not persisted; in-memory state is unaffected",
				"run_id", runID, "seq", seq, "error", err.Error())
		}
		m.logf("store: persist run %q failed: %v", runID, err)
		return
	}
	m.persistMu.Lock()
	if f, ok := m.persistErrs[runID]; ok && f.Seq <= seq {
		delete(m.persistErrs, runID)
	}
	m.persistMu.Unlock()
}
