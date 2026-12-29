package runexec

// Run watchdog (harness fix, 2026-11-07): no run may sit in a
// live state forever. Two failure shapes proved the need: a
// panel whose provider calls outlived the process (a deploy
// restart orphaned the run at 56 percent for over an hour,
// nothing marked it, nothing reported it), and any future hang
// in the pipeline itself. The watchdog reaps runs whose start
// is older than the run's own budget:
//
//   - At boot, every run hydrated in a live state is reaped at
//     once: the process that owned it is gone, so it can never
//     finish.
//   - A periodic sweep reaps live runs whose current
//     attempt is older than CRITIC_RUN_MAX_AGE_MIN
//     (defaulting to the attempt's own deadline
//     structure: one full stage tail plus one per-unit
//     budget of surrounding work; gate fix round 1,
//     2026-12-05, derivation corrected in gate fix
//     round 2, 2026-12-05). Time an execution spends
//     queued for the single local panel slot never
//     counts: the sweep consults the slot lifecycle
//     registry (local_panel_slot.go), skips an execution
//     still waiting for the slot, and ages an acquired
//     one from its acquisition time.
//
// A reaped run lands in the failed state through failRun, so
// its owner gets the plain reason, exactly like any other
// failure. Since release 1.10.0 the reap also consumes one
// of the run's attempts (run_retry.go): while attempts
// remain, the retry starts a fresh attempt once the server
// is back, so a deploy restart no longer kills a run for
// good; the failure email goes out only when the last
// attempt is reaped or fails. The reap is recorded on the
// diag channel with the run id and its age.

import (
	"errors"
	"os"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/store"
)

// errRunReaped is the pipeline-shaped error the watchdog hands
// failRun; plainFailureReason maps the reap stage to plain
// words for the run page.
var errRunReaped = errors.New("run exceeded its time budget and was stopped by the watchdog")

// runMaxAge is the watchdog budget for one attempt of one
// run: CRITIC_RUN_MAX_AGE_MIN minutes when set and sane,
// otherwise the attempt's own deadline structure, derived
// from the budgets the execution actually arms (gate fix
// round 1, 2026-12-05). The derivation the reliability
// lane landed (the panel budget plus one unit budget)
// rested on a false premise: only the panel phase runs
// on the panel context. Every stage after it arms a
// FRESH whole-run budget of its own: the findings verify
// (verify_stage.go), the adversarial verify on risk-lane
// runs (the same stage, a second arming), the gap audit
// PER ROUND up to the configured round cap
// (reverse_audit.go), and the pair cross-check
// (crosscheck.go). An attempt whose panel took 50 minutes
// can therefore be legitimately inside its verify or
// audit stage, on a deadline nowhere near expired, at
// ages the old formula reaped mid-stage, burning one of
// its attempts and discarding the in-flight round's work.
//
// The structure, counted from the same config the
// dispatch reads: one panel budget per armable stage
// (panel, verify, cross-check, plus the adversarial
// verify when risk lanes are on, plus one per gap audit
// round when the audit is on), which is the execution's
// tail; ONE tail, plus one unit budget of surrounding
// work (ingest and fetch before the panel, the landing
// after it). Round 1 doubled the tail to cover the wait
// for the single local panel slot, but the slot queue is
// unbounded (executions launch as bare goroutines and
// block on one process-wide lock), so no multiple of the
// tail bounds the wait: a third concurrent local
// execution legitimately queues behind two full tails.
// Round 2 (2026-12-05) removes queue time from the age
// instead of budgeting for it: the slot lifecycle
// registry (local_panel_slot.go) tracks each local
// execution waiting and acquired, the sweep skips a
// waiting execution outright, and an acquired execution
// is aged from its acquisition. What this budget bounds
// is therefore exactly the execution's own armed work:
// per-run depth and lane gates only ever REMOVE stages
// from an execution, so an attempt aged past one tail
// plus the unit allowance, counted from its launch (or,
// for a local execution, from its slot acquisition), has
// outlived every deadline it was given, and the reap is
// what names it. The boot reap (a zero budget) and the
// operator's env override are unchanged.
func (e *Engine) runMaxAge() time.Duration {
	if raw := strings.TrimSpace(os.Getenv("CRITIC_RUN_MAX_AGE_MIN")); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil && n > 0 {
			return time.Duration(n) * time.Minute
		}
	}
	stages := 3 // the panel, the findings verify, the pair cross-check
	if e.cfg.RiskLanesEnabled {
		stages++ // the adversarial verify arms its own fresh budget
	}
	if e.cfg.GapAudit {
		// The rounds term mirrors the dispatch's own
		// floor (gate fix round 2, 2026-12-05):
		// gapaudit.RoundCap floors a non-positive cap at
		// 1, so with GAP_AUDIT_MAX_ROUNDS=0 or negative
		// the audit still arms one round, and the basis
		// must count it.
		rounds := e.cfg.GapAuditMaxRounds
		if rounds < 1 {
			rounds = 1
		}
		stages += rounds // one fresh budget per audit round
	}
	tail := e.cfg.PanelTimeout() * time.Duration(stages)
	return tail + e.cfg.PanelUnitTimeout()
}

// attemptAgeBasis returns the instant one attempt's
// watchdog age is counted from, and whether the attempt
// is exempt from the sweep this pass (gate fix round 2,
// 2026-12-05). The base rule is the attempt's launch:
// the later of the run's creation and its current
// attempt's start stamp. A local execution's slot
// lifecycle then adjusts it, consulted only when the
// registry's standing entry belongs to the run's CURRENT
// attempt: an execution still waiting for the slot is
// exempt (its panel deadline has not armed, however old
// its launch), and an acquired execution ages from its
// acquisition time when that is later than its launch.
// An entry owned by another attempt, or no entry at all
// (a non-local run, or an execution that never reached
// the slot), leaves launch aging exactly as it was.
func (e *Engine) attemptAgeBasis(run store.Run) (time.Time, bool) {
	basis := run.CreatedAt
	if run.AttemptStartedAt.After(basis) {
		basis = run.AttemptStartedAt
	}
	if entry, ok := e.localPanelSlotFor(run.ID); ok && entry.attempt == run.AttemptNumber() {
		if entry.acquiredAt.IsZero() {
			return basis, true
		}
		if entry.acquiredAt.After(basis) {
			basis = entry.acquiredAt
		}
	}
	return basis, false
}

// ReapStaleRuns fails every live run older than maxAge. It
// returns how many runs it reaped. Called once at boot with a
// zero budget (every hydrated live run is an orphan by
// definition) and then on a sweep.
func (e *Engine) ReapStaleRuns(maxAge time.Duration) int {
	if e.runs == nil {
		return 0
	}
	now := time.Now().UTC()
	reaped := 0
	for _, owner := range e.runs.Owners() {
		for _, run := range e.runs.ListRuns(owner) {
			if run.Status != store.StatusQueued && run.Status != store.StatusIngesting && run.Status != store.StatusRunning {
				continue
			}
			// Age runs from the current attempt's start
			// (release 1.10.0): a run on its second or
			// third automatic attempt has legitimately
			// lived longer than one attempt's budget, and
			// reaping it for its total age would spend
			// the retry budget the retry module granted.
			// The basis comes from attemptAgeBasis, which
			// also exempts a local execution still
			// waiting for the panel slot: its queue time
			// never counts (gate fix round 2, 2026-12-05).
			// The boot reap (a zero budget) takes every
			// live run regardless.
			attemptStart, waiting := e.attemptAgeBasis(run)
			if maxAge > 0 && waiting {
				continue
			}
			if maxAge > 0 && now.Sub(attemptStart) < maxAge {
				continue
			}
			if e.reapRun(owner, run, maxAge, now) {
				reaped++
			}
		}
	}
	return reaped
}

// reapRun reaps ONE run the sweep snapshot judged stale,
// revalidating the snapshot against a fresh read first
// (gate fix round 5, 2026-12-05). The sweep works from a
// per-owner snapshot that can be whole seconds old by the
// time it reaches an entry (an exhaustion email in an
// earlier entry's reap is a synchronous send), and the
// reap used to cancel and fail from the snapshot alone: a
// run that had failed on its own and relaunched while the
// sweep worked had its FRESH attempt's context cancelled,
// the reaped reason stamped over the live attempt, and a
// phantom failure recorded under the successor's number,
// burning two attempts for one genuine failure. The reap
// now re-reads the record and acts only when the fresh
// record is still live, still on the attempt the snapshot
// observed, and still stale for that attempt; anything
// else is skipped and named on the diag channel.
func (e *Engine) reapRun(owner string, snap store.Run, maxAge time.Duration, now time.Time) bool {
	fresh, err := e.runs.GetRun(owner, snap.ID)
	if err != nil {
		e.log.Refuse("runs", "run_reap_read_failed", "the watchdog could not re-read a run to revalidate its reap; the reap is skipped this sweep", "owner", owner, "run_id", snap.ID, "error", err.Error())
		return false
	}
	if fresh.Status != store.StatusQueued && fresh.Status != store.StatusIngesting && fresh.Status != store.StatusRunning {
		return false
	}
	if fresh.AttemptNumber() != snap.AttemptNumber() {
		e.log.Info("runs", "run_reap_skipped_attempt_moved", "the watchdog skipped a reap: the run's attempt advanced after the sweep snapshot, so the live attempt owns the record and the reap would have failed the wrong attempt", "owner", owner, "run_id", snap.ID, "snapshot_attempt", snap.AttemptNumber(), "current_attempt", fresh.AttemptNumber())
		return false
	}
	// Gate runs are never the watchdog's to fail (gate
	// fix round 7, 2026-12-05): the sweep used to run a
	// stale gate run through failRunForAttempt like any
	// other run, so the retry machinery recorded a
	// history entry, launched or exhausted attempts, and
	// at exhaustion emailed that the launch material was
	// unavailable, all while the gate execution was still
	// judging; the gate execution could then land done
	// over the failed record, or its no-identity failRun
	// appended a second history record. A gate run's
	// failure processing belongs to the gate execution
	// alone (gate_runner.go), so the reap skips it: no
	// history record, no exhaustion email, no status
	// flip from the watchdog. A gate run orphaned by a
	// server restart therefore keeps its live state until
	// its upload is replaced by a new submission, the
	// remedy the gate module already names for its runs.
	if isGateRun(fresh) {
		e.log.Info("runs", "run_reap_skipped_gate_run", "the watchdog skipped a reap: the run is a gate run, whose failure processing belongs to the gate execution alone", "owner", owner, "run_id", fresh.ID, "status", fresh.Status)
		return false
	}
	// The staleness revalidation uses the same basis as
	// the sweep (gate fix round 2, 2026-12-05): a run
	// whose current attempt is still waiting for the
	// local panel slot, or whose slot acquisition is
	// fresh enough, is not stale, whatever the snapshot
	// said.
	attemptStart, waiting := e.attemptAgeBasis(fresh)
	if maxAge > 0 && waiting {
		return false
	}
	if maxAge > 0 && now.Sub(attemptStart) < maxAge {
		return false
	}
	e.log.Refuse("runs", "run_reaped", "run stopped by the watchdog: it outlived its time budget", "owner", owner, "run_id", fresh.ID, "status", fresh.Status, "progress", fresh.Progress, "age_min", int(now.Sub(fresh.CreatedAt).Minutes()), "budget_min", int(maxAge.Minutes()))
	e.cancelActiveRun(fresh.ID)
	// The failure is claimed under the revalidated
	// attempt's number (gate fix round 6, 2026-12-05): if
	// the execution's own failure processing lands in the
	// gap after this revalidation, or already landed, the
	// claimed identity refuses the second processing
	// instead of double-recording the failure.
	e.failRunForAttempt(owner, fresh.ID, fresh.AttemptNumber(), "reaped", errRunReaped, fresh.SourceType, fresh.Source)
	return true
}

// RunWatchdogLoop sweeps on an interval until the process
// goes away. The interval is config too
// (CRITIC_RUN_WATCHDOG_SEC, default 60 seconds).
func (e *Engine) RunWatchdogLoop() {
	interval := 60 * time.Second
	if raw := strings.TrimSpace(os.Getenv("CRITIC_RUN_WATCHDOG_SEC")); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil && n >= 5 {
			interval = time.Duration(n) * time.Second
		}
	}
	tick := time.NewTicker(interval)
	defer tick.Stop()
	for range tick.C {
		e.ReapStaleRuns(e.runMaxAge())
	}
}
