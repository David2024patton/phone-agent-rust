package main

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
//     from the owner, exactly as finishRunPanel resolves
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
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/store"
)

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
func (a *app) rememberLaunch(runID string, l runLaunch) {
	a.launchMu.Lock()
	defer a.launchMu.Unlock()
	if a.launches == nil {
		a.launches = map[string]runLaunch{}
	}
	if l.critics != nil {
		l.critics = append([]int(nil), l.critics...)
	}
	a.launches[runID] = l
}

// forgetLaunch drops a run's launch arguments when the run
// reaches a terminal state for good (done, or failed at
// exhaustion): no retry can follow, and the registry must
// not grow with finished runs.
func (a *app) forgetLaunch(runID string) {
	a.launchMu.Lock()
	defer a.launchMu.Unlock()
	delete(a.launches, runID)
}

// maxRunAttempts is the run's attempt budget: the config
// value when it is inside the validated range, else the
// default 3 (a hand built config in a test may carry the
// zero value; the budget must never read as zero attempts).
func (a *app) maxRunAttempts() int {
	if a.cfg.RunMaxAttempts >= 1 && a.cfg.RunMaxAttempts <= 5 {
		return a.cfg.RunMaxAttempts
	}
	return 3
}

// launchFor resolves how a failed run can be relaunched:
// the registry first (exact, and the only source for a text
// run's material), then the run record for url and repo
// runs. ok is false when no relaunch is possible.
func (a *app) launchFor(owner string, run store.Run) (runLaunch, bool) {
	a.launchMu.Lock()
	l, ok := a.launches[run.ID]
	a.launchMu.Unlock()
	if ok {
		return l, true
	}
	if (run.SourceType != "url" && run.SourceType != "repo") || run.Source == "" {
		return runLaunch{}, false
	}
	userID := ""
	if a.auth != nil {
		if u, uerr := a.auth.UserByOwner(auth.Owner(owner)); uerr == nil {
			userID = u.ID
		}
	}
	var critics []int
	if len(run.Critics) > 0 && len(run.Critics) < progress.PanelSize {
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

// handleFailedAttempt is failRun's tail (release 1.10.0):
// the failure is already recorded on the run (plain reason,
// failed state, diag refusal). This records the attempt in
// the run's history, then either relaunches the run for its
// next attempt or, at exhaustion, sends the one failure
// email with the debugging payload.
func (a *app) handleFailedAttempt(owner, runID, stage string, err error, reason string) {
	now := time.Now().UTC()
	run, gerr := a.runs.GetRun(owner, runID)
	if gerr != nil {
		a.log.Refuse("runs", "attempt_record_failed", "failed attempt could not be recorded: the run could not be read back", "owner", owner, "run_id", runID, "error", gerr.Error())
		return
	}
	attemptNo := run.AttemptNumber()
	started := run.CreatedAt
	if run.AttemptStartedAt.After(started) {
		started = run.AttemptStartedAt
	}
	inTok, outTok := a.runs.TokenTotals(owner, runID)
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
	rec := store.AttemptRecord{
		Number: attemptNo, Stage: stage, Reason: reason,
		Error: errText(err), ErrorTypes: errorChainTypes(err),
		JudgeRoute: run.JudgeRoute, Model: run.Model,
		StartedAt: started, EndedAt: now,
		InputTokens: attIn, OutputTokens: attOut,
	}
	if _, rerr := a.runs.RecordRunAttempt(owner, runID, rec); rerr != nil {
		a.log.Refuse("runs", "attempt_record_failed", "failed attempt was not recorded in the run history", "owner", owner, "run_id", runID, "attempt", attemptNo, "error", rerr.Error())
	}
	a.log.Refuse("runs", "attempt_failed", "run attempt failed", "owner", owner, "run_id", runID, "attempt", attemptNo, "stage", stage, "reason", reason, "error", errText(err))

	max := a.maxRunAttempts()
	if attemptNo < max {
		if launch, ok := a.launchFor(owner, run); ok {
			a.startNextAttempt(owner, run, launch, attemptNo+1)
			return
		}
		a.log.Refuse("runs", "retry_impossible", "run attempt failed and no automatic retry is possible: no launch material is available to relaunch from", "owner", owner, "run_id", runID, "attempt", attemptNo, "source_type", run.SourceType)
		a.exhaustRun(owner, runID, retryImpossibleNote(run))
		return
	}
	a.log.Refuse("runs", "attempts_exhausted", "run used its last attempt; the failure email goes out with the debug payload", "owner", owner, "run_id", runID, "attempts", attemptNo, "max_attempts", max)
	a.exhaustRun(owner, runID, "")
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

// startNextAttempt prepares the run record for a fresh
// attempt and launches it: the previous attempt's findings
// are cleared per seated critic (a fresh attempt re judges
// everything; the record must hold exactly one pass per
// critic, the same discipline the finish panel resume
// applies), the critics go back to waiting, and the attempt
// stamp moves to the new attempt.
func (a *app) startNextAttempt(owner string, run store.Run, launch runLaunch, next int) {
	seated := seatedCriticIDs(run, launch)
	for _, id := range seated {
		if _, derr := a.runs.DeleteRunFindingsForCritic(owner, run.ID, id); derr != nil {
			a.log.Refuse("runs", "retry_findings_clear_failed", "previous attempt findings were not cleared before the retry", "owner", owner, "run_id", run.ID, "critic", id, "error", derr.Error())
		}
	}
	waiting := make([]store.CriticState, 0, len(seated))
	for _, id := range seated {
		waiting = append(waiting, store.CriticState{ID: id, Status: store.CriticWaiting})
	}
	if _, uerr := a.runs.UpdateRunCritics(owner, run.ID, waiting, 0); uerr != nil {
		a.log.Refuse("runs", "retry_critics_reset_failed", "critic states were not reset before the retry", "owner", owner, "run_id", run.ID, "error", uerr.Error())
	}
	if _, berr := a.runs.BeginRunAttempt(owner, run.ID, next, time.Now().UTC()); berr != nil {
		a.log.Refuse("runs", "retry_begin_failed", "the fresh attempt was not stamped; the retry does not start", "owner", owner, "run_id", run.ID, "attempt", next, "error", berr.Error())
		return
	}
	a.log.Info("runs", "retry_started", "a fresh attempt of the run starts automatically", "owner", owner, "run_id", run.ID, "attempt", next, "max_attempts", a.maxRunAttempts())
	a.doLaunchAttempt(owner, run.ID, launch)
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
	ids := make([]int, 0, progress.PanelSize)
	for id := 1; id <= progress.PanelSize; id++ {
		ids = append(ids, id)
	}
	return ids
}

// doLaunchAttempt starts the pipeline for a fresh attempt.
// The launchAttempt field is the test seam; nil in
// production, where the launch is executeRunCritics in its
// own goroutine, exactly as at creation.
func (a *app) doLaunchAttempt(owner, runID string, launch runLaunch) {
	if a.launchAttempt != nil {
		a.launchAttempt(owner, runID, launch.sourceType, launch.source, launch.userID, launch.critics)
		return
	}
	go a.executeRunCritics(owner, runID, launch.sourceType, launch.source, launch.userID, launch.critics)
}

// exhaustRun closes a run that will not be attempted again:
// the one failure email with the debug payload, the file
// and email stage mark, and the registry cleanup.
func (a *app) exhaustRun(owner, runID, note string) {
	a.emailRunFailure(owner, runID, note)
	a.markFileEmailStage(owner, runID)
	a.forgetLaunch(runID)
}

// emailRunFailure sends the one exhaustion failure email
// for a run: the debug payload composed from the run
// record, to the owner and then the extra recipients list,
// stamped through the same ResultEmailedAt stamp the
// results email uses, so a run can never earn both emails
// or two failure emails. Every failure mode is logged and
// swallowed, exactly as in emailRunResult: the run's state
// is already final before this is called.
func (a *app) emailRunFailure(owner, runID, note string) {
	run, err := a.runs.GetRun(owner, runID)
	if err != nil {
		a.log.Refuse("runs", "failure_email_run_missing", "failure email skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if !run.ResultEmailedAt.IsZero() {
		a.log.Info("runs", "failure_email_skipped", "a terminal email already went out for this run", "owner", owner, "run_id", runID)
		return
	}
	if a.auth == nil {
		a.log.Refuse("runs", "failure_email_no_recipient", "failure email skipped: no account directory is wired", "owner", owner, "run_id", runID)
		return
	}
	user, err := a.auth.UserByOwner(auth.Owner(owner))
	if err != nil || strings.TrimSpace(user.Email) == "" {
		a.log.Refuse("runs", "failure_email_no_recipient", "failure email skipped: no account email on file for the run owner", "owner", owner, "run_id", runID)
		return
	}
	msg := a.composeFailureEmail(run, note)
	subject, textBody, htmlBody := mailer.RenderFailureEmail(msg)
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if err := a.codeMailer().Send(ctx, user.Email, subject, textBody, htmlBody); err != nil {
		a.log.Refuse("runs", "failure_email_failed", "failure email could not be sent; the run itself is unaffected", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if _, err := a.runs.MarkResultEmailed(owner, runID); err != nil {
		a.log.Refuse("runs", "failure_email_mark_failed", "failure email sent but the sent stamp was not stored", "owner", owner, "run_id", runID, "error", err.Error())
	}
	for _, extra := range resolveResultRecipients(user.Email, a.extraResultRecipients(context.Background()))[1:] {
		ectx, ecancel := context.WithTimeout(context.Background(), 30*time.Second)
		err := a.codeMailer().Send(ectx, extra, subject, textBody, htmlBody)
		ecancel()
		if err != nil {
			a.log.Refuse("runs", "failure_email_extra_failed", "extra failure email copy could not be sent; the run and the owner email are unaffected", "owner", owner, "run_id", runID, "recipient", extra, "error", err.Error())
			continue
		}
		a.log.Info("runs", "failure_email_extra_sent", "failure email copy sent to an extra recipient", "owner", owner, "run_id", runID, "recipient", extra)
	}
	a.log.Verdict("runs", "failure_email_sent", "failure email with the debug payload sent to the run owner", "owner", owner, "run_id", runID, "attempts", len(run.AttemptHistory), "payload_bytes", len(textBody))
}

// composeFailureEmail builds the debug payload for an
// exhausted run from its record: identity and judging
// stamps, every failed attempt's record, the stage board,
// and the run's token totals.
func (a *app) composeFailureEmail(run store.Run, note string) mailer.FailureEmail {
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
	msg.InputTokens, msg.OutputTokens = a.runs.TokenTotals(run.Owner, run.ID)
	return msg
}
