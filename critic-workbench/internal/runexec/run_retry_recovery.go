package runexec

// Boot recovery for owed retries (gate fix round 2,
// 2026-12-05): the retry gate parks a failed run's
// relaunch on a judge health probe for up to the
// configured wait budget, in exactly the judge-down
// conditions where an operator restart is most likely.
// Before the RetryPending stamp existed, a restart during
// that park abandoned the pending retry: the run sat
// failed with attempts remaining, the boot path only
// reaped queued, ingesting, and running runs, and nothing
// relaunched the retry or sent the failure email. Only a
// manual finish-panel resume recovered it, and only if
// someone noticed.
//
// The failure tail now stamps the owed retry on the run
// record before the probe wait begins (run_retry.go), and
// this recovery finishes the processing for every failed
// run a restart leaves stamped. It deliberately does NOT
// re-enter handleFailedAttempt: the interrupted tail had
// already recorded the failed attempt in the run's
// history before it stamped and parked, so re-entering
// would record the attempt a second time. It resumes the
// tail at the point the restart cut it, and the cut point
// is read off the record by comparing the last RECORDED
// attempt (the history's tail entry) with the last BEGUN
// attempt (the record's attempt stamp, AttemptNumber):
//
//   - Parked (recorded == begun): the tail recorded the
//     failed attempt, stamped the owed retry, and parked
//     in the probe wait; the restart cut the wait. The
//     probe gate runs again, then the NEXT attempt
//     launches through the ordinary starter.
//   - Begun (begun == recorded + 1): the tail (or the
//     finish-panel door's takeover) got one step further:
//     the next attempt was already stamped on the record
//     and the process died before the launch funnel
//     cleared the stamp and launched it. That begun
//     attempt never executed, so the recovery executes
//     THAT attempt: no new stamp (the store's stamp is
//     monotonic and would refuse the same number, and the
//     next number would burn this attempt unrun), no
//     history entry (its failure, if it fails, records
//     itself), and never the exhaustion branch: a begun
//     attempt at the cap is the run's last attempt, owed
//     a run, not an email. The probe gate still runs
//     first, exactly as it would have in the tail.
//   - Inconsistent (any other relation): the launch
//     sequence cannot leave the two numbers further apart
//     than the begun shape or with the history ahead of
//     the stamp, so such a record was not produced by an
//     interrupted launch; it closes through the defensive
//     exhaustion, with its one failure email. A parked run
//     AT its attempt cap lands here in effect as well: its
//     history is complete and no attempt remains to
//     launch, so exhaustion is the only honest close.
//
// A stamped run whose launch material is gone (a pasted
// text run, whose material the workbench does not retain
// across a restart) takes the exhaustion path in either
// launchable shape, exactly as the retry machinery
// already treats a text run orphaned by a restart. Every
// recovery is named on the diag channel per run, with its
// shape and outcome.
//
// Startup shape (gate fix round 3, 2026-12-05): the
// recovery is launched in its own goroutine from
// buildServer, alongside serving, never synchronously
// before it: a recovered run re-runs the probe gate, and
// while the judge is down that wait can run to the full
// configured budget per run, so a synchronous pass would
// hold the whole server (and the watchdog loop's start)
// hostage in exactly the judge-down conditions the
// recovery exists for.
//
// Interleave guards (corrected in gate fix round 4,
// 2026-12-05; the structural close in gate fix round 5):
// the round 3 text here claimed the interleaves were
// guarded by the failure stripe plus a stamp
// revalidation on a fresh read under it. That was only
// half true: the finish-panel door took NO failure
// stripe, and the fresh read happened once, BEFORE the
// probe wait, so a door takeover during the wait (stamp
// the next attempt, clear RetryPending, launch) left the
// waking recovery acting on a stale snapshot. Round 4
// added the post-wait revalidation, the door's
// unconditional stamp clear, and starter outcomes. Round
// 5 closed the family structurally: the finish door now
// holds the run's failure stripe across its WHOLE
// takeover (entry read, refusal checks, attempt stamp,
// stamp clear, per-critic prep), the same stripe this
// recovery and the failure tails hold across their
// stamp-to-launch sequences, so a takeover can no longer
// land inside any of those sequences at all; a finish
// call that arrives during a probe park waits out the
// park (bounded by the configured wait budget) and then
// acts on the record the tail actually left. The guards
// that remain, as defense in depth behind the stripe:
// the post-wait revalidation (against any mover that
// does not hold the stripe), the door's unconditional
// stamp clear once its own stamp lands, the store's
// monotonic attempt stamp (a starter acting on a stale
// snapshot is refused at the stamp, and the tails clear
// their stamp and stand down on that refusal, and on an
// attempt_moved revalidation), and
// retry_pending_recovered reporting its relaunched
// outcome only after the starter has accepted the
// launch, never before the wait.

import (
	"criticworkbench/internal/store"
)

// RecoverPendingRetries finishes the interrupted failure
// processing for every stamped failed run. Launched once
// at boot in its own goroutine (see the header): it runs
// alongside serving, after the store hydrates.
func (e *Engine) RecoverPendingRetries() {
	if e.runs == nil {
		return
	}
	for _, owner := range e.runs.Owners() {
		for _, run := range e.runs.ListRuns(owner) {
			if run.Status != store.StatusFailed || !run.RetryPending {
				continue
			}
			e.recoverPendingRetry(owner, run.ID)
		}
	}
}

// recoverPendingRetry finishes one stamped run's owed
// processing, under the run's failure stripe like every
// other failure processor, revalidating the stamp on a
// fresh read first. The shape analysis in the file header
// routes it: parked, begun, or inconsistent.
func (e *Engine) recoverPendingRetry(owner, runID string) {
	unlock := e.lockRunFailure(runID)
	defer unlock()
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || run.Status != store.StatusFailed || !run.RetryPending {
		return
	}
	begun := run.AttemptNumber()
	recorded := 0
	stage := "panel"
	if n := len(run.AttemptHistory); n > 0 {
		recorded = run.AttemptHistory[n-1].Number
		if s := run.AttemptHistory[n-1].Stage; s != "" {
			stage = s
		}
	}
	max := e.maxRunAttempts()
	// exhaustedHere closes the run through the defensive
	// exhaustion: the parked-at-cap shape (history
	// complete, no attempt left to launch) and the
	// inconsistent shape (a relation between the recorded
	// and begun numbers no interrupted launch can leave).
	exhaustedHere := func(shape string) {
		e.log.Refuse("runs", "retry_pending_recovered", "boot recovery found a stamped run with no attempt left to launch; the run is exhausted and its failure email goes out", "owner", owner, "run_id", runID, "attempt", recorded, "begun_attempt", begun, "shape", shape, "outcome", "exhausted_no_attempts")
		e.exhaustRun(owner, runID, "")
	}
	switch {
	case recorded == begun:
		// Parked shape. At the cap there is no next
		// attempt to launch: the defensive exhaustion.
		if begun >= max {
			exhaustedHere("parked")
			return
		}
	case begun == recorded+1:
		// Begun shape: the stamped attempt itself is
		// owed its execution, at any point under or at
		// the cap. Nothing to decide here; the launch
		// below executes it.
	default:
		exhaustedHere("inconsistent")
		return
	}
	launch, ok := e.launchFor(owner, run)
	if !ok {
		shape := "parked"
		if begun == recorded+1 {
			shape = "begun"
		}
		e.log.Refuse("runs", "retry_pending_recovered", "boot recovery found a stamped run whose launch material is gone; the run is exhausted and its failure email goes out", "owner", owner, "run_id", runID, "attempt", recorded, "begun_attempt", begun, "shape", shape, "outcome", "exhausted_no_launch")
		e.exhaustRun(owner, runID, retryImpossibleNote(run))
		return
	}
	// Both launch shapes re-run the probe gate, then
	// REVALIDATE before anything launches (gate fix round
	// 4, 2026-12-05): the wait can park for the full
	// budget, and a mover that does not hold the failure
	// stripe can still change the run under it, leaving
	// the pre-wait snapshot stale. (The finish door held
	// no stripe at round 4 and could take the run over
	// mid-wait; since gate fix round 5 it holds the
	// stripe across its whole takeover, so its takeovers
	// serialize with this recovery instead.) When the
	// drift is the attempt moving, the stamp this
	// recovery was finishing is settled here (gate fix
	// round 5): the new owner has not re-stamped it, and
	// a later failure of that attempt stamps afresh. The
	// recovery emission reports the outcome only after
	// the starter has acted: relaunched when the starter
	// accepted the launch, exhausted_by_starter when the
	// starter closed the run itself (the bookkeeping and
	// clear-exclusion closes), and nothing at all when
	// the starter's stamp was refused, because the run
	// belongs to its new owner and that owner's own
	// processing names what happens next.
	mark := retryWaitMark{begun: begun, recorded: recorded}
	reportOutcome := func(shape string, next int, outcome attemptStartOutcome) {
		switch outcome {
		case startLaunched:
			e.log.Info("runs", "retry_pending_recovered", "boot recovery relaunched a pending retry a restart interrupted: the probe gate ran again and the starter accepted the launch", "owner", owner, "run_id", runID, "attempt", recorded, "begun_attempt", begun, "next_attempt", next, "shape", shape, "outcome", "relaunched")
		case startSettled:
			e.log.Info("runs", "retry_pending_recovered", "boot recovery's retry closed inside the starter: no re-judging could repair the run, so the starter exhausted it with its failure email and no separate launch follows", "owner", owner, "run_id", runID, "attempt", recorded, "begun_attempt", begun, "next_attempt", next, "shape", shape, "outcome", "exhausted_by_starter")
		case startBeginRefused:
			// The starter's stamp was refused after the
			// revalidation passed: a newer attempt owns
			// the run. The stamp this recovery was
			// finishing clears (the takeover's own clear
			// makes this a no-op in the common order),
			// and no recovery outcome fires.
			e.setRunRetryPending(owner, runID, false)
		}
	}
	if begun == recorded+1 {
		// Begun shape: execute the attempt already
		// stamped on the record. The interrupted
		// attempt's recorded stage routes the relaunch
		// (resume versus from-start), exactly as it
		// routed in the tail that was cut.
		e.waitForJudgeBeforeRetry(owner, run, launch, begun)
		fresh, cause := e.revalidateRetryAfterWait(owner, runID, mark)
		if cause != "" {
			if cause == "attempt_moved" {
				e.setRunRetryPending(owner, runID, false)
			}
			return
		}
		reportOutcome("begun", begun, e.startBegunAttempt(owner, fresh, launch, begun, stage))
		return
	}
	// Parked shape: the probe gate runs again for the
	// recorded attempt, then the next attempt launches
	// through the ordinary starter, which stamps it.
	e.waitForJudgeBeforeRetry(owner, run, launch, begun+1)
	fresh, cause := e.revalidateRetryAfterWait(owner, runID, mark)
	if cause != "" {
		if cause == "attempt_moved" {
			e.setRunRetryPending(owner, runID, false)
		}
		return
	}
	reportOutcome("parked", begun+1, e.startNextAttempt(owner, fresh, launch, begun+1, stage))
}
