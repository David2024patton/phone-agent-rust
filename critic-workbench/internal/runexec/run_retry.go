package runexec

// Run level retry (release 1.10.0, David's order 2026-11-18):
// a failed run retries automatically from the start of the
// pipeline, up to the configured attempt budget
// (CRITIC_RUN_MAX_ATTEMPTS, default 3), and only the last
// failure emails the owner, with the debugging payload
// instead of a one line note.
//
// Why from the start, and not through the finish panel
// resume (TODO T-H.17d): the resume is a manual door that
// reruns only the failed critics of a panel that finished
// incomplete. It refuses quota and token budget stops, it
// cannot help a run that died before the panel, a single
// critic run, or a text run whose caller no longer holds
// the text. A from start retry through executeRunCritics,
// the same door creation launches, covers every stage and
// every mode with one mechanism. The cost is re judging
// work an earlier attempt already did; the token budget
// stays honest because token logs accumulate across
// attempts, so a run that died on its per run cap fails
// fast on the next attempt and the failure email says so.
//
// One exception (Critic 1 fix, 2026-12-04): a panel-stage
// failure with at least one finished critic retries as a
// resume attempt instead (startResumeAttempt below). The
// from-start clear deleted every seated critic's stored
// findings, including critics whose passes had completed
// and checkpointed, so the retry destroyed finished work
// and re-judged it from zero. The resume attempt re-judges
// only the unfinished critics and never touches a finished
// critic's findings or state.
//
// The pieces:
//
//   - The launch registry remembers each run's exact
//     creation arguments (startRunInternalDiff is the one
//     funnel every creation path uses, so one hook covers
//     them all). A failed attempt relaunches with those
//     arguments while the process lives, which is what
//     makes a text run retryable: its pasted text is
//     deliberately never stored on the run record, but the
//     registry holds the launch, not the record.
//   - A run whose registry entry is gone (the server
//     restarted; the boot watchdog reaped it) relaunches
//     from its record when the record carries what the
//     pipeline needs: url and repo runs store their source,
//     and companion, diff shape, profile inputs and seated
//     critics all ride the record. The user id resolves
//     from the owner, exactly as FinishRunPanel resolves
//     it. This is what makes a deploy survivable: the reap
//     consumes one attempt and the retry starts when the
//     server is back.
//   - A text run reaped at boot has no retained material,
//     so no relaunch is possible. Its failure goes straight
//     to the exhaustion email with that reason in the
//     payload: holding the email for attempts that can
//     never start would be a silent death, the one outcome
//     this module exists to prevent.
//   - The staged upload gate runs (gate_runner.go) share
//     failRun but are created directly on the store, never
//     through the creation funnel, and carry no record
//     source: they resolve no launch and take the
//     exhaustion path on their first failure, one email,
//     as before, now with the payload.
//
// Email gating: failRun records the failure and calls
// handleFailedAttempt; the results email door
// (emailRunResult) is reached only from the done tail, on
// whichever attempt succeeds, and the failure email below
// sends only at exhaustion. Both stamp ResultEmailedAt, so
// a run earns exactly one terminal email of exactly one
// kind.
//
// Diagnostics: every decision emits on the runs diag
// channel (attempt_failed, retry_started, retry_impossible,
// attempts_exhausted, failure_email_sent with the payload
// size). Per run diag lines are not retrievable from the
// app (diag ring events carry no structured fields), so the
// failure email's payload is the record itself: every
// attempt's stage, plain reason, raw error chain and its
// concrete types, judge route and model, start and end
// times, token spend, and the stage board.

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/store"
)

// runFailureLockEntry is one run's failure lock and the
// count of processors holding it or waiting on it. The
// entry lives in the registry only while the count is
// positive.
type runFailureLockEntry struct {
	mu   sync.Mutex
	refs int
}

// runFailureLocks is the per-run failure lock registry:
// a guard mutex over a map of run id to lock entry. The
// lifecycle is refcounted, following the local panel
// slot registry's discipline (local_panel_slot.go):
// entries are process state that exist only while the
// work they describe is in flight, so the map stays
// bounded by the runs being processed and needs no
// sweeper.
type runFailureLocks struct {
	guard   sync.Mutex
	entries map[string]*runFailureLockEntry
}

// lockRunFailure takes the run's failure stripe and
// returns its unlock (gate fix round 7, 2026-12-05):
// failRunForAttempt and landPartialPanel hold it across
// their whole check-and-record, so the already-handled
// claim is atomic against a second processor of the same
// attempt. The refusal behavior inside is unchanged: the
// second processor still refuses by name through
// failureAttemptHandled, it just can no longer slip
// between the first processor's check and its record
// write.
//
// The lock is the run's OWN (gate fix round 6,
// 2026-12-05): the registry hands out one mutex per run,
// so two processors of different runs never serialize.
// The shape used to be a fixed bank of 64 mutexes chosen
// by hashing the run id, which coupled any two runs
// whose ids collided (one chance in 64 per pair): a
// harmless brief serialization while only background
// failure processors took it, but caller-visible once
// the finish door took the same lock (gate fix round
// 5), when one run's finish call could wait out an
// unrelated run's whole probe park. The returned unlock
// is idempotent (a second call is a no-op), so an
// explicit unlock and a deferred one can never
// double-release the entry.
func (e *Engine) lockRunFailure(runID string) func() {
	e.failureLocks.guard.Lock()
	if e.failureLocks.entries == nil {
		e.failureLocks.entries = map[string]*runFailureLockEntry{}
	}
	entry, ok := e.failureLocks.entries[runID]
	if !ok {
		entry = &runFailureLockEntry{}
		e.failureLocks.entries[runID] = entry
	}
	entry.refs++
	e.failureLocks.guard.Unlock()
	entry.mu.Lock()
	var once sync.Once
	return func() {
		once.Do(func() {
			// The entry unlocks BEFORE the refcount
			// drops: the delete at zero must imply the
			// critical section has already ended, so a
			// fresh entry created for the same run after
			// the delete can never overlap the section
			// this unlock closes.
			entry.mu.Unlock()
			e.failureLocks.guard.Lock()
			entry.refs--
			if entry.refs == 0 {
				delete(e.failureLocks.entries, runID)
			}
			e.failureLocks.guard.Unlock()
		})
	}
}

// runLaunch is one run's exact creation arguments: what
// executeRunCritics was launched with, kept so a failed
// attempt can be relaunched identically.
type runLaunch struct {
	sourceType string
	source     string
	userID     string
	critics    []int
}

// rememberLaunch records a run's launch arguments at
// creation. Called from startRunInternalDiff, the one
// funnel every creation path uses.
func (e *Engine) rememberLaunch(runID string, l runLaunch) {
	e.launchMu.Lock()
	defer e.launchMu.Unlock()
	if e.launches == nil {
		e.launches = map[string]runLaunch{}
	}
	if l.critics != nil {
		l.critics = append([]int(nil), l.critics...)
	}
	e.launches[runID] = l
}

// forgetLaunch drops a run's launch arguments when the run
// reaches a terminal state for good (done, or failed at
// exhaustion): no retry can follow, and the registry must
// not grow with finished runs.
func (e *Engine) forgetLaunch(runID string) {
	e.launchMu.Lock()
	defer e.launchMu.Unlock()
	delete(e.launches, runID)
}

// maxRunAttempts is the run's attempt budget: the config
// value when it is inside the validated range, else the
// default 3 (a hand built config in a test may carry the
// zero value; the budget must never read as zero attempts).
func (e *Engine) maxRunAttempts() int {
	if e.cfg.RunMaxAttempts >= 1 && e.cfg.RunMaxAttempts <= 5 {
		return e.cfg.RunMaxAttempts
	}
	return 3
}

// launchFor resolves how a failed run can be relaunched:
// the registry first (exact, and the only source for a text
// run's material), then the run record for url and repo
// runs. ok is false when no relaunch is possible.
func (e *Engine) launchFor(owner string, run store.Run) (runLaunch, bool) {
	e.launchMu.Lock()
	l, ok := e.launches[run.ID]
	e.launchMu.Unlock()
	if ok {
		return l, true
	}
	if (run.SourceType != "url" && run.SourceType != "repo") || run.Source == "" {
		return runLaunch{}, false
	}
	userID := ""
	if e.h().Auth() != nil {
		if u, uerr := e.h().Auth().UserByOwner(auth.Owner(owner)); uerr == nil {
			userID = u.ID
		}
	}
	var critics []int
	if len(run.Critics) > 0 && len(run.Critics) < run.PanelSeats() {
		// A restricted run (a single critic mode run, or an
		// MCP critic restriction) relaunches with exactly
		// its seated critics. A full panel relaunches with
		// the nil restriction, as at creation.
		critics = make([]int, 0, len(run.Critics))
		for _, c := range run.Critics {
			critics = append(critics, c.ID)
		}
	}
	return runLaunch{sourceType: run.SourceType, source: run.Source, userID: userID, critics: critics}, true
}

// errorChainTypes names the concrete types along an error's
// unwrap chain, outermost first: the typed shape of the
// failure, kept beside the message text because several
// pipeline errors share generic wording.
func errorChainTypes(err error) string {
	if err == nil {
		return ""
	}
	var types []string
	for e := err; e != nil; e = errors.Unwrap(e) {
		types = append(types, fmt.Sprintf("%T", e))
		if len(types) >= 8 {
			break
		}
	}
	return strings.Join(types, ", ")
}

func errText(err error) string {
	if err == nil {
		return ""
	}
	return err.Error()
}

// attemptStartOutcome is what an attempt starter did with
// the attempt it was handed (gate fix round 4, 2026-12-05).
// The retry tails act on it: a launched attempt is the
// owed retry discharged; a settled one closed the run
// itself (the starter's exhaustion branches send the
// failure email); a refused stamp means a newer attempt
// already owns the run, so the tail that stamped and
// parked clears the stamp it set and stands down.
type attemptStartOutcome int

const (
	// startLaunched: an execution launched (or the launch
	// seam recorded one).
	startLaunched attemptStartOutcome = iota
	// startSettled: no execution launched, but the starter
	// closed the attempt question itself: the panel
	// bookkeeping close and the clear-exclusion close,
	// which exhaust the run with its failure email.
	startSettled
	// startBeginRefused: the attempt stamp was refused
	// because the record's attempt has moved past the
	// number this starter was handed (or, on the begun
	// path, the start-time restamp found the record's
	// attempt elsewhere): another door owns the run now.
	startBeginRefused
	// startNotResume: the resume starter only: no finished
	// critic exists to preserve, so the caller falls back
	// to the from-start starter. Not a tail outcome.
	startNotResume
)

// retryWaitMark is the identity of the owed retry a tail
// validated before its probe wait (gate fix round 4,
// 2026-12-05): the record's begun attempt number and its
// last recorded attempt number at the pre-wait read. The
// post-wait revalidation compares a fresh read against
// it; any drift means the run changed under the wait.
type retryWaitMark struct {
	begun    int
	recorded int
}

// lastRecordedAttempt is the run's last recorded attempt
// number: the history tail's number, or 0 when no attempt
// has been recorded.
func lastRecordedAttempt(run store.Run) int {
	if n := len(run.AttemptHistory); n > 0 {
		return run.AttemptHistory[n-1].Number
	}
	return 0
}

// revalidateRetryAfterWait re-reads a run after a probe
// wait and reports whether the owed retry the tail
// validated before the wait is still exactly the retry
// owed (gate fix round 4, 2026-12-05). Both tails
// validated once from a pre-wait snapshot and then parked
// for up to the wait budget, and at round 4 the
// finish-panel door took no failure stripe, so during
// the park it could stamp the next attempt, clear the
// stamp, and launch its own execution; acting on the
// stale snapshot after the wait launched duplicate
// attempts against the door's live execution, and on the
// bookkeeping shape it exhausted (and emailed) a run the
// door had taken over. Since gate fix round 5 the door
// holds the stripe across its whole takeover, so a
// takeover can no longer land during a stripe-held park
// at all; the revalidation remains as the tails' own
// proof that the record they launch from is the record
// they validated, and as the guard against any mover
// that does not hold the stripe. It requires the stamp
// still standing, the status still failed, the begun
// attempt unchanged, and the recorded attempt unchanged;
// any drift stands the tail down in silence (no launch,
// no clear of anyone else's state, no email), named on
// the diag channel, and the drift's cause is returned so
// the caller can settle the stamp it set when the
// attempt moved (gate fix round 5).
func (e *Engine) revalidateRetryAfterWait(owner, runID string, mark retryWaitMark) (store.Run, string) {
	fresh, err := e.runs.GetRun(owner, runID)
	cause := ""
	switch {
	case err != nil:
		cause = "run_unreadable"
	case fresh.AttemptNumber() != mark.begun:
		cause = "attempt_moved"
	case lastRecordedAttempt(fresh) != mark.recorded:
		cause = "history_changed"
	case !fresh.RetryPending:
		cause = "stamp_cleared"
	case fresh.Status != store.StatusFailed:
		cause = "status_changed"
	}
	if cause == "" {
		return fresh, ""
	}
	e.log.Refuse("runs", "retry_wait_superseded", "the retry this tail owed was superseded while it waited for the judge: the run changed under the wait, so the tail stands down and launches, clears, and sends nothing", "owner", owner, "run_id", runID, "cause", cause, "attempt", mark.begun, "recorded", mark.recorded)
	return store.Run{}, cause
}

// handleFailedAttempt is failRun's tail (release 1.10.0):
// the failure is already recorded on the run (plain reason,
// failed state, diag refusal). This records the attempt in
// the run's history, then either relaunches the run for its
// next attempt or, at exhaustion, sends the one failure
// email with the debugging payload.
// attemptRecordFor builds the history record for one
// attempt that ended a run (failed, or landed partial)
// from the run record: the attempt number it ran under,
// its stage, plain reason, raw error chain and its concrete
// types, judge route and model, start and end times, and
// the token spend attributable to this attempt (the run's
// totals minus what earlier recorded attempts already
// claimed). handleFailedAttempt and landPartialPanel both
// write through it, so every execution that ends a run
// lands in the history in the same shape (gate fix round
// 3, 2026-12-04).
func (e *Engine) attemptRecordFor(run store.Run, stage string, err error, reason string, ended time.Time) store.AttemptRecord {
	started := run.CreatedAt
	if run.AttemptStartedAt.After(started) {
		started = run.AttemptStartedAt
	}
	inTok, outTok := e.runs.TokenTotals(run.Owner, run.ID)
	prevIn, prevOut := 0, 0
	for _, h := range run.AttemptHistory {
		prevIn += h.InputTokens
		prevOut += h.OutputTokens
	}
	attIn, attOut := inTok-prevIn, outTok-prevOut
	if attIn < 0 {
		attIn = 0
	}
	if attOut < 0 {
		attOut = 0
	}
	attemptModel := run.Model
	if run.JudgeRoute == string(judgeroute.Local) && (attemptModel == "" || attemptModel == e.cfg.MiMoModel) && e.cfg.LocalModel != "" {
		attemptModel = e.cfg.LocalModel
	}
	return store.AttemptRecord{
		Number: run.AttemptNumber(), Stage: stage, Reason: reason,
		Error: errText(err), ErrorTypes: errorChainTypes(err),
		JudgeRoute: run.JudgeRoute, Model: attemptModel,
		StartedAt: started, EndedAt: ended,
		InputTokens: attIn, OutputTokens: attOut,
	}
}

// failureAttemptHandled reports whether a failure claimed
// by the given attempt was already handled (gate fix round
// 6, 2026-12-05): the record's current attempt has moved
// past the claimed one (a retry already launched), or the
// history already carries the claimed attempt's record (an
// earlier processor recorded it, including the exhaustion
// case where no new attempt was ever stamped). Either way
// a second processing would double-record the failure, and
// the refusal is named on the diag channel with the cause.
// failRunForAttempt checks it on its own read and
// handleFailedAttempt checks it again on the fresher read
// it records from. Since gate fix round 7 (2026-12-05)
// the whole processing runs under the run's failure
// stripe (lockRunFailure above), so the two checks and
// the record write are atomic against a second processor;
// the second check stays as the in-lock revalidation.
func (e *Engine) failureAttemptHandled(owner string, run store.Run, attempt int) bool {
	cause := ""
	if run.AttemptNumber() != attempt {
		cause = "attempt_moved"
	} else {
		for _, h := range run.AttemptHistory {
			if h.Number == attempt {
				cause = "already_recorded"
				break
			}
		}
	}
	if cause == "" {
		return false
	}
	e.log.Refuse("runs", "failure_attempt_already_handled", "a failure arrived for an attempt whose failure was already processed; the duplicate processing is refused and the record is left untouched", "owner", owner, "run_id", run.ID, "attempt", attempt, "current_attempt", run.AttemptNumber(), "cause", cause)
	return true
}

// handleFailedAttempt records one failed attempt in the
// run's history and routes the retry: a fresh attempt
// while attempts remain and launch material exists, the
// exhaustion path (and its one failure email) otherwise.
// The attempt parameter is the failing attempt's claimed
// identity from failRunForAttempt (0 when the caller
// claimed none); a claimed attempt that was already
// handled is refused before anything is recorded.
func (e *Engine) handleFailedAttempt(owner, runID, stage string, err error, reason string, attempt int) {
	now := time.Now().UTC()
	run, gerr := e.runs.GetRun(owner, runID)
	if gerr != nil {
		e.log.Refuse("runs", "attempt_record_failed", "failed attempt could not be recorded: the run could not be read back", "owner", owner, "run_id", runID, "error", gerr.Error())
		return
	}
	if attempt > 0 && e.failureAttemptHandled(owner, run, attempt) {
		return
	}
	attemptNo := run.AttemptNumber()
	rec := e.attemptRecordFor(run, stage, err, reason, now)
	if updated, rerr := e.runs.RecordRunAttempt(owner, runID, rec); rerr != nil {
		e.log.Refuse("runs", "attempt_record_failed", "failed attempt was not recorded in the run history", "owner", owner, "run_id", runID, "attempt", attemptNo, "error", rerr.Error())
	} else {
		// The post-record record is the tail's pre-wait
		// snapshot (gate fix round 4, 2026-12-05): the
		// revalidation after the probe wait compares
		// against exactly this state, history included.
		run = updated
	}
	e.log.Refuse("runs", "attempt_failed", "run attempt failed", "owner", owner, "run_id", runID, "attempt", attemptNo, "stage", stage, "reason", reason, "error", errText(err))

	max := e.maxRunAttempts()
	if attemptNo < max {
		if launch, ok := e.launchFor(owner, run); ok {
			// The owed retry is stamped on the record
			// BEFORE the probe wait begins (gate fix
			// round 2, 2026-12-05): the wait below can
			// park for the full configured budget in
			// exactly the judge-down conditions where an
			// operator restart is most likely, and before
			// the stamp existed a restart there abandoned
			// the retry entirely (the run sat failed with
			// attempts remaining, no relaunch, no failure
			// email). The stamp clears when the retry
			// launches or exhaustion completes; the boot
			// recovery reads whatever a restart leaves
			// standing.
			e.setRunRetryPending(owner, runID, true)
			mark := retryWaitMark{begun: run.AttemptNumber(), recorded: lastRecordedAttempt(run)}
			// The retry gate (reliability fix, 2026-12-05;
			// run_retry_probe.go): probe the judge the
			// relaunch would dispatch on and wait out a
			// down judge on the configured backoff before
			// the attempt is spent. The gate returns when
			// the judge answers, the route cannot be
			// probed, or the wait budget is spent; the
			// launch below is unchanged in every case.
			e.waitForJudgeBeforeRetry(owner, run, launch, attemptNo+1)
			// The wait can park for the full budget.
			// Revalidate before anything launches or
			// closes (gate fix round 4, 2026-12-05): the
			// finish door holds the failure stripe since
			// gate fix round 5, so it can no longer take
			// the run over while this tail waits, but any
			// mover outside the stripe discipline still
			// can, and a superseded tail stands down in
			// silence. When the drift is the attempt
			// moving, the stamp this tail set is settled
			// here (gate fix round 5): the attempt's new
			// owner has not re-stamped it (its own tail
			// has not run), and a failure of that attempt
			// stamps afresh when it is owed, so clearing
			// cannot erase a live owed retry.
			fresh, cause := e.revalidateRetryAfterWait(owner, runID, mark)
			if cause != "" {
				if cause == "attempt_moved" {
					e.setRunRetryPending(owner, runID, false)
				}
				return
			}
			if outcome := e.startNextAttempt(owner, fresh, launch, attemptNo+1, stage); outcome == startBeginRefused {
				// The starter's stamp was refused: a
				// newer attempt was stamped between the
				// revalidation and the starter. The owed
				// retry this tail stamped for was
				// superseded, so the stamp it set clears
				// here rather than standing for a boot
				// recovery to find (gate fix round 4,
				// 2026-12-05).
				e.setRunRetryPending(owner, runID, false)
			}
			return
		}
		e.log.Refuse("runs", "retry_impossible", "run attempt failed and no automatic retry is possible: no launch material is available to relaunch from", "owner", owner, "run_id", runID, "attempt", attemptNo, "source_type", run.SourceType)
		e.exhaustRun(owner, runID, retryImpossibleNote(run))
		return
	}
	e.log.Refuse("runs", "attempts_exhausted", "run used its last attempt; the failure email goes out with the debug payload", "owner", owner, "run_id", runID, "attempts", attemptNo, "max_attempts", max)
	e.exhaustRun(owner, runID, "")
}

// retryImpossibleNote is the payload note for a failure
// that could not be retried at all: why, in plain words the
// owner can act on.
func retryImpossibleNote(run store.Run) string {
	if run.SourceType == "text" {
		return "No automatic retry was possible: this run's material was pasted text, which the workbench does not retain across a server restart, and the server restarted before the run could be retried. The remaining attempts were not started. Submit the text again to have it judged."
	}
	return "No automatic retry was possible: the run's launch material was not available to relaunch from. The remaining attempts were not started. Submit the run again to have it judged."
}

// stampAttemptShape records the shape of the attempt just
// stamped (gate fix round 3, 2026-12-04): resume or
// from-start, on the run record, so the retry router can
// keep a resume's shape across a failure that records a
// non-panel stage. A failed stamp is refused on the diag
// channel and the launch proceeds: the router then reads
// the previous attempt's recorded shape, which is the only
// fallback available, and the refusal names the gap.
func (e *Engine) stampAttemptShape(owner, runID string, resume bool) {
	if _, serr := e.runs.SetRunAttemptShape(owner, runID, resume); serr != nil {
		e.log.Refuse("runs", "attempt_shape_stamp_failed", "the attempt's shape was not recorded; the retry router falls back to the previously recorded shape", "owner", owner, "run_id", runID, "resume", resume, "error", serr.Error())
	}
}

// setRunRetryPending stamps or clears the run's owed-retry
// marker (gate fix round 2, 2026-12-05): stamped by the
// failure tail before the probe wait begins, cleared by
// both launch funnels when the retry launches, by the
// finish-panel door unconditionally once its own attempt
// stamp lands (its takeover supersedes the owed retry
// whenever the stamp was written; gate fix rounds 3 and
// 4, 2026-12-05), by a tail whose starter was refused
// after it stamped and parked, by a tail or the boot
// recovery standing down on an attempt_moved
// revalidation (the stamp it was finishing is settled,
// gate fix round 5), by the partial landing (a standing
// stamp there is by definition not an owed auto-retry,
// gate fix round 5), and by exhaustRun when exhaustion
// completes, so the stamp stands exactly while a retry
// is owed and unlaunched.
// The boot recovery (run_retry_recovery.go) finishes the
// processing for any run a restart leaves stamped. A
// failed write is refused on the diag channel: without
// the stamp a restart loses the retry silently again,
// which is the failure the marker exists to prevent, so
// the gap is named rather than swallowed.
func (e *Engine) setRunRetryPending(owner, runID string, pending bool) {
	write := e.runs.SetRunRetryPending
	if e.writeRunRetryPending != nil {
		write = e.writeRunRetryPending
	}
	if _, serr := write(owner, runID, pending); serr != nil {
		e.log.Refuse("runs", "retry_pending_stamp_failed", "the run's owed-retry marker was not written; a restart before the retry launches would lose it without a trace", "owner", owner, "run_id", runID, "pending", pending, "error", serr.Error())
	}
}

// clearAttemptFindings clears one critic's stored findings
// ahead of a retry attempt, through the clearCriticFindings
// seam (nil in production, where the store call runs
// directly). Both attempt starters route their clears
// through here so the exclusion rule below has exactly one
// shape.
func (e *Engine) clearAttemptFindings(owner, runID string, critic int) error {
	if e.clearCriticFindings != nil {
		return e.clearCriticFindings(owner, runID, critic)
	}
	_, err := e.runs.DeleteRunFindingsForCritic(owner, runID, critic)
	return err
}

// clearExclusionNote is the exhaustion explanation for an
// attempt that could not launch because every critic it
// needed to judge still held an unclearable stored pass
// (gate fix round 3, 2026-12-04).
func clearExclusionNote() string {
	return "The run could not be retried: the stored findings of the critics that still needed judging could not be cleared, and judging them again without clearing would record their findings twice. The findings already on the run are saved. Submit the run again to have it judged cleanly."
}

// startNextAttempt prepares the run record for the next
// attempt and launches it. Two shapes:
//
//   - A panel-stage failure with at least one finished
//     critic retries as a RESUME attempt (Critic 1 fix,
//     2026-12-04): the finished critics' checkpointed
//     findings and done states are never touched, and only
//     the unfinished critics are re-judged, through the
//     same resume execution the finish-panel door uses.
//     The old from-start retry deleted every seated critic's
//     findings before relaunching, so a retry could wipe
//     work the panel had already completed and stored.
//     The failed attempt's recorded SHAPE routes here too
//     (gate fix round 3, 2026-12-04): an attempt launched
//     as a resume that fails before any judging (its
//     refetch dies, recording the fetch stage) keeps the
//     resume shape for the next attempt, because the
//     finished critics it exists to preserve are still
//     finished on the record. Routing on the stage alone
//     converted that retry to from-start and deleted them.
//   - Every other failure retries from the start: EVERY
//     seated critic is re-judged, so every seated critic's
//     findings are cleared and every state reset first.
//     Preservation belongs to the resume path alone (gate
//     fix round, 2026-12-04): an earlier shape of this fix
//     kept a done critic's findings and state on the
//     from-start path too, which was only safe when the
//     relaunch excluded done critics. The watchdog reap
//     (stage "reaped") and the panic path (stage "panic")
//     reach this branch and relaunch the full set, so the
//     preserved pass was stored a second time by the fresh
//     attempt and the run double-counted a finished critic.
func (e *Engine) startNextAttempt(owner string, run store.Run, launch runLaunch, next int, stage string) attemptStartOutcome {
	return e.startAttempt(owner, run, launch, next, stage, false)
}

// startBegunAttempt launches an attempt whose number is
// ALREADY stamped on the record (gate fix round 3,
// 2026-12-05): a restart cut the launch sequence after
// BeginRunAttempt stamped the attempt but before the
// launch funnel ran, so the attempt exists on the record
// and never executed. The boot recovery routes that shape
// here: the preparation below re-derives from the record
// exactly as a fresh start would (the clears and resets
// are idempotent against whatever prefix of them the
// interrupted starter completed), but the number stamp
// itself is not repeated: BeginRunAttempt is monotonic
// and would refuse the same number, and stamping the NEXT
// number would burn the begun attempt without it ever
// running. The attempt's START TIME is restamped at the
// real launch instead (gate fix round 4, 2026-12-05):
// the stamp the crashed process left would age this
// execution from a dead instant in the watchdog's sweep.
func (e *Engine) startBegunAttempt(owner string, run store.Run, launch runLaunch, next int, stage string) attemptStartOutcome {
	return e.startAttempt(owner, run, launch, next, stage, true)
}

// startAttempt is startNextAttempt's body, with the
// alreadyStamped switch startBegunAttempt sets: the stamp
// step (and the resume starter's own stamp) is skipped
// when the record already carries the attempt's number.
// The outcome reports what the starter did (gate fix
// round 4, 2026-12-05): launched, settled by one of its
// own exhaustion branches, or refused at the stamp.
func (e *Engine) startAttempt(owner string, run store.Run, launch runLaunch, next int, stage string, alreadyStamped bool) attemptStartOutcome {
	seated := seatedCriticIDs(run, launch)
	if (stage == "panel" || run.AttemptResume) && len(run.Critics) > 0 {
		if outcome := e.startResumeAttempt(owner, run, launch, seated, next, alreadyStamped); outcome != startNotResume {
			return outcome
		}
	}
	// The attempt is stamped FIRST (gate fix round 2,
	// 2026-12-04): both attempt starters used to clear
	// findings and reset states before BeginRunAttempt, so
	// a stamp failure left the run terminal with its
	// evidence already destroyed and nothing launched. A
	// failed stamp now leaves the record exactly as it was.
	if alreadyStamped {
		// The begun path's stamp step is the start-time
		// restamp (gate fix round 4, 2026-12-05): the
		// attempt's number already stands, but its start
		// stamp is the crashed process's, and the watchdog
		// would age this execution from that dead instant.
		// The restamp moves the stamp to the real launch.
		// A refusal means the record's attempt has moved
		// on: it is the begun path's begin refusal, and
		// nothing has been cleared yet.
		if rerr := e.restampAttemptStart(owner, run.ID, next); rerr != nil {
			e.log.Refuse("runs", "retry_begin_failed", "the begun attempt's start time was not restamped; a newer attempt owns the run, so the begun launch does not start and nothing was cleared", "owner", owner, "run_id", run.ID, "attempt", next, "error", rerr.Error())
			return startBeginRefused
		}
	} else if _, berr := e.beginAttempt(owner, run.ID, next, time.Now().UTC()); berr != nil {
		e.log.Refuse("runs", "retry_begin_failed", "the fresh attempt was not stamped; the retry does not start and nothing was cleared", "owner", owner, "run_id", run.ID, "attempt", next, "error", berr.Error())
		return startBeginRefused
	}
	e.stampAttemptShape(owner, run.ID, false)
	// A critic whose clear failed is EXCLUDED from this
	// attempt (gate fix round 3, 2026-12-04): the starters
	// used to log retry_findings_clear_failed and launch
	// anyway, so the rerun stored its fresh pass beside the
	// uncleared old one, the double pass the clear exists
	// to prevent. The excluded critic is not re-judged and
	// its state is not reset below: its stored pass and its
	// recorded state stand, and a later door (finish-panel,
	// or the next retry once the clear works again) can
	// judge it then. When every seated critic is excluded
	// there is nothing lawful to launch, so the run closes
	// with the exhaustion email naming the cause.
	// The counted set a standing partial verify note
	// describes (gate fix round 9, 2026-12-05): snapshot
	// each seated critic's deletable findings (the store
	// clear's own rule: judged findings; engine findings
	// are spared by the clear and are not counted here)
	// before the clears run, so a partial clear's
	// restatement below counts exactly what the clears
	// removed, the same snapshot the resume starter
	// takes for its own restatement. The subset beside
	// it is the high and critical slice of the same set,
	// the subset a standing adversarial partial note
	// describes (gate fix round 13, 2026-12-05), for its
	// own restatement.
	deletable := map[int]int{}
	deletableSubset := map[int]int{}
	for _, f := range e.runs.ListFindings(owner, run.ID) {
		if f.EngineRuleID == "" {
			deletable[f.Critic]++
			if f.Severity == "high" || f.Severity == "critical" {
				deletableSubset[f.Critic]++
			}
		}
	}
	excluded := map[int]bool{}
	for _, id := range seated {
		if derr := e.clearAttemptFindings(owner, run.ID, id); derr != nil {
			e.log.Refuse("runs", "retry_findings_clear_failed", "previous attempt findings were not cleared before the retry; the critic is excluded from this attempt so its stored pass is never doubled", "owner", owner, "run_id", run.ID, "critic", id, "error", derr.Error())
			excluded[id] = true
		}
	}
	kept := make([]int, 0, len(seated))
	for _, id := range seated {
		if !excluded[id] {
			kept = append(kept, id)
		}
	}
	if len(kept) == 0 {
		e.log.Refuse("runs", "retry_clear_excluded_all", "no critic could be cleared for the retry, so no attempt launches: judging any of them would double its stored pass", "owner", owner, "run_id", run.ID, "attempt", next)
		e.exhaustRun(owner, run.ID, clearExclusionNote())
		return startSettled
	}
	// The stored coverage receipts clear with the findings
	// (gate fix round 2, 2026-12-04): a from-start attempt
	// re-judges every seated critic, so the old receipts
	// would attest judgments whose findings were just
	// cleared, and the fresh execution replaces the stored
	// set with its own receipts (see the coverage block in
	// executeRunCriticsOpts, which merges only on resume).
	if cerr := e.setRunCoverage(owner, run.ID, nil); cerr != nil {
		e.log.Refuse("runs", "retry_coverage_clear_failed", "stored coverage receipts were not cleared before the from-start retry", "owner", owner, "run_id", run.ID, "error", cerr.Error())
	}
	if len(excluded) == 0 {
		// The verify note retires with the FULL clear
		// (gate fix round 6, 2026-12-05; the premise
		// stated exactly in gate fix round 7): a standing
		// note describes the finding set the clear
		// addresses, a partial note by its counts most of
		// all (the verify pass counts every stored
		// finding, engine findings included), and the
		// clear used to leave it standing over the fresh
		// attempt, where a later stand-down would
		// preserve the stale counts as if they described
		// this attempt and a fail-before-verify would
		// leave them standing over the survivors. The
		// full clear is the honest retirement point, and
		// its premise is exact: the clear is full over
		// the seated critics' JUDGED findings, the
		// counted panel set, and that set is destroyed.
		// Engine findings (a non-empty EngineRuleID,
		// stored under critic 1) are spared by the store
		// clear by design and ride into the fresh
		// attempt, whose precheck dedupes against them
		// and whose verify pass lists the full standing
		// set, engine findings included, so they are
		// re-verified rather than orphaned. The
		// retirement removes the note rather than
		// restating it, so no counted claim survives over
		// any set; its honesty does not rest on the
		// finding set being empty. The fresh attempt
		// re-judges everything, and its verify writes the
		// evidence entry fresh under the noteless
		// discipline. A partial clear (any critic
		// excluded) does NOT retire it: the excluded
		// critics' findings stand, and the note still
		// speaks for them. But the KEPT critics' counted
		// findings were destroyed by the same clear, so
		// the note's counts no longer describe the
		// standing set: the partial branch below restates
		// a standing partial note count-free instead, the
		// same restatement the resume paths apply where
		// their clears remove counted findings (gate fix
		// round 8, 2026-12-05, for the resume paths; gate
		// fix round 9, 2026-12-05, for this starter;
		// noteVerifyPartialAfterSubsetClear). The resume
		// starter never retires the note either, for the
		// same reason. The begun from-start path shares
		// this body, so this one placement covers both
		// from-start shapes.
		e.clearVerifyThrashNote(owner, run.ID)
	} else {
		// A partial clear that removed counted findings
		// restates a standing PARTIAL note count-free
		// (gate fix round 9, 2026-12-05): the kept
		// critics' counted findings are gone, so the
		// note's numbers describe a set that no longer
		// stands, and a non-rewriting verify outcome on
		// the fresh attempt (an unavailable pass, a
		// stand-down) would carry the stale counts to
		// the terminal record. The excluded critics'
		// portion stands, so the note is restated, not
		// retired; a partial clear whose kept critics
		// held no counted findings removes nothing and
		// the note's counts still describe the standing
		// set exactly (the helper no-ops at zero).
		removed := 0
		for _, id := range kept {
			removed += deletable[id]
		}
		e.noteVerifyPartialAfterSubsetClear(owner, run.ID, removed)
		// The same clear restates a standing adversarial
		// partial note when it removed findings inside
		// that note's subset (gate fix round 13,
		// 2026-12-05), through the sibling helper.
		removedSubset := 0
		for _, id := range kept {
			removedSubset += deletableSubset[id]
		}
		e.noteVerifyAdversarialPartialAfterSubsetClear(owner, run.ID, removedSubset)
	}
	waiting := make([]store.CriticState, 0, len(seated))
	var preserved []store.CriticState
	for _, id := range seated {
		if excluded[id] {
			// The excluded critic's recorded state
			// stands exactly as stored: it is not being
			// re-judged, so resetting it to waiting
			// would claim a judgment that never runs. A
			// critic seated only by the launch (no
			// recorded state) reads waiting, the state
			// it would have carried into the attempt.
			st := criticStateOf(run, id)
			if st == "" {
				st = store.CriticWaiting
			}
			entry := store.CriticState{ID: id, Status: st}
			waiting = append(waiting, entry)
			// The state also rides the launch itself
			// (gate fix round 4, 2026-12-05): the
			// launched execution's wholesale state
			// writes would erase it from the record
			// even though this reset preserved it, so
			// the execution carries it and merges it
			// into every such write (the preserved
			// field on runExecOpts).
			preserved = append(preserved, entry)
			continue
		}
		waiting = append(waiting, store.CriticState{ID: id, Status: store.CriticWaiting})
	}
	if _, uerr := e.runs.UpdateRunCritics(owner, run.ID, waiting, 0); uerr != nil {
		e.log.Refuse("runs", "retry_critics_reset_failed", "critic states were not reset before the retry", "owner", owner, "run_id", run.ID, "error", uerr.Error())
	}
	e.log.Info("runs", "retry_started", "a fresh attempt of the run starts automatically", "owner", owner, "run_id", run.ID, "attempt", next, "max_attempts", e.maxRunAttempts())
	launchNext := launch
	if len(excluded) > 0 {
		// The launch carries the kept set explicitly: the
		// creation restriction (possibly nil, the full
		// panel) would re-judge the excluded critics and
		// double their stored passes.
		launchNext.critics = kept
	}
	e.doLaunchAttempt(owner, run.ID, launchNext, next, preserved)
	return startLaunched
}

// panelBookkeepingNote is the exhaustion explanation for a
// panel-stage failure where every critic finished yet the
// run still failed (gate fix round, 2026-12-04): the note
// names the run's recorded failure cause, keyed on its
// FailureKind, never a default suspect. A token-cap stop
// landing after the last critic used to get a note blaming
// the coverage receipts, sending the owner hunting in the
// wrong place while the record itself said token budget;
// the cap shape now names the cap and its remedy, the same
// remedy the finish-panel door names. The coverage wording
// remains, for the runs whose record carries no kinder
// explanation.
func panelBookkeepingNote(run store.Run) string {
	switch run.FailureKind {
	case store.FailureKindTokenBudget:
		return "Every critic on this run finished, but the run crossed its per-run token limit (CRITIC_MAX_RUN_TOKENS) as the panel landed, so it cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Raise CRITIC_MAX_RUN_TOKENS and submit the run again to have it judged cleanly."
	case store.FailureKindQuota:
		return "Every critic on this run finished, but the judge route's credit ran out as the panel landed, so the run cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Submit the run again once the judge route has credit."
	case store.FailureKindTimeout:
		return "Every critic on this run finished, but the panel ran past its time budget as it landed, so the run cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Submit the run again to have it judged cleanly."
	case store.FailureKindLocalUnavailable:
		return "Every critic on this run finished, but the local judge stopped answering as the panel landed, so the run cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Check the local model service and submit the run again to have it judged cleanly."
	case store.FailureKindLocalThrash:
		return "Every critic on this run finished, but the local judge's generation speed fell below the safe floor as the panel landed (the graphics card is likely shared with another model), so the run cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Free the card and submit the run again to have it judged cleanly."
	}
	return "Every critic on this run finished, but the panel's own bookkeeping (its coverage receipts) failed, so the run cannot be completed by judging again: re-judging would throw away finished work. The finished critics' findings are saved on the run. Submit the run again to have it judged cleanly."
}

// criticStateOf returns the recorded state of one critic on
// a run, or the empty string when the critic has no state.
func criticStateOf(run store.Run, criticID int) string {
	for _, c := range run.Critics {
		if c.ID == criticID {
			return c.Status
		}
	}
	return ""
}

// startResumeAttempt launches the next attempt of a
// panel-stage failure as a resume: only the critics whose
// recorded state is not done are re-judged, through the
// resume execution (the finish-panel machinery), and the
// finished critics keep their findings and states exactly
// as stored. It reports startNotResume when there is
// nothing to preserve (no critic finished), so the caller
// falls back to the from-start attempt. When every critic
// finished yet the panel still failed, the failure sits
// in the panel's own bookkeeping (a coverage error with a
// full panel, or the token cap landing after the last
// critic): no re-judging can repair it without wiping
// finished work, so the run closes here with the
// exhaustion email saying so, and startSettled is
// reported because the attempt question is settled. A
// refused attempt stamp reports startBeginRefused (gate
// fix round 4, 2026-12-05): the run belongs to a newer
// attempt now, and the caller's tail stands down.
func (e *Engine) startResumeAttempt(owner string, run store.Run, launch runLaunch, seated []int, next int, alreadyStamped bool) attemptStartOutcome {
	done := 0
	var rerun []int
	for _, id := range seated {
		if criticStateOf(run, id) == store.CriticDone {
			done++
		} else {
			rerun = append(rerun, id)
		}
	}
	if done == 0 {
		return startNotResume
	}
	if len(rerun) == 0 {
		e.log.Refuse("runs", "retry_panel_bookkeeping", "every critic finished but the panel still failed; no retry can repair it without re-judging finished critics, so the run closes with the failure email naming the recorded cause", "owner", owner, "run_id", run.ID, "attempt", next, "failure_kind", run.FailureKind)
		e.exhaustRun(owner, run.ID, panelBookkeepingNote(run))
		return startSettled
	}
	// The attempt is stamped FIRST (gate fix round 2,
	// 2026-12-04): this starter used to delete the rerun
	// critics' findings and mark them running BEFORE
	// BeginRunAttempt, so a stamp error returned with the
	// run terminal, its critics reading running, its
	// findings gone, and the watchdog never reaping that
	// shape (it reaps only queued, ingesting, and running
	// runs). A failed stamp now leaves the record exactly
	// as it was. The alreadyStamped shape (gate fix round
	// 3, 2026-12-05) skips the stamp: the boot recovery is
	// executing an attempt a restart left begun, and its
	// number already stands on the record.
	if alreadyStamped {
		// The begun path's stamp step is the start-time
		// restamp (gate fix round 4, 2026-12-05), exactly
		// as in the from-start starter: the number stands,
		// the crashed process's start stamp moves to the
		// real launch, and a refusal is this starter's
		// begin refusal, before anything is cleared.
		if rerr := e.restampAttemptStart(owner, run.ID, next); rerr != nil {
			e.log.Refuse("runs", "retry_begin_failed", "the begun resume attempt's start time was not restamped; a newer attempt owns the run, so the begun launch does not start and nothing was cleared", "owner", owner, "run_id", run.ID, "attempt", next, "error", rerr.Error())
			return startBeginRefused
		}
	} else if _, berr := e.beginAttempt(owner, run.ID, next, time.Now().UTC()); berr != nil {
		e.log.Refuse("runs", "retry_begin_failed", "the resume attempt was not stamped; the retry does not start and nothing was cleared", "owner", owner, "run_id", run.ID, "attempt", next, "error", berr.Error())
		return startBeginRefused
	}
	e.stampAttemptShape(owner, run.ID, true)
	// The resume discipline for the critics about to be
	// re-judged: their stored fragments are cleared so the
	// record holds exactly one pass per critic, the same
	// clear FinishRunPanel applies. Finished critics are
	// never in this set. A critic whose clear fails is
	// excluded from the rerun (gate fix round 3,
	// 2026-12-04), the same rule the from-start starter
	// applies: judging it anyway would store its fresh pass
	// beside the uncleared old one. Its recorded state
	// stands below, unjudged this attempt. When exclusion
	// empties the rerun there is nothing lawful to launch,
	// so the run closes with the exhaustion email naming
	// the cause.
	// The counted set a standing partial verify note
	// describes (gate fix round 8, 2026-12-05): snapshot
	// each rerun critic's deletable findings (the store
	// clear's own rule: judged findings; engine findings
	// are spared by the clear and are not counted here)
	// before the clears run, so the restatement after the
	// exclusion resolution counts exactly what the clears
	// removed. The subset beside it is the high and
	// critical slice of the same set, the subset a
	// standing adversarial partial note describes (gate
	// fix round 13, 2026-12-05), for its own restatement.
	deletable := map[int]int{}
	deletableSubset := map[int]int{}
	for _, f := range e.runs.ListFindings(owner, run.ID) {
		if f.EngineRuleID == "" {
			deletable[f.Critic]++
			if f.Severity == "high" || f.Severity == "critical" {
				deletableSubset[f.Critic]++
			}
		}
	}
	excluded := map[int]bool{}
	for _, id := range rerun {
		if derr := e.clearAttemptFindings(owner, run.ID, id); derr != nil {
			e.log.Refuse("runs", "retry_findings_clear_failed", "unfinished critic findings were not cleared before the resume attempt; the critic is excluded from this attempt so its stored pass is never doubled", "owner", owner, "run_id", run.ID, "critic", id, "error", derr.Error())
			excluded[id] = true
		}
	}
	if len(excluded) > 0 {
		kept := make([]int, 0, len(rerun))
		for _, id := range rerun {
			if !excluded[id] {
				kept = append(kept, id)
			}
		}
		if len(kept) == 0 {
			e.log.Refuse("runs", "retry_clear_excluded_all", "no unfinished critic could be cleared for the resume attempt, so no attempt launches: judging any of them would double its stored pass", "owner", owner, "run_id", run.ID, "attempt", next)
			e.exhaustRun(owner, run.ID, clearExclusionNote())
			return startSettled
		}
		rerun = kept
	}
	// A clear that removed counted findings restates a
	// standing partial note count-free (gate fix round
	// 8): the note's numbers described the whole seated
	// set, and this resume destroyed part of it. The
	// same clear restates a standing adversarial partial
	// note when it removed findings inside that note's
	// subset (gate fix round 13, 2026-12-05), through
	// the sibling helper.
	removed := 0
	for _, id := range rerun {
		removed += deletable[id]
	}
	e.noteVerifyPartialAfterSubsetClear(owner, run.ID, removed)
	removedSubset := 0
	for _, id := range rerun {
		removedSubset += deletableSubset[id]
	}
	e.noteVerifyAdversarialPartialAfterSubsetClear(owner, run.ID, removedSubset)
	states := make([]store.CriticState, 0, len(run.Critics))
	for _, c := range run.Critics {
		if criticStateOf(run, c.ID) == store.CriticDone || excluded[c.ID] {
			states = append(states, c)
			continue
		}
		states = append(states, store.CriticState{ID: c.ID, Status: store.CriticRunning})
	}
	if _, uerr := e.runs.UpdateRunCritics(owner, run.ID, states, run.Progress); uerr != nil {
		e.log.Refuse("runs", "retry_critics_reset_failed", "critic states were not set before the resume attempt", "owner", owner, "run_id", run.ID, "error", uerr.Error())
	}
	e.log.Info("runs", "retry_started", "a resume attempt of the run starts automatically: only the unfinished critics are judged again", "owner", owner, "run_id", run.ID, "attempt", next, "max_attempts", e.maxRunAttempts(), "critics_rerun", len(rerun), "critics_kept", done)
	e.doLaunchResumeAttempt(owner, run, launch, rerun, next)
	return startLaunched
}

// doLaunchResumeAttempt starts the resume execution for a
// retry: the same launch FinishRunPanel performs, rerun
// critics only, with the pasted text for a text run carried
// from the launch registry (the record never holds it).
// The launchAttempt seam stands in during tests, exactly as
// for a fresh attempt.
func (e *Engine) doLaunchResumeAttempt(owner string, run store.Run, launch runLaunch, rerun []int, attempt int) {
	// The run leaves its failed status BEFORE the stamp
	// clears and the execution spawns (gate fix round 8,
	// 2026-12-05), the finish door's round 6 order carried
	// to both launch funnels: a resume execution never
	// writes the ingesting transition itself, so the
	// funnel performs it, at the run's standing progress
	// (a resume's panel is already part judged; the 10
	// percent a fresh ingest starts at is not its state).
	// A process death after this write leaves either the
	// stamp standing on a failed run (the begun shape the
	// boot recovery owns) or an orphaned ingesting run
	// (the boot reap's shape), never a failed run with
	// the stamp down and a begun attempt no boot path can
	// see, which is what the old clear-first order left.
	e.setRunState(owner, run.ID, store.StatusIngesting, run.Progress, "ingesting")
	// The retry is launching: the owed-retry stamp clears
	// (gate fix round 2, 2026-12-05).
	e.setRunRetryPending(owner, run.ID, false)
	if e.launchAttempt != nil {
		e.launchAttempt(owner, run.ID, launch.sourceType, launch.source, launch.userID, rerun)
		return
	}
	replace := make(map[int]bool, len(rerun))
	for _, id := range rerun {
		replace[id] = true
	}
	content := ""
	if launch.sourceType == "text" {
		content = launch.source
	}
	go e.executeRunCriticsOpts(owner, run.ID, launch.sourceType, launch.source, launch.userID, rerun, runExecOpts{resume: true, replace: replace, content: content, attempt: attempt})
}

// seatedCriticIDs is the critic set a fresh attempt must
// reset: the record's seated critics when it carries them,
// else the launch restriction, else the full panel.
func seatedCriticIDs(run store.Run, launch runLaunch) []int {
	if len(run.Critics) > 0 {
		ids := make([]int, 0, len(run.Critics))
		for _, c := range run.Critics {
			ids = append(ids, c.ID)
		}
		return ids
	}
	if len(launch.critics) > 0 {
		return append([]int(nil), launch.critics...)
	}
	ids := make([]int, 0, run.PanelSeats())
	for id := 1; id <= run.PanelSeats(); id++ {
		ids = append(ids, id)
	}
	return ids
}

// doLaunchAttempt starts the pipeline for a fresh attempt.
// The launchAttempt field is the test seam; nil in
// production, where the launch is executeRunCriticsOpts in
// its own goroutine carrying the attempt number the starter
// just stamped, so the execution's generation guard
// (runs_api.go) knows the attempt it owns. preserved carries
// any excluded critics' recorded states into the execution
// (gate fix round 4, 2026-12-05); the seam shape does not
// carry it, because a seam launch runs no execution whose
// writes could erase them.
func (e *Engine) doLaunchAttempt(owner, runID string, launch runLaunch, attempt int, preserved []store.CriticState) {
	// The run leaves its failed status BEFORE the stamp
	// clears and the execution spawns (gate fix round 8,
	// 2026-12-05), the finish door's round 6 order carried
	// to both launch funnels: the transition writes
	// exactly what the fresh execution's own first state
	// write writes (ingesting, at 10 percent), so it
	// lands as the same state, and a process death in the
	// old gap (stamp cleared, spawn not yet run, record
	// still failed) can no longer strand a begun attempt
	// invisibly: the death now leaves either the stamp
	// standing on a failed run (the begun shape the boot
	// recovery owns) or an orphaned ingesting run (the
	// boot reap's shape).
	e.setRunState(owner, runID, store.StatusIngesting, 10, "ingesting")
	// The retry is launching: the owed-retry stamp clears
	// (gate fix round 2, 2026-12-05).
	e.setRunRetryPending(owner, runID, false)
	if e.launchAttempt != nil {
		e.launchAttempt(owner, runID, launch.sourceType, launch.source, launch.userID, launch.critics)
		return
	}
	go e.executeRunCriticsOpts(owner, runID, launch.sourceType, launch.source, launch.userID, launch.critics, runExecOpts{attempt: attempt, preserved: preserved})
}

// exhaustRun closes a run that will not be attempted again:
// the one failure email with the debug payload, the file
// and email stage mark, and the registry cleanup.
func (e *Engine) exhaustRun(owner, runID, note string) {
	// Exhaustion completes the owed processing: the
	// owed-retry stamp clears (gate fix round 2,
	// 2026-12-05), so a later restart's boot recovery
	// never re-enters a run whose failure email already
	// went out.
	e.setRunRetryPending(owner, runID, false)
	// The exhaustion note lands on the run record as its
	// failure reason before the email goes out (gate fix
	// round 4, 2026-12-05): the email carried the real
	// explanation (a retry that could not launch, a clear
	// exclusion that emptied the set) while the record kept
	// blaming whatever failure started the chain, so the
	// run page and the email told two different stories.
	// The empty-note call (a plain attempt exhaustion from
	// the failure path) records nothing: failRun already
	// wrote that failure's own reason.
	if note != "" {
		if _, err := e.runs.SetRunFailure(owner, runID, note); err != nil {
			e.log.Refuse("runs", "exhaust_reason_failed", "the exhaustion reason was not recorded on the run", "owner", owner, "run_id", runID, "error", err.Error())
		}
	}
	e.emailRunFailure(owner, runID, note)
	e.markFileEmailStage(owner, runID)
	e.forgetLaunch(runID)
}

// emailRunFailure sends the one exhaustion failure email
// for a run: the debug payload composed from the run
// record, to the owner and then the extra recipients list,
// stamped through the same ResultEmailedAt stamp the
// results email uses, so a run can never earn both emails
// or two failure emails. The stamp is written BEFORE the
// send (gate fix round 10, 2026-12-05): the policy and
// its accepted tradeoff are spelled out at the stamp
// site below. Every failure mode is logged and
// swallowed, exactly as in emailRunResult: the run's state
// is already final before this is called.
func (e *Engine) emailRunFailure(owner, runID, note string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		e.log.Refuse("runs", "failure_email_run_missing", "failure email skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if !run.ResultEmailedAt.IsZero() {
		e.log.Info("runs", "failure_email_skipped", "a terminal email already went out for this run", "owner", owner, "run_id", runID)
		return
	}
	if e.h().Auth() == nil {
		e.log.Refuse("runs", "failure_email_no_recipient", "failure email skipped: no account directory is wired", "owner", owner, "run_id", runID)
		return
	}
	user, err := e.h().Auth().UserByOwner(auth.Owner(owner))
	if err != nil || strings.TrimSpace(user.Email) == "" {
		e.log.Refuse("runs", "failure_email_no_recipient", "failure email skipped: no account email on file for the run owner", "owner", owner, "run_id", runID)
		return
	}
	msg := e.composeFailureEmail(run, note)
	subject, textBody, htmlBody := mailer.RenderFailureEmail(msg)
	// The sent stamp lands BEFORE the send (gate fix
	// round 10, 2026-12-05), reversing the order this
	// function inherited: a process death between the
	// send and the stamp left the stamp unset, and a
	// later manual finish-door exhaustion of the same run
	// then sent the failure email a second time. The
	// stamp-first order makes that duplicate impossible.
	// Its own window is the mirror image: a death inside
	// the send loses the email while the record says it
	// went out. That tradeoff is accepted deliberately,
	// because a duplicate failure email sends the operator
	// chasing a run that did not fail twice, while the
	// run record itself still carries the full failure
	// state and debug payload in the app. A send that
	// RETURNS an error is not the crash window: the stamp
	// is cleared again below, so the failure handling (a
	// later finish-door exhaustion closing the same run)
	// can still deliver the email exactly as before. If
	// the stamp itself cannot be stored, nothing is sent:
	// an unstamped send is exactly the duplicate risk
	// this order exists to close.
	if _, err := e.runs.MarkResultEmailed(owner, runID); err != nil {
		e.log.Refuse("runs", "failure_email_mark_failed", "failure email not sent: the sent stamp could not be stored first", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if err := e.h().CodeMailer().Send(ctx, user.Email, subject, textBody, htmlBody); err != nil {
		e.log.Refuse("runs", "failure_email_failed", "failure email could not be sent; the run itself is unaffected", "owner", owner, "run_id", runID, "error", err.Error())
		if _, cerr := e.runs.ClearResultEmailed(owner, runID); cerr != nil {
			e.log.Refuse("runs", "failure_email_mark_failed", "failure email could not be sent and the sent stamp could not be cleared; the run reads as emailed", "owner", owner, "run_id", runID, "error", cerr.Error())
		}
		return
	}
	for _, extra := range resolveResultRecipients(user.Email, e.ExtraResultRecipients(context.Background()))[1:] {
		ectx, ecancel := context.WithTimeout(context.Background(), 30*time.Second)
		err := e.h().CodeMailer().Send(ectx, extra, subject, textBody, htmlBody)
		ecancel()
		if err != nil {
			e.log.Refuse("runs", "failure_email_extra_failed", "extra failure email copy could not be sent; the run and the owner email are unaffected", "owner", owner, "run_id", runID, "recipient", extra, "error", err.Error())
			continue
		}
		e.log.Info("runs", "failure_email_extra_sent", "failure email copy sent to an extra recipient", "owner", owner, "run_id", runID, "recipient", extra)
	}
	e.log.Verdict("runs", "failure_email_sent", "failure email with the debug payload sent to the run owner", "owner", owner, "run_id", runID, "attempts", len(run.AttemptHistory), "payload_bytes", len(textBody))
}

// composeFailureEmail builds the debug payload for an
// exhausted run from its record: identity and judging
// stamps, every failed attempt's record, the stage board,
// and the run's token totals.
func (e *Engine) composeFailureEmail(run store.Run, note string) mailer.FailureEmail {
	msg := mailer.FailureEmail{
		TitleLine:  strings.TrimSpace(run.Title),
		RunURL:     resultRunBaseURL + run.ID,
		RunID:      run.ID,
		Mode:       run.ModeOrPanel(),
		Profile:    run.Profile,
		JudgeRoute: run.JudgeRoute,
		Model:      run.Model,
		Note:       note,
	}
	if msg.TitleLine == "" {
		msg.TitleLine = "your review"
	}
	if run.SourceType == "repo" || run.SourceType == "url" {
		msg.SourceLine = strings.TrimSpace(run.Source)
	}
	for _, h := range run.AttemptHistory {
		msg.Attempts = append(msg.Attempts, mailer.FailureAttempt{
			Number: h.Number, Stage: h.Stage, Reason: h.Reason,
			Error: h.Error, ErrorTypes: h.ErrorTypes,
			JudgeRoute: h.JudgeRoute, Model: h.Model,
			StartedAt: h.StartedAt, EndedAt: h.EndedAt,
			InputTokens: h.InputTokens, OutputTokens: h.OutputTokens,
		})
	}
	for _, s := range run.Stages {
		msg.Stages = append(msg.Stages, mailer.FailureStageLine{ID: s.ID, Status: s.Status, Detail: s.Detail})
	}
	msg.InputTokens, msg.OutputTokens = e.runs.TokenTotals(run.Owner, run.ID)
	return msg
}
