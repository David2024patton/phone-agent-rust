package runexec

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// Finish-panel resume (TODO T-H.17d, the ClawProBench
// rerun-execution-failures shape): a finished panel run
// whose panel came back incomplete can be finished in
// place: every critic that did not finish reruns, over
// freshly fetched material; the finished critics'
// checkpointed findings (TODO T-H.17c) and states stand.
// Before the rerun, each rerunning critic's stored
// findings are deleted, because the rerun re-judges every
// section and the record must hold exactly one pass per
// critic. The completion email and filing are suppressed
// for the resume pass itself: the owner triggered it and
// is watching, and the run's one honest email already went
// out (possibly carrying the incomplete headline); the
// re-export after the resume carries the completed verdict.
//
// The refusal contract (gate fix round, 2026-12-04): the
// run must be terminal (done or failed), a panel run (a
// single-critic run has no panel to finish), and have
// something left to repair: at least one recorded critic
// state, not fully complete, and not fully failed. A gate
// run is refused by name ahead of those checks (gate fix
// round 2): its material was an upload and is not stored
// as a source, so this door can only destroy its evidence. Fully
// complete is judged against the run's OWN recorded seated
// set in the completeness predicate's terms: every recorded
// state done AND no coverage gap AND no unstored findings.
// The Critic 1 shape compared the done count to the state
// count alone and hardcoded five states, so a run with
// every critic done but a coverage gap (incomplete per the
// predicate, and the exact shape the partial landing's
// reason text sends here) was refused as fully complete and
// could never be finished, and a restricted-critic run
// could never satisfy the five-state check at all. The
// rerun set is every critic whose state is not done,
// whatever mix of failed, waiting, and running states the
// run died in (Critic 1 fix, 2026-12-04: the old logic
// reran only the explicitly failed critics whenever any
// existed, so a run that died with one critic failed and
// another still waiting resumed without ever judging the
// waiting one, and landed done with a hole in the panel),
// PLUS every critic owing a gapped unit per the stored
// coverage receipts: a critic can be done and still owe a
// unit the receipts show it never judged. Every refusal
// emits its reason on the runs diag channel, and the HTTP
// handler maps each refusal kind to its own status.

var ErrFinishNotApplicable = errors.New("this run cannot be finished: it is either still running, already complete, fully failed, a single-critic run, or has no recorded panel to finish")

// ErrFinishTokenBudget refuses the resume of a run that
// stopped on its per-run token cap (FailureKind
// token_budget_exceeded). Resuming would rerun the failed
// critics against the same cap and spend into the same wall;
// the owner's move is to raise the cap first, then start a
// new run.
var ErrFinishTokenBudget = errors.New("this run stopped on the per-run token limit, so it cannot be finished in place: raise CRITIC_MAX_RUN_TOKENS on the server first, then start a new run")

// ErrFinishQuota refuses the resume of a run that stopped
// because the model provider's quota is spent: the critics
// would meet the same answer, so the honest path is to wait
// for the quota to renew and start a fresh run.
var ErrFinishQuota = errors.New("this run stopped because the model provider reports the account quota is used up, so it cannot be finished in place: wait for the quota to renew, then start a new run")

// ErrFinishGateRun refuses the resume of a gate run (gate
// fix round 2, 2026-12-04): a gate run's material was a
// staged upload's text and was never recorded as a source,
// so a resume would delete the rerun critics' stored
// findings, launch against an empty source, die in the
// fetch, and overwrite the gate's reason with a fetch
// failure. The refusal names the real remedy instead.
var ErrFinishGateRun = errors.New("this run is a gate run: its material was an upload and is not stored as a run source, so it cannot be finished from the run page: submit the material as a new upload to run the gate again")

// finishDeleteFindings clears one rerun critic's stored
// findings in the door's prep, through the
// deleteRunFindings seam (nil in production, where the
// store call runs directly). The seam exists so a test can
// observe the record at the moment a clear lands and pin
// the prep's mark-before-clear ordering at the write
// itself (gate fix round 11, 2026-12-05).
func (e *Engine) finishDeleteFindings(owner, runID string, critic int) (int, error) {
	if e.deleteRunFindings != nil {
		return e.deleteRunFindings(owner, runID, critic)
	}
	return e.runs.DeleteRunFindingsForCritic(owner, runID, critic)
}

// FinishRunPanel validates and starts the resume. It is the
// single seam behind the REST handler and the MCP tool.
func (e *Engine) FinishRunPanel(owner, runID string) (store.Run, []int, error) {
	return e.FinishRunPanelWithContent(owner, runID, "")
}

// finishRunPanelWithContent is FinishRunPanel with the
// run's material supplied by the caller. It matters for
// text runs: the pasted text is deliberately not stored
// on the run record, so a text panel can only be finished
// by a caller who still holds the text (the REST handler
// accepts it in the request body). URL and repo runs
// re-fetch their sources and ignore the content.
func (e *Engine) FinishRunPanelWithContent(owner, runID, content string) (store.Run, []int, error) {
	// The whole takeover runs under the run's failure
	// stripe (gate fix round 5, 2026-12-05): the entry
	// read, the refusal checks, the attempt stamp, the
	// stamp clear, and the per-critic prep below are one
	// atomic sequence against every other failure
	// processor of this run. The failure tails and the
	// boot recovery hold the same stripe across their own
	// stamp-to-launch sequences, and until this door took
	// it too, a takeover could land in the one window the
	// post-wait revalidation cannot see: after a starter
	// stamped its attempt but before its launch funnel
	// ran. The starter's finding clears, coverage clear,
	// and critic resets in that window are ungated store
	// writes, and the record the door read there was
	// indistinguishable from a restart-orphaned begun
	// attempt, so the door stamped the next attempt and
	// launched while the starter's writes landed in full
	// against the door's live execution, plus a duplicate
	// launch. Under the stripe that window does not
	// exist: the door acts either entirely before a
	// tail's processing (and the tail's already-handled
	// claim then refuses its stale failure) or entirely
	// after it, on the record the tail actually left.
	// Both doors ride this one seam (the REST handler and
	// the MCP finish tool both resolve here), so the
	// stripe covers every entry point.
	//
	// The tradeoff, named: a finish call that arrives
	// while a tail is parked in its probe wait waits out
	// the park instead of taking over instantly. The
	// park's wall clock is the configured retry wait
	// budget (RetryProbeWaitMaxSec, default 180s) plus at
	// most one probe timeout of overshoot (gate fix
	// round 6, 2026-12-05: probe time charges against the
	// budget, but the probe that returns to find it spent
	// has already run), and the tail's own post-wait
	// processing rides the same hold. That wait is the
	// price of a race-free takeover. The hold
	// cannot self-deadlock: the launch below is a
	// goroutine spawn the door never waits on, and
	// nothing the door calls synchronously takes this
	// stripe; an execution that fails instantly simply
	// queues on the stripe until the door returns, the
	// same serialization every other processor has.
	unlock := e.lockRunFailure(runID)
	defer unlock()
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		return store.Run{}, nil, err
	}
	// refuseFinish emits the refusal's reason on the diag
	// channel and returns the refusal itself: no refusal of
	// this door is silent (gate fix round, 2026-12-04; the
	// five returns below used to leave the log bare, so a
	// refused finish was indistinguishable from a lost one).
	refuseFinish := func(err error, detail string) (store.Run, []int, error) {
		e.log.Refuse("runs", "finish_refused", "finish-panel resume refused", "owner", owner, "run_id", runID, "reason", detail, "error", err.Error())
		return store.Run{}, nil, err
	}
	// A cap-stopped run is refused before every other check:
	// the marker on the record is authoritative, whatever the
	// critic states look like.
	if run.FailureKind == store.FailureKindTokenBudget {
		return refuseFinish(ErrFinishTokenBudget, "token_budget")
	}
	// A quota-stopped run is refused the same way: rerunning
	// critics against a spent provider quota fails identically
	// and only burns the owner's time; the run waits for fresh
	// credits or a new run once the quota returns.
	if run.FailureKind == store.FailureKindQuota {
		return refuseFinish(ErrFinishQuota, "quota")
	}
	// A timeout-stopped run (FailureKindTimeout) is NOT
	// refused: a deadline stop is exactly what this resume
	// exists for, and the partial landing routes timed-out
	// panels here.
	if run.Status != store.StatusDone && run.Status != store.StatusFailed {
		return refuseFinish(ErrFinishNotApplicable, "not_terminal")
	}
	// A gate run is refused by name (gate fix round 2,
	// 2026-12-04): its record carries no source (isGateRun
	// keys on exactly that), so everything below this check
	// would destroy evidence, deleting the rerun critics'
	// findings and launching against an empty source. The
	// refusal leaves the gate run's findings and reason
	// exactly as the gate landing left them.
	if isGateRun(run) {
		return refuseFinish(ErrFinishGateRun, "gate_run")
	}
	if run.IsSingle() {
		return refuseFinish(ErrFinishNotApplicable, "single_mode")
	}
	if len(run.Critics) == 0 {
		return refuseFinish(ErrFinishNotApplicable, "no_critic_states")
	}
	// Fully complete is judged against the run's own
	// recorded seated set in the predicate's terms: every
	// recorded state done AND no coverage gap AND no
	// unstored findings. (The predicate proper additionally
	// requires the full panel size, which a restricted run
	// can never satisfy; the door's question is narrower:
	// is there anything left for a resume to repair?)
	// Fully failed refuses the other way: every recorded
	// state failed, nothing finished to build on; a fresh
	// run is the honest path.
	doneCount, failedCount := 0, 0
	for _, st := range run.Critics {
		switch st.Status {
		case store.CriticDone:
			doneCount++
		case store.CriticFailed:
			failedCount++
		}
	}
	if doneCount == len(run.Critics) && run.Drops["coverage_gap"] == 0 && run.Drops["finding_store_failed"] == 0 {
		return refuseFinish(ErrFinishNotApplicable, "fully_complete")
	}
	// The fully-failed refusal has one exception (gate fix
	// round 2, 2026-12-04): a run whose critics all read
	// failed ONLY because their findings could not be
	// stored (the finding_store_failed count stands on the
	// record, and the dispatch marks such a critic failed
	// beside the count) is not fully failed in this door's
	// sense. Those critics finished judging; this resume is
	// exactly the repair, and refusing it would leave the
	// count standing forever with no door able to clear it.
	if doneCount == 0 && failedCount == len(run.Critics) && run.Drops["finding_store_failed"] == 0 {
		return refuseFinish(ErrFinishNotApplicable, "fully_failed")
	}
	if !PanelConfigured(e.cfg) {
		return refuseFinish(ErrPanelNotConfigured, "panel_not_configured")
	}
	// The rerun set: every critic that did not finish, in
	// whatever state the run died (failed, waiting, or still
	// marked running; a watchdog reap leaves them that way),
	// plus every critic owing a gapped unit per the stored
	// coverage receipts. When the record is incomplete but
	// neither source names a critic (the loss is recorded
	// only as an unstored-findings count, which names no
	// critic, or the receipts cannot localize the coverage
	// debt), the whole seated set reruns: an empty resume
	// for an incomplete run would repair nothing.
	owing := map[int]bool{}
	for _, id := range criticsOwingCoverage(run) {
		owing[id] = true
	}
	var failed []int
	for _, st := range run.Critics {
		if st.Status != store.CriticDone || owing[st.ID] {
			failed = append(failed, st.ID)
		}
	}
	if len(failed) == 0 {
		for _, st := range run.Critics {
			failed = append(failed, st.ID)
		}
		e.log.Info("runs", "finish_rerun_all", "the run is incomplete but no single critic is named by its states or receipts, so the resume re-judges the whole seated set", "owner", owner, "run_id", runID)
	}
	// The finish resume stamps its own attempt (gate fix
	// round 3, 2026-12-04): this door used to launch the
	// resume execution without BeginRunAttempt, so when the
	// resume failed, its failure was written into the
	// history under the original attempt's number and the
	// resumed execution had no identity of its own. The
	// stamp lands after every refusal check and before the
	// first clear, so a refused finish changes nothing and
	// a failed stamp launches nothing. The shape stamps
	// resume: this execution re-judges only the unfinished
	// critics, and a failure inside it keeps the resume
	// shape for the next attempt (finding 3).
	attemptNo := run.AttemptNumber() + 1
	if _, berr := e.beginAttempt(owner, runID, attemptNo, time.Now().UTC()); berr != nil {
		return refuseFinish(berr, "attempt_stamp_failed")
	}
	e.stampAttemptShape(owner, runID, true)
	// The owed-retry stamp this takeover discharges is
	// cleared below, after the ingesting transition (gate
	// fix round 8, 2026-12-05): it used to clear here,
	// before the prep writes, and a process death in that
	// span stranded the run failed with the stamp down in
	// the begun relation, invisible to both boot paths.
	// The round 3 and 4 guarantees ride with the clear to
	// its new position: it is still part of this takeover
	// and still unconditional.
	replace := make(map[int]bool, len(failed))
	for _, id := range failed {
		replace[id] = true
	}
	// The whole rerun set is marked running BEFORE any
	// findings clear (gate fix round 9, 2026-12-05): the
	// prep used to clear each critic's findings first and
	// mark it running second, per critic, and a process
	// death between those two writes left the critic
	// reading done with its findings gone. The boot
	// recovery's begun-resume rerun set is state-based,
	// so that critic was never re-judged, and the panel
	// could land complete with its pass silently absent.
	// Marking the whole set first makes every crash point
	// in the prep safe both ways: a critic whose findings
	// were cleared always reads non-done, so the recovery
	// re-judges exactly the cleared set; and a crash
	// between the mark and a clear leaves the critic
	// running with its old findings standing, which the
	// resume starter's own clear removes before judging.
	if cur, gerr := e.runs.GetRun(owner, runID); gerr == nil {
		states := cur.Critics
		for i := range states {
			if replace[states[i].ID] {
				states[i] = store.CriticState{ID: states[i].ID, Status: store.CriticRunning}
			}
		}
		if _, uerr := e.runs.UpdateRunCritics(owner, runID, states, cur.Progress); uerr != nil {
			e.log.Refuse("runs", "run_progress_failed", "critic progress was not stored", "owner", owner, "run_id", runID, "error", uerr.Error())
		}
	}
	// The subset a standing adversarial partial note
	// describes (gate fix round 13, 2026-12-05): the
	// high and critical findings under the failed
	// critics, snapshotted before the clears run (the
	// store clear's own rule: engine findings are
	// spared and are not counted), so the restatement
	// after the loop counts exactly the subset findings
	// the clears removed.
	subsetByCritic := map[int]int{}
	for _, f := range e.runs.ListFindings(owner, runID) {
		if f.EngineRuleID == "" && replace[f.Critic] && (f.Severity == "high" || f.Severity == "critical") {
			subsetByCritic[f.Critic]++
		}
	}
	removed := 0
	removedSubset := 0
	for _, id := range failed {
		if n, derr := e.finishDeleteFindings(owner, runID, id); derr != nil {
			e.log.Refuse("runs", "finish_delete_failed", "failed critic findings were not cleared before the resume", "owner", owner, "run_id", runID, "critic", id, "error", derr.Error())
		} else {
			removed += n
			removedSubset += subsetByCritic[id]
		}
	}
	// A prep clear that removed counted findings restates
	// a standing partial verify note count-free (gate fix
	// round 8, 2026-12-05), the same restatement the
	// resume starter performs: the note's numbers
	// described the whole seated set, and this door's
	// prep destroyed part of it. The same clear restates
	// a standing adversarial partial note when it
	// removed findings inside that note's subset (gate
	// fix round 13, 2026-12-05), through the sibling
	// helper.
	e.noteVerifyPartialAfterSubsetClear(owner, runID, removed)
	e.noteVerifyAdversarialPartialAfterSubsetClear(owner, runID, removedSubset)
	e.log.Info("runs", "panel_finish_started", "finish-panel resume started for the failed critics only", "owner", owner, "run_id", runID, "critics", fmt.Sprint(failed))
	// The resume resolves the run's provider route from the
	// run OWNER's account, not from a caller identity the
	// finish seam does not carry: the route belongs to the
	// account that owns the run, and resolving it through
	// the owner keeps a resume on the same provider the
	// account has chosen (provider choice, 2026-11-09; the
	// empty identity used to drop every resume silently
	// back to the server route).
	userID := ""
	if e.h().Auth() != nil {
		if u, uerr := e.h().Auth().UserByOwner(auth.Owner(owner)); uerr == nil {
			userID = u.ID
		}
	}
	// The run leaves its terminal status BEFORE the
	// execution spawns (gate fix round 6, 2026-12-05):
	// until this write the record still reads failed (or
	// done) with the new attempt stamped and no history
	// entry for it, which is exactly the restart-orphaned
	// begun shape this door exists to take over, so a
	// second finish call (a double click, a retried MCP
	// call) landing between this door's return and the
	// spawned execution's first state write passed every
	// check above, stamped a second attempt, and launched
	// a duplicate execution. The transition sets the same
	// state the execution's own first state write sets
	// (ingesting, at the same 10 percent), still under
	// the stripe, so from here the run reads non-terminal
	// and a later finish call refuses not_terminal by
	// name; the execution's ingesting write then lands as
	// the same state, and a crash in between leaves the
	// ordinary orphaned-ingesting shape the boot reap
	// already owns, not a begun attempt a second door
	// could mistake for its own takeover.
	e.setRunState(owner, runID, store.StatusIngesting, 10, "ingesting")
	// The door's launch supersedes any retry the failure
	// tail still owes (gate fix round 3, 2026-12-05): a
	// run stamped RetryPending (its tail parked in the
	// probe wait when the process restarted, the stamp
	// still standing) is taken over here, so the stamp
	// clears as part of the takeover, through the same
	// helper the launch funnels use. Without the clear
	// the stamp outlived the owed state: this execution's
	// partial landing would leave a stamped, terminally
	// failed run behind, and the boot recovery would
	// auto-relaunch a run the partial landing's contract
	// reserves for this door alone.
	// The clear is UNCONDITIONAL once this door's own
	// attempt stamp has landed (gate fix round 4,
	// 2026-12-05): it used to be keyed on the entry read
	// above, and keying on a read a concurrent stamp
	// write had already passed left that stamp standing.
	// The whole takeover runs under the run's failure
	// stripe (gate fix round 5, 2026-12-05, see the top
	// of this function), so no tail can stamp between
	// this door's read and this clear at all; the
	// unconditional shape stays as the guarantee for a
	// stamp that was already standing before the read
	// (the round 3 case) and for any writer that does
	// not hold the stripe.
	// The clear lands HERE, after the transition and
	// before the spawn (gate fix round 8, 2026-12-05),
	// moved from the top of the prep: a crash in the
	// prep span now leaves the stamp standing on a
	// failed run in the begun relation (this door
	// stamped the attempt; the history tail is the
	// previous attempt), which the boot recovery already
	// routes through the begun-resume starter, and a
	// crash after this point leaves the orphaned
	// ingesting shape the boot reap owns.
	e.setRunRetryPending(owner, runID, false)
	go e.executeRunCriticsOpts(owner, runID, run.SourceType, run.Source, userID, failed, runExecOpts{resume: true, replace: replace, content: content, attempt: attemptNo})
	updated, err := e.runs.GetRun(owner, runID)
	if err != nil {
		return run, failed, nil
	}
	return updated, failed, nil
}

// criticsOwingCoverage returns the run's seated critics
// that owe a (section, pass) unit per the stored coverage
// receipts. The receipts alone cannot always localize the
// debt: a unit risk routing seated with a subset (a
// low-risk file judged by critic 1 alone) legitimately
// holds receipts for that subset only, so a missing receipt
// is not by itself proof of debt. The debt localizes only
// when it is unambiguous: a critic owes a unit when it is
// the ONLY seated critic missing a receipt for that unit.
// Every other shape (a unit missing for several critics, a
// unit missing for all of them) cannot be told apart from a
// reduced seating on the receipts alone, and names nobody
// here; the caller's empty-set fallback then re-judges the
// whole seated set, which is the honest repair when the
// record cannot say who owes what. A record carrying a
// coverage gap but no receipts at all localizes nothing
// either, and takes the same fallback by returning nobody.
func criticsOwingCoverage(run store.Run) []int {
	seated := make([]int, 0, len(run.Critics))
	for _, st := range run.Critics {
		seated = append(seated, st.ID)
	}
	if len(run.Coverage) == 0 || len(seated) == 0 {
		return nil
	}
	type unit struct {
		section int
		pass    string
	}
	have := map[unit]map[int]bool{}
	for _, e := range run.Coverage {
		u := unit{e.Section, e.Pass}
		if have[u] == nil {
			have[u] = map[int]bool{}
		}
		have[u][e.Critic] = true
	}
	owingSet := map[int]bool{}
	for _, present := range have {
		missing := -1
		missingCount := 0
		for _, id := range seated {
			if !present[id] {
				missing = id
				missingCount++
			}
		}
		if missingCount == 1 {
			owingSet[missing] = true
		}
	}
	var owing []int
	for _, id := range seated {
		if owingSet[id] {
			owing = append(owing, id)
		}
	}
	return owing
}

// handleFinishRun serves POST /api/runs/{id}/finish. Each
// finish error kind maps to its own HTTP status (gate fix
// round, 2026-12-04): the quota refusal used to fall
// through to the default 404, telling the caller the run
// did not exist when it did and was refused by name. The
// call itself can BLOCK before it answers (gate fix
// round 6, 2026-12-05): while an automatic retry of the
// same run is parked waiting for the judge, the door
// waits it out under the run's failure lock, bounded by
// the retry wait budget plus at most one judge probe
// timeout plus the takeover's own writes, and then
// either takes over or refuses because the retry claimed
// the run first; the finish execution itself always runs
// in the background after the answer.
func (e *Engine) HandleFinishRun(w http.ResponseWriter, r *http.Request) {
	_, owner, ok := e.LookupRun(w, r)
	if !ok {
		return
	}
	var body struct {
		Content string `json:"content"`
	}
	_ = json.NewDecoder(r.Body).Decode(&body)
	run, rerun, err := e.FinishRunPanelWithContent(owner, r.PathValue("id"), body.Content)
	if err != nil {
		e.writeFinishError(w, owner, r.PathValue("id"), err)
		return
	}
	webapi.WriteJSON(w, http.StatusAccepted, map[string]any{"run": run, "rerun_critics": rerun})
}

// writeFinishError maps a finish failure to its status and
// specific error code (API contracts lane item 37, Critic 5,
// 2026-12-07). The default branch used to answer 404 "run not
// found" for every unrecognized failure, telling the caller
// the run did not exist when the finish had actually failed
// inside the server. 404 is now reserved for a real not-found
// (the run vanished between the handler's lookup and the
// finish); anything else is a 500 whose real error is logged
// here and never sent to the client.
func (e *Engine) writeFinishError(w http.ResponseWriter, owner, runID string, err error) {
	switch {
	case errors.Is(err, ErrFinishTokenBudget):
		webapi.WriteAPIError(w, http.StatusConflict, "token_budget", ErrFinishTokenBudget.Error())
	case errors.Is(err, ErrFinishQuota):
		webapi.WriteAPIError(w, http.StatusConflict, "quota_exhausted", ErrFinishQuota.Error())
	case errors.Is(err, ErrFinishGateRun):
		webapi.WriteAPIError(w, http.StatusConflict, "gate_run", ErrFinishGateRun.Error())
	case errors.Is(err, ErrFinishNotApplicable):
		webapi.WriteAPIError(w, http.StatusConflict, "not_applicable", ErrFinishNotApplicable.Error())
	case errors.Is(err, ErrPanelNotConfigured):
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "panel_not_configured", "The panel is not configured on this server.")
	case errors.Is(err, store.ErrNotFound):
		webapi.WriteAPIError(w, http.StatusNotFound, "", "run not found")
	default:
		e.log.Refuse("runs", "finish_failed", "finish refused: the finish failed inside the server", "owner", owner, "run_id", runID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the finish failed inside the server; the failure is in the server log")
	}
}

var ErrPanelNotConfigured = errors.New("panel is not configured on this server")
