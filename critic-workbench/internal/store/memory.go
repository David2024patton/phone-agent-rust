package store

// The in-memory implementation of the store interfaces.

import (
	"criticworkbench/internal/diag"
	"fmt"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Memory is the Phase 0 in-memory implementation of Store. It is safe
// for concurrent use. Logger, when set, receives refusal lines.
type Memory struct {
	mu        sync.RWMutex
	runs      map[string]Run
	findings  map[string]Finding
	tokenLogs []TokenLog

	// runSeq is the highest numeric suffix seen among run IDs of the
	// form run-<number>. Persistence hydration advances it past every
	// restored ID so future generated IDs never collide with restored
	// runs.
	runSeq int

	// persister and plog are set by SetPersister (persist.go). A nil
	// persister means persistence is off and the store is memory only.
	persister Persister
	plog      *diag.Logger

	// Persistence sequencing (data integrity lane item 7,
	// Critic 3, 2026-12-06): persistSeqs is the last sequence
	// number assigned per run, persistErrs the most recent
	// failed save per run. Guarded by persistMu, NOT by mu:
	// persistRun assigns the sequence after releasing the
	// store lock, so the two never nest. Lazily built.
	persistMu   sync.Mutex
	persistSeqs map[string]int64
	persistErrs map[string]PersistFailure

	// Logger receives diagnostic lines. Nil means quiet.
	Logger func(format string, args ...any)
}

// Compile time proof that Memory implements the full seam.
var _ Store = (*Memory)(nil)

// NewMemory returns an empty in-memory store.
func NewMemory() *Memory {
	return &Memory{
		runs:     make(map[string]Run),
		findings: make(map[string]Finding),
	}
}

func (m *Memory) logf(format string, args ...any) {
	if m != nil && m.Logger != nil {
		m.Logger(format, args...)
	}
}

func validStatus(status string) bool {
	switch status {
	case StatusQueued, StatusIngesting, StatusRunning, StatusDone, StatusFailed, StatusBlocked:
		return true
	}
	return false
}

// CreateRun validates and stores a run. Defaults: status queued,
// FormatVersion set, CreatedAt set when zero.
func (m *Memory) CreateRun(run Run) (Run, error) {
	if run.Owner == "" {
		m.logf("store: create run refused id=%q reason=empty_owner", run.ID)
		return Run{}, ErrInvalidOwner
	}
	if run.ID == "" || run.Title == "" {
		return Run{}, fmt.Errorf("%w: run id and title are required", ErrInvalidRecord)
	}
	if run.Progress < 0 || run.Progress > 100 {
		return Run{}, fmt.Errorf("%w: progress %d out of range 0..100", ErrInvalidRecord, run.Progress)
	}
	if run.Status == "" {
		run.Status = StatusQueued
	}
	if !validStatus(run.Status) {
		return Run{}, fmt.Errorf("%w: unknown status %q", ErrInvalidRecord, run.Status)
	}
	m.mu.Lock()
	if _, exists := m.runs[run.ID]; exists {
		m.mu.Unlock()
		m.logf("store: create run refused id=%q reason=duplicate", run.ID)
		return Run{}, ErrDuplicate
	}
	run.FormatVersion = FormatVersion
	if run.CreatedAt.IsZero() {
		run.CreatedAt = time.Now().UTC()
	}
	// Stored as a clone (cloneRun): the caller's slices
	// must not alias the store's record either.
	m.runs[run.ID] = cloneRun(run)
	if n := runSeqOf(run.ID); n > m.runSeq {
		m.runSeq = n
	}
	m.mu.Unlock()
	m.persistRun(run.ID)
	return cloneRun(run), nil
}

// GetRun returns a run only when it belongs to owner. A run owned by
// someone else returns ErrNotFound, exactly like a missing run.
func (m *Memory) GetRun(owner, id string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.RLock()
	defer m.mu.RUnlock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		return Run{}, ErrNotFound
	}
	return cloneRun(run), nil
}

// ListRuns returns owner's runs only, oldest first.
// Owners lists every owner slug that has at least one run,
// sorted. The run watchdog sweeps all owners through it.
func (m *Memory) Owners() []string {
	m.mu.RLock()
	defer m.mu.RUnlock()
	seen := map[string]bool{}
	var out []string
	for _, run := range m.runs {
		if run.Owner != "" && !seen[run.Owner] {
			seen[run.Owner] = true
			out = append(out, run.Owner)
		}
	}
	sort.Strings(out)
	return out
}

func (m *Memory) ListRuns(owner string) []Run {
	if owner == "" {
		return nil
	}
	m.mu.RLock()
	defer m.mu.RUnlock()
	var out []Run
	for _, run := range m.runs {
		if run.Owner == owner {
			out = append(out, cloneRun(run))
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.Before(out[j].CreatedAt)
		}
		return out[i].ID < out[j].ID
	})
	return out
}

// UpdateRun changes status and progress for owner's run only.
func (m *Memory) UpdateRun(owner, id, status string, progress int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if !validStatus(status) {
		return Run{}, fmt.Errorf("%w: unknown status %q", ErrInvalidRecord, status)
	}
	if progress < 0 || progress > 100 {
		return Run{}, fmt.Errorf("%w: progress %d out of range 0..100", ErrInvalidRecord, progress)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Status = status
	run.Progress = progress
	if isTerminalStatus(status) && run.CompletedAt.IsZero() {
		now := time.Now().UTC()
		run.CompletedAt = now
		if !run.CreatedAt.IsZero() && now.After(run.CreatedAt) {
			sec := int(now.Sub(run.CreatedAt).Seconds())
			if sec < 1 {
				sec = 1
			}
			run.DurationSec = sec
		}
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// UpdateRunCritics records the per-critic stage state of a run
// and its overall progress in one write, so a reader never sees
// critic bars that disagree with the run's own percent. The
// state slice is copied on the way in; later mutation of the
// caller's slice cannot rewrite the record.
func (m *Memory) UpdateRunCritics(owner, id string, critics []CriticState, progress int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if progress < 0 || progress > 100 {
		return Run{}, fmt.Errorf("%w: progress %d out of range 0..100", ErrInvalidRecord, progress)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	// The critic ID bound is the run's own panel size (Wave 2
	// Lane H): a seven panel writes states for critics 6 and 7,
	// and a record without a stamp reads as the historical five.
	seats := run.PanelSeats()
	for _, cs := range critics {
		if cs.ID < 1 || cs.ID > seats {
			m.mu.Unlock()
			return Run{}, fmt.Errorf("%w: critic %d out of range 1..%d", ErrInvalidRecord, cs.ID, seats)
		}
		switch cs.Status {
		case CriticWaiting, CriticRunning, CriticDone, CriticFailed:
		default:
			m.mu.Unlock()
			return Run{}, fmt.Errorf("%w: unknown critic status %q", ErrInvalidRecord, cs.Status)
		}
		if cs.Percent < 0 || cs.Percent > 100 {
			m.mu.Unlock()
			return Run{}, fmt.Errorf("%w: critic progress %d out of range 0..100", ErrInvalidRecord, cs.Percent)
		}
	}
	run.Critics = append([]CriticState(nil), critics...)
	run.Progress = progress
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFailure records the plain-language failure reason on a
// run. It is called when the run lands in the failed state; the
// reason is a statement for the run's owner, never a raw error.
func (m *Memory) SetRunFailure(owner, id, reason string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if strings.TrimSpace(reason) == "" {
		return Run{}, fmt.Errorf("%w: failure reason is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.FailureReason = reason
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFailureKind records the machine-readable failure kind
// on a run (see Run.FailureKind). It is set when the run stops
// for a reason readers must handle specially, today the
// per-run token cap, and it is set before the run lands in the
// failed state so the kind and the failure arrive together.
func (m *Memory) SetRunFailureKind(owner, id, kind string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if strings.TrimSpace(kind) == "" {
		return Run{}, fmt.Errorf("%w: failure kind is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.FailureKind = kind
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// RecordRunAttempt appends one failed attempt's record to
// the run's attempt history (run level retry, release
// 1.10.0). The history is append only: entries are never
// rewritten, so the exhaustion email and the run record
// always agree about what happened on each attempt.
func (m *Memory) RecordRunAttempt(owner, id string, rec AttemptRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if rec.Number < 1 {
		return Run{}, fmt.Errorf("%w: attempt number is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	hist := make([]AttemptRecord, 0, len(run.AttemptHistory)+1)
	hist = append(hist, run.AttemptHistory...)
	hist = append(hist, rec)
	run.AttemptHistory = hist
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// BeginRunAttempt stamps the start of a fresh attempt of a
// run (run level retry, release 1.10.0): the attempt number
// and its start time, and a clean failure slate. The
// previous attempt's plain reason and failure kind describe
// that attempt's stop, not the new attempt's state, so both
// clear here; the history entry RecordRunAttempt wrote
// keeps them. The run's status is the caller's to move (the
// pipeline's first act moves it to ingesting).
//
// The stamp is MONOTONIC (gate fix round 4, 2026-12-05): a
// number that does not exceed the record's current attempt
// number is refused. The finish-panel door computes its
// number from its own entry read, so two concurrent finish
// calls could both read attempt N, both stamp N+1, and
// launch two executions the attempt-generation guard cannot
// tell apart (both are legitimately "current"). The store
// is the one place both stamps must pass, so the ordering
// is enforced here: the second stamp of an equal or lower
// number fails, its caller refuses, and exactly one
// execution owns the new attempt. A record that has never
// been stamped (Attempts below 1, the creation shape) takes
// any number of 1 or more: creation writes attempt 1 onto
// the record directly and never comes through this door.
func (m *Memory) BeginRunAttempt(owner, id string, number int, at time.Time) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if number < 1 {
		return Run{}, fmt.Errorf("%w: attempt number is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if run.Attempts >= 1 && number <= run.Attempts {
		current := run.Attempts
		m.mu.Unlock()
		if m.plog != nil {
			m.plog.Refuse("store", "attempt_stamp_refused", "an attempt stamp was refused: the number does not exceed the run's current attempt number, so stamping it would let two executions share one attempt identity", "run_id", id, "attempt", number, "current_attempt", current)
		}
		return Run{}, fmt.Errorf("%w: attempt number %d does not exceed the run's current attempt %d", ErrInvalidRecord, number, current)
	}
	run.Attempts = number
	run.AttemptStartedAt = at
	run.FailureReason = ""
	run.FailureKind = ""
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// RestampRunAttemptStart moves the CURRENT attempt's start
// stamp to its real launch instant (gate fix round 4,
// 2026-12-05). BeginRunAttempt is the only other writer of
// AttemptStartedAt, and the begun launch (the boot
// recovery executing an attempt a restart left stamped
// but unlaunched) deliberately never calls it: the stamp
// is monotonic and the number already stands. Without a
// restamp the watchdog ages the recovered execution from
// the crashed process's stamp time, so a long-dead stamp
// can reap a fresh execution mid-flight. The restamp is
// owned by the begun path and follows the setter pattern
// (owner-checked, persisted with the run), with one guard
// of its own: the record's current attempt must BE the
// number being restamped. A record whose attempt has
// moved on belongs to a newer attempt, and the refusal
// (named on the diag channel, like the monotonic stamp's)
// is the begun starter's begin refusal.
func (m *Memory) RestampRunAttemptStart(owner, id string, number int, at time.Time) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if number < 1 {
		return Run{}, fmt.Errorf("%w: attempt number is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if run.Attempts != number {
		current := run.Attempts
		m.mu.Unlock()
		if m.plog != nil {
			m.plog.Refuse("store", "attempt_restamp_refused", "an attempt start restamp was refused: the number is not the run's current attempt, so the record belongs to another attempt and this launch does not own it", "run_id", id, "attempt", number, "current_attempt", current)
		}
		return Run{}, fmt.Errorf("%w: attempt %d is not the run's current attempt %d", ErrInvalidRecord, number, current)
	}
	run.AttemptStartedAt = at
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunAttemptShape records the shape of the run's current
// attempt (gate fix round 3, 2026-12-04): resume (true) or
// from-start (false), stamped by every attempt starter
// right after BeginRunAttempt. The retry router reads it in
// startNextAttempt; see the AttemptResume field comment for
// the failure it prevents.
func (m *Memory) SetRunAttemptShape(owner, id string, resume bool) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.AttemptResume = resume
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunRetryPending stamps or clears a run's owed-retry
// marker (gate fix round 2, 2026-12-05); see the
// RetryPending field comment for the restart window it
// covers. It follows the same shape as SetRunAttemptShape:
// owner-checked, persisted with the run.
func (m *Memory) SetRunRetryPending(owner, id string, pending bool) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.RetryPending = pending
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunDiffRange stamps the resolved base and head commit
// SHAs on a diff run (TODO T-H.22 wave 3): a pull request
// run is created with only its number, and the fetch
// resolves the SHAs the diff actually came from, so the
// record names the exact change that was judged.
func (m *Memory) SetRunDiffRange(owner, id, base, head string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.DiffBase = base
	run.DiffHead = head
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunRulebookHash stamps the registry hash of the rulebook the
// panel is judging owner's run against. It is called when the
// panel runs, never at creation: a run the panel never judged
// keeps the empty hash, so a report can tell "judged against this
// rulebook" apart from "not judged against any rulebook".
func (m *Memory) SetRunRulebookHash(owner, id, hash string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if hash == "" {
		return Run{}, fmt.Errorf("%w: rulebook hash is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.RulebookHash = hash
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunProfile stamps the judging profile a run's panel is
// judging under (TODO T-H.16), called beside SetRunRulebookHash
// when the panel runs. Reports read it to name the lens set
// that was in force for the run.
// SetRunProvider stamps the provider that judged the run
// (provider choice, 2026-11-09). Unlike SetRunProfile it accepts
// an empty value: "server" is a real stamp, and the stamp call
// writes whatever the resolver produced.
func (m *Memory) SetRunProvider(owner, id, providerName string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Provider = providerName
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunJudgeRoute stamps the judge route switch position a
// run is judged under (judge route switch, 2026-11-14),
// beside SetRunProvider: the provider stamp says "server"
// for every server-route run, and this stamp says which of
// the switch's three positions that server route resolved
// to, so the record proves the route after the fact.
func (m *Memory) SetRunJudgeRoute(owner, id, judgeRoute string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.JudgeRoute = judgeRoute
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunReplyTokens stamps the panel reply budget a run is
// judged under (calibration fix pack, 2026-11-11), beside the
// provider stamp: a verdict should always be able to say how
// much room its critics had to answer. Owner walled like
// every run write.
func (m *Memory) SetRunReplyTokens(owner, id string, tokens int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.ReplyTokens = tokens
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunEnginePrecheckMS stamps the rule engine
// precheck's measured duration on a run (TODO T-I.16),
// written by the precheck on every pass, success or
// failure: the ROI dashboard's precheck-seconds figure is
// built from these stamps and from nothing else. Owner
// walled like every run write.
func (m *Memory) SetRunEnginePrecheckMS(owner, id string, ms int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.EnginePrecheckMS = ms
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFallbackRoute stamps the route that took over when
// the capacity fallback chain moved a run's calls (TODO
// T-H.26 pattern 4). First write wins (data integrity lane
// item 4, Critic 3, 2026-12-06): the stamp is history, not
// current state, so a later firing never overwrites the
// first; before the lane the shared setter overwrote on
// every firing despite its own documented contract.
func (m *Memory) SetRunFallbackRoute(owner, id, route string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if run.FallbackRoute == "" {
		run.FallbackRoute = route
		m.runs[id] = run
	}
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFallbackModel stamps the local fallback judge's
// model when the server-route quota failover moves a run's
// calls to it (release 1.9.0). First write wins, the same
// history rule as SetRunFallbackRoute, in its own field: a
// quota failover can never overwrite the capacity chain's
// stamp, nor the reverse (data integrity lane item 4,
// Critic 3, 2026-12-06).
func (m *Memory) SetRunFallbackModel(owner, id, model string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if run.FallbackModel == "" {
		run.FallbackModel = model
		m.runs[id] = run
	}
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunGapAudit stores the reverse-audit loop's outcome
// on the run (TODO T-H.26 pattern 9).
func (m *Memory) SetRunGapAudit(owner, id string, rec GapAuditRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	stored := rec
	run.GapAudit = &stored
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunRiskLane stamps the intake risk score and lane decision on a run.
func (m *Memory) SetRunRiskLane(owner, id string, rec *RiskLaneRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if rec != nil {
		cp := *rec
		run.RiskLane = &cp
	} else {
		run.RiskLane = nil
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunPack stamps the Lane D pack provenance record on a
// run: the path the run took and, on the pack path, the
// bundle, slice, judge fit, calibration, and sandbox facts.
// The record is cloned in, so the caller's copy stays its
// own. A nil record clears the stamp.
func (m *Memory) SetRunPack(owner, id string, rec *PackRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if rec != nil {
		cp := *rec
		if rec.SliceIDs != nil {
			cp.SliceIDs = append([]string(nil), rec.SliceIDs...)
		}
		run.Pack = &cp
	} else {
		run.Pack = nil
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

func (m *Memory) SetRunProfile(owner, id, profile string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if profile == "" {
		return Run{}, fmt.Errorf("%w: profile is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Profile = profile
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunMode stores the run's effective critic mode (see
// Run.Mode). Creation stamps the requested mode; the panel
// dispatch re-stamps the EFFECTIVE mode before dispatch when
// routing changed what will actually run (the risk light lane
// cutting a panel run to one critic), so the record always
// says what judged, never only what was asked for. Only the
// two closed mode values are accepted.
func (m *Memory) SetRunMode(owner, id, mode string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if mode != RunModePanel && mode != RunModeSingle {
		return Run{}, fmt.Errorf("%w: mode must be %q or %q", ErrInvalidRecord, RunModePanel, RunModeSingle)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Mode = mode
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunDiagram stores the rendered relationship diagram on a run.
func (m *Memory) SetRunDiagram(owner, id, diagram string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Diagram = diagram
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunModel updates the resolved model name on a run (e.g. when a
// local judge route resolves to glimmer-30b instead of the default
// server label).
func (m *Memory) SetRunModel(owner, id, model string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if model == "" {
		return Run{}, fmt.Errorf("%w: model is required", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Model = model
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunVerification stores a pair run's cross-check list
// (TODO T-H.16). Called once, when the cross-check finishes;
// a failed cross-check never calls it, so the run keeps the
// nil that says "no verification list".
func (m *Memory) SetRunVerification(owner, id string, entries []VerificationEntry, drops int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	stored := make([]VerificationEntry, len(entries))
	copy(stored, entries)
	run.Verification = stored
	run.VerificationDrops = drops
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunCoverage stores the run's coverage receipts (TODO
// T-H.26 pattern 3). The store replaces the set it is
// handed; the dispatch caller merges a new execution's
// receipts over the stored ones per (section, pass, critic)
// cell before calling (gate fix round, 2026-12-04), so the
// stored set is the run's cumulative proof of who judged
// what, across the first pass and any resume.
func (m *Memory) SetRunCoverage(owner, id string, entries []CoverageEntry) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	stored := make([]CoverageEntry, len(entries))
	copy(stored, entries)
	run.Coverage = stored
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunStage records one pipeline stage's state on a run
// (the stage board's data). Stages are upserted by ID and
// keep first-seen order: re-marking a stage replaces its
// entry in place, a new stage appends. The detail is
// truncated to 200 bytes on a rune boundary, and the entry
// is stamped with the current time and format version. The
// stored entry and the returned run's stages are copies, so
// later mutation by the caller cannot rewrite the record.
func (m *Memory) SetRunStage(owner, id string, st StageState) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if !validStageID(st.ID) {
		return Run{}, fmt.Errorf("%w: unknown stage id %q", ErrInvalidRecord, st.ID)
	}
	if !validStageStatus(st.Status) {
		return Run{}, fmt.Errorf("%w: unknown stage status %q", ErrInvalidRecord, st.Status)
	}
	st.Detail = truncateStageDetail(st.Detail)
	st.UpdatedAt = time.Now().UTC()
	st.FormatVersion = FormatVersion
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	stages := copyStageStates(run.Stages)
	replaced := false
	for i := range stages {
		if stages[i].ID == st.ID {
			stages[i] = st
			replaced = true
			break
		}
	}
	if !replaced {
		stages = append(stages, st)
	}
	run.Stages = stages
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunRoute records the router's file census on a run.
// A nil inventory clears the census back to nil, the state
// that says no inventory was taken. The inventory is deep
// copied on the way in and on the way out, including both
// breakdown slices, so later mutation by the caller cannot
// rewrite the record.
func (m *Memory) SetRunRoute(owner, id string, inv *RouteInventory) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Route = copyRouteInventory(inv)
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunBaseline records a run's clean stamp (TODO T-H.22).
// A nil record clears the stamp back to nil. The record is
// copied on the way in and on the way out, like the route
// inventory, so later mutation by the caller cannot rewrite
// the stored stamp.
func (m *Memory) SetRunBaseline(owner, id string, b *BaselineRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Baseline = copyBaselineRecord(b)
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunSurveySHA stamps the pinned commit the run's repo
// survey was built or loaded for (TODO T-H.22). It is set
// when the survey stage resolves, before the panel starts,
// so the baseline stamp at the end of a clean run names the
// same commit the survey covered.
func (m *Memory) SetRunSurveySHA(owner, id, sha string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.SurveySHA = sha
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// DeleteRunFindingsForCritic removes every stored finding of
// one critic on one run (TODO T-H.17d): the finish-panel
// resume deletes a failed critic's checkpointed findings
// before the rerun, because the rerun re-judges every section
// and the final record must hold exactly one pass per critic.
// Owner walled like every run write.
//
// Engine findings are SPARED (gate fix round 4, 2026-12-05):
// the rule engine's promoted findings are stored under
// critic 1 with EngineRuleID set, but they belong to the
// deterministic engine pass, not to critic 1's judging pass,
// and the precheck never re-runs on a resume. Clearing on
// critic number alone deleted them on every resume that
// re-judged critic 1, and the re-synced findings total then
// hid the loss: the run could land complete with its engine
// findings silently gone. A finding with a non-empty
// EngineRuleID is never this clear's to remove; the precheck
// dedupes its own re-promotion against the standing copies
// on a from-start attempt, so sparing them cannot double
// them either.
func (m *Memory) DeleteRunFindingsForCritic(owner, runID string, critic int) (int, error) {
	if owner == "" {
		return 0, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[runID]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return 0, ErrNotFound
	}
	removed := 0
	for id, f := range m.findings {
		if f.RunID == runID && f.Critic == critic && f.EngineRuleID == "" {
			delete(m.findings, id)
			removed++
		}
	}
	if removed > 0 {
		run.FindingsTotal -= removed
		if run.FindingsTotal < 0 {
			run.FindingsTotal = 0
		}
		m.runs[runID] = run
	}
	m.mu.Unlock()
	if removed > 0 {
		m.persistRun(runID)
	}
	return removed, nil
}

// UpdateFindingConfidence rewrites one stored finding's
// confidence (TODO T-H.26 pattern 2: the verification
// stage's downgrade lands here). Owner-scoped like every
// finding write; the confidence must stay in 1..10.
func (m *Memory) UpdateFindingConfidence(owner, id string, confidence int) (Finding, error) {
	if owner == "" {
		return Finding{}, ErrInvalidOwner
	}
	if confidence < 1 || confidence > 10 {
		return Finding{}, fmt.Errorf("%w: confidence %d out of range 1..10", ErrInvalidRecord, confidence)
	}
	m.mu.Lock()
	f, ok := m.findings[id]
	if !ok || f.Owner != owner {
		m.mu.Unlock()
		return Finding{}, ErrNotFound
	}
	f.Confidence = confidence
	m.findings[id] = f
	runID := f.RunID
	m.mu.Unlock()
	m.persistRun(runID)
	return f, nil
}

// DeleteFinding removes one stored finding (TODO T-H.26
// pattern 2: a verification rejection that met the
// discipline bar lands here). The run's findings total
// moves with it, exactly as DeleteRunFindingsForCritic
// keeps it.
func (m *Memory) DeleteFinding(owner, id string) error {
	if owner == "" {
		return ErrInvalidOwner
	}
	m.mu.Lock()
	f, ok := m.findings[id]
	if !ok || f.Owner != owner {
		m.mu.Unlock()
		return ErrNotFound
	}
	delete(m.findings, id)
	if run, rok := m.runs[f.RunID]; rok && run.Owner == owner {
		run.FindingsTotal--
		if run.FindingsTotal < 0 {
			run.FindingsTotal = 0
		}
		m.runs[f.RunID] = run
	}
	m.mu.Unlock()
	m.persistRun(f.RunID)
	return nil
}

// RecordRunDrops adds gate drop counts, keyed by drop reason, to
// owner's run. Counts accumulate: a caller reporting drops for a
// later stage adds to what earlier stages recorded. Zero and
// negative counts are ignored, and an empty report leaves the run
// untouched (in particular it does not turn "never recorded" into
// "recorded as zero").
func (m *Memory) RecordRunDrops(owner, id string, drops map[string]int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	changed := false
	for reason, n := range drops {
		if n <= 0 {
			continue
		}
		if run.Drops == nil {
			run.Drops = make(map[string]int)
		}
		run.Drops[reason] += n
		changed = true
	}
	if !changed {
		out := cloneRun(run)
		m.mu.Unlock()
		return out, nil
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunDropCount sets ONE drop count to an exact value,
// replacing whatever earlier executions recorded, and
// removes the key at zero. It exists for the counts that
// describe current state rather than accumulated events:
// coverage_gap is recomputed on every execution from the
// run's MERGED coverage receipts (the stored set the
// resume merge maintains in the run dispatch) against the
// run's full seated set, so a resume that closes a
// coverage gap clears the flag its first pass set, and a
// resume that never seats the owing critics leaves it
// standing (gate fix round 7, 2026-12-05).
// coverage_reduced is recomputed from the execution that
// just ran: the units risk routing seated below the full
// set in that pass. Gate drop counts keep using
// RecordRunDrops and its accumulate semantics.
func (m *Memory) SetRunDropCount(owner, id, reason string, n int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	if reason == "" {
		return Run{}, fmt.Errorf("%w: drop reason is required", ErrInvalidRecord)
	}
	if n < 0 {
		return Run{}, fmt.Errorf("%w: drop count must not be negative", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if n == 0 {
		delete(run.Drops, reason)
	} else {
		if run.Drops == nil {
			run.Drops = make(map[string]int)
		}
		run.Drops[reason] = n
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// setRunDropFamily rewrites one accounting family from a
// per-critic share map in a single locked write: every key
// of the family is replaced, positive shares land under
// their "#<critic>" keys, and the bare key carries the sum
// (and is removed at zero). The settle in the run pipeline
// computes the shares; this door keeps the family's shape
// invariant no matter what the record carried before.
func (m *Memory) setRunDropFamily(owner, id, family string, shares map[int]int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	total := 0
	for c, n := range shares {
		if (c < 0 && c != ShareEngine) || n < 0 {
			return Run{}, fmt.Errorf("%w: drop share for critic %d must not be negative", ErrInvalidRecord, c)
		}
		total += n
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if run.Drops == nil {
		run.Drops = map[string]int{}
	}
	prefix := family + "#"
	for key := range run.Drops {
		if key == family || strings.HasPrefix(key, prefix) {
			delete(run.Drops, key)
		}
	}
	for c, n := range shares {
		if n > 0 {
			if c == ShareEngine {
				run.Drops[prefix+"engine"] = n
			} else {
				run.Drops[prefix+strconv.Itoa(c)] = n
			}
		}
	}
	if total > 0 {
		run.Drops[family] = total
	}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFindingStoreFailures settles the run's
// finding_store_failed accounting from per-critic shares;
// see setRunDropFamily.
func (m *Memory) SetRunFindingStoreFailures(owner, id string, shares map[int]int) (Run, error) {
	return m.setRunDropFamily(owner, id, dropFamilyFindingStore, shares)
}

// SetRunDropRecordFailures settles the run's
// drop_record_failed accounting from per-critic shares; see
// setRunDropFamily.
func (m *Memory) SetRunDropRecordFailures(owner, id string, shares map[int]int) (Run, error) {
	return m.setRunDropFamily(owner, id, dropFamilyDropRecord, shares)
}

// AppendRunDropDetails adds dropped-finding records to
// owner's run, in the order given. An empty report leaves the
// run untouched, mirroring RecordRunDrops: "never recorded"
// stays a different statement from "recorded".
func (m *Memory) AppendRunDropDetails(owner, id string, details []DropRecord) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	if len(details) == 0 {
		out := cloneRun(run)
		m.mu.Unlock()
		return out, nil
	}
	run.DropDetails = append(run.DropDetails, details...)
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// SetRunFindingsTotal corrects the run record's finding
// total (TODO T-H.17d): the finish-panel resume rebuilds
// the total from the stored findings after deleting and
// re-adding a critic's pass, because checkpointed adds
// during the rerun race the resume's own bookkeeping.
// Owner walled like every run write.
func (m *Memory) SetRunFindingsTotal(owner, id string, total int) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.FindingsTotal = total
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// AddFinding validates a finding and checks that its run exists and
// belongs to the same owner. Cross-owner findings are refused.
// MarkResultEmailed stamps the results email as sent for
// owner's run. Owner walled like every other run write: a
// foreign owner's run answers ErrNotFound, never a stamp.
func (m *Memory) MarkResultEmailed(owner, id string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.ResultEmailedAt = time.Now().UTC()
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// ClearResultEmailed removes the sent stamp from owner's
// run. It exists for the failure email's stamp-before-send
// discipline (gate fix round 10, 2026-12-05): the failure
// email stamps before it sends so a process death inside
// the send window can never duplicate the email, and a
// send that returns an error clears the stamp again so a
// later lawful path can still deliver it. Owner walled
// like every run write.
func (m *Memory) ClearResultEmailed(owner, id string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.ResultEmailedAt = time.Time{}
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

// MarkRunFiled records where a finished run's report was
// filed: the results repo, the folder inside it, and the
// commit. Owner walled like every run write.
func (m *Memory) MarkRunFiled(owner, id, repo, path, commit string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.ResultsRepo = repo
	run.ResultsPath = path
	run.ResultsCommit = commit
	m.runs[id] = run
	out := cloneRun(run)
	m.mu.Unlock()
	m.persistRun(id)
	return out, nil
}

func (m *Memory) AddFinding(f Finding) (Finding, error) {
	if f.Owner == "" {
		return Finding{}, ErrInvalidOwner
	}
	if f.ID == "" || f.RunID == "" || f.Title == "" {
		return Finding{}, fmt.Errorf("%w: finding id, run id and title are required", ErrInvalidRecord)
	}
	if f.Confidence < 1 || f.Confidence > 10 {
		return Finding{}, fmt.Errorf("%w: confidence %d out of range 1..10", ErrInvalidRecord, f.Confidence)
	}
	m.mu.Lock()
	run, ok := m.runs[f.RunID]
	if !ok {
		m.mu.Unlock()
		return Finding{}, ErrNotFound
	}
	// The critic bound is the run's own panel size (Wave 2
	// Lane H), read after the run is in hand.
	if seats := run.PanelSeats(); f.Critic < 1 || f.Critic > seats {
		m.mu.Unlock()
		return Finding{}, fmt.Errorf("%w: critic %d out of range 1..%d", ErrInvalidRecord, f.Critic, seats)
	}
	if run.Owner != f.Owner {
		m.mu.Unlock()
		m.logf("store: add finding refused id=%q reason=owner_mismatch run_owner=%s", f.ID, run.Owner)
		return Finding{}, ErrNotFound
	}
	if _, exists := m.findings[f.ID]; exists {
		m.mu.Unlock()
		return Finding{}, ErrDuplicate
	}
	f.FormatVersion = FormatVersion
	if f.CreatedAt.IsZero() {
		f.CreatedAt = time.Now().UTC()
	}
	// Provenance (data integrity lane item 3, Critic 3,
	// 2026-12-06): a finding that arrives without its
	// provenance is stamped from the run record as it stands
	// at insert time: the route and model that produced it and
	// the attempt in flight. A caller that sets the fields
	// explicitly keeps its values. The insert-only rule above
	// (a duplicate ID is refused) is what makes the stamp
	// permanent: no later write path touches a stored finding's
	// provenance, so panel starts, retries, and resumes that
	// re-resolve the route can never re-attribute it.
	if f.JudgeRoute == "" {
		f.JudgeRoute = run.JudgeRoute
	}
	if f.Model == "" {
		f.Model = run.Model
	}
	if f.Attempt == 0 {
		f.Attempt = run.AttemptNumber()
	}
	// Pack provenance (Lane D, 2026-12-09): the same
	// fill-if-blank discipline over the run's pack record. A
	// caller that ties the finding to one slice (the panel
	// store path, which knows the section the finding came
	// from) keeps its PackSlices; a caller that cannot tie it
	// receives the run's full slice set, the honest
	// granularity. A legacy run's pack record carries no
	// provenance, so its findings stay empty here, exactly
	// distinguishable from a pack-fed run's.
	if run.Pack != nil {
		if f.PackBundleID == "" {
			f.PackBundleID = run.Pack.BundleID
		}
		if len(f.PackSlices) == 0 && len(run.Pack.SliceIDs) > 0 {
			f.PackSlices = append([]string(nil), run.Pack.SliceIDs...)
		}
		if f.PackSourceCommit == "" {
			f.PackSourceCommit = run.Pack.SourceCommit
		}
		if f.JudgeFitID == "" {
			f.JudgeFitID = run.Pack.JudgeFitID
		}
		if f.CalibrationVerdict == "" {
			f.CalibrationVerdict = run.Pack.CalibrationVerdict
		}
		if f.CalibrationFactor == 0 {
			f.CalibrationFactor = run.Pack.CalibrationFactor
		}
		if f.CountingLabel == "" {
			f.CountingLabel = run.Pack.CountingLabel
		}
	}
	if f.PackSlices != nil {
		f.PackSlices = append([]string(nil), f.PackSlices...)
	}
	m.findings[f.ID] = f
	run.FindingsTotal++
	m.runs[f.RunID] = run
	m.mu.Unlock()
	m.persistRun(f.RunID)
	return f, nil
}

// ListFindings returns findings for owner's run only. If the run is not
// owner's, the result is empty, never the other owner's findings.
func (m *Memory) ListFindings(owner, runID string) []Finding {
	if owner == "" {
		return nil
	}
	m.mu.RLock()
	defer m.mu.RUnlock()
	run, ok := m.runs[runID]
	if !ok || run.Owner != owner {
		return nil
	}
	var out []Finding
	for _, f := range m.findings {
		if f.RunID == runID && f.Owner == owner {
			out = append(out, f)
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.Before(out[j].CreatedAt)
		}
		return out[i].ID < out[j].ID
	})
	return out
}

// GetFinding returns a finding only when it belongs to owner.
func (m *Memory) GetFinding(owner, id string) (Finding, error) {
	if owner == "" {
		return Finding{}, ErrInvalidOwner
	}
	m.mu.RLock()
	defer m.mu.RUnlock()
	f, ok := m.findings[id]
	if !ok || f.Owner != owner {
		return Finding{}, ErrNotFound
	}
	return f, nil
}

// AddTokenLog validates and appends a token log. The run must exist and
// belong to the same owner.
func (m *Memory) AddTokenLog(log TokenLog) error {
	if log.Owner == "" {
		return ErrInvalidOwner
	}
	if log.RunID == "" || log.Model == "" {
		return fmt.Errorf("%w: token log run id and model are required", ErrInvalidRecord)
	}
	if log.InputTokens < 0 || log.OutputTokens < 0 {
		return fmt.Errorf("%w: token counts cannot be negative", ErrInvalidRecord)
	}
	m.mu.Lock()
	run, ok := m.runs[log.RunID]
	if !ok {
		m.mu.Unlock()
		return ErrNotFound
	}
	if run.Owner != log.Owner {
		m.mu.Unlock()
		m.logf("store: add token log refused run=%q reason=owner_mismatch", log.RunID)
		return ErrNotFound
	}
	log.FormatVersion = FormatVersion
	if log.At.IsZero() {
		log.At = time.Now().UTC()
	}
	m.tokenLogs = append(m.tokenLogs, log)
	m.mu.Unlock()
	m.persistRun(log.RunID)
	return nil
}

// ListTokenLogs returns token logs for owner's run only.
func (m *Memory) ListTokenLogs(owner, runID string) []TokenLog {
	if owner == "" {
		return nil
	}
	m.mu.RLock()
	defer m.mu.RUnlock()
	run, ok := m.runs[runID]
	if !ok || run.Owner != owner {
		return nil
	}
	var out []TokenLog
	for _, log := range m.tokenLogs {
		if log.RunID == runID && log.Owner == owner {
			out = append(out, log)
		}
	}
	return out
}

// TokenTotals sums token use for owner's run only. Another owner's run
// totals to zero.
func (m *Memory) TokenTotals(owner, runID string) (input int, output int) {
	for _, log := range m.ListTokenLogs(owner, runID) {
		input += log.InputTokens
		output += log.OutputTokens
	}
	return input, output
}

func isTerminalStatus(status string) bool {
	return status == StatusDone || status == StatusFailed || status == StatusBlocked
}
