package runexec

// Local panel slot lifecycle registry (gate fix round 2,
// 2026-12-05): the local panel slot is a single
// process-wide mutex with an UNBOUNDED queue: executions
// launch as bare goroutines and block on the lock, so a
// third concurrent local execution legitimately waits
// behind two full executions before its own panel
// deadline arms. The watchdog's reap basis used to fold
// a bounded slot wait into the budget (twice the stage
// tail), which cannot bound an unbounded queue: a
// waiting execution could be reaped mid-panel for time
// it spent queued, through no fault of its own.
//
// Queue time must never count, so the slot lifecycle is
// tracked here, in an attempt-owned in-memory registry
// following the run cancel registry's discipline
// (runs_api.go): an entry is registered WAITING before
// the lock is attempted, marked ACQUIRED when the lock
// is taken, and removed when the execution releases the
// slot. The watchdog consults the registry for the run's
// CURRENT attempt only: a waiting execution is skipped
// outright (its panel deadline has not armed), and an
// acquired execution is aged from its acquisition time,
// not from its launch. Entries are process state, like
// the cancel registry: a restart orphans the executions
// themselves, and the boot reap owns those runs.

import "time"

// localPanelSlotEntry is one run's slot lifecycle state:
// who is waiting or holding, since when, and (once the
// lock is taken) when the hold began.
type localPanelSlotEntry struct {
	attempt      int
	waitingSince time.Time
	acquiredAt   time.Time // zero while the execution is still waiting
}

// registerLocalPanelWaiting records that an execution is
// about to wait for (or immediately take) the local
// panel slot. Registration follows the cancel registry's
// ownership rule, mirrored for a queue: a registration
// from a HIGHER attempt replaces the standing entry (the
// newer attempt is the run's present; a superseded
// holder's stale entry must yield to its retry's waiting
// registration), a registration from a LOWER attempt is
// ignored, and a same-attempt re-registration keeps the
// original waiting time.
func (e *Engine) registerLocalPanelWaiting(runID string, attempt int) {
	if runID == "" {
		return
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	if e.localPanelSlots == nil {
		e.localPanelSlots = map[string]localPanelSlotEntry{}
	}
	if standing, ok := e.localPanelSlots[runID]; ok && standing.attempt >= attempt {
		return
	}
	e.localPanelSlots[runID] = localPanelSlotEntry{attempt: attempt, waitingSince: time.Now().UTC()}
}

// markLocalPanelAcquired stamps the acquisition time on
// the caller's own entry. An entry owned by another
// attempt is left untouched: a superseded execution
// taking the lock late must not move its successor's
// clock.
func (e *Engine) markLocalPanelAcquired(runID string, attempt int) {
	if runID == "" {
		return
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	if entry, ok := e.localPanelSlots[runID]; ok && entry.attempt == attempt {
		entry.acquiredAt = time.Now().UTC()
		e.localPanelSlots[runID] = entry
	}
}

// releaseLocalPanelSlot removes the caller's own entry
// when its execution releases the slot. An entry owned
// by another attempt is left standing: a superseded
// execution unwinding late must not unregister its
// successor's wait or hold.
func (e *Engine) releaseLocalPanelSlot(runID string, attempt int) {
	if runID == "" {
		return
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	if entry, ok := e.localPanelSlots[runID]; ok && entry.attempt == attempt {
		delete(e.localPanelSlots, runID)
	}
}

// localPanelSlotFor returns the run's standing slot
// entry, if any. The watchdog compares the entry's
// attempt against the run's current attempt itself: an
// entry owned by another attempt says nothing about the
// current execution's slot state.
func (e *Engine) localPanelSlotFor(runID string) (localPanelSlotEntry, bool) {
	if runID == "" {
		return localPanelSlotEntry{}, false
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	entry, ok := e.localPanelSlots[runID]
	return entry, ok
}
